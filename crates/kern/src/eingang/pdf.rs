//! Text aus einem PDF mit Textebene lesen – mit der Lage jedes Worts auf der Seite.
//!
//! Die Lage wird gebraucht, weil viele Kontoauszüge Soll und Haben nur über die Spalte
//! unterscheiden. Die Reihenfolge im PDF ist egal: Zeichen werden nach ihrer Position
//! zu Zeilen und Wörtern geordnet.

use crate::{Ergebnis, Fehler};
use pdf_extract::{Document, MediaBox, OutputDev, OutputError, Transform};

/// Ein Wort mit linker und rechter Kante (in Punkt, von links).
#[derive(Clone, Debug, PartialEq)]
pub struct Wort {
    pub x0: f64,
    pub x1: f64,
    pub text: String,
}

/// Eine Textzeile: Wörter von links nach rechts.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Zeile {
    pub woerter: Vec<Wort>,
}

impl Zeile {
    pub fn text(&self) -> String {
        self.woerter
            .iter()
            .map(|w| w.text.as_str())
            .collect::<Vec<_>>()
            .join(" ")
    }

    /// Für Tests und einfache Texte: jede Spalte eines Zeichens ist 5 Punkt breit,
    /// damit untereinander stehende Spalten auch hier untereinander stehen.
    pub fn aus_text(text: &str) -> Zeile {
        const BREITE: f64 = 5.0;
        let mut woerter = Vec::new();
        let mut start: Option<(usize, String)> = None;
        for (spalte, zeichen) in text.chars().enumerate() {
            if zeichen.is_whitespace() {
                if let Some((s, t)) = start.take() {
                    woerter.push(Wort {
                        x0: s as f64 * BREITE,
                        x1: spalte as f64 * BREITE,
                        text: t,
                    });
                }
            } else {
                match &mut start {
                    Some((_, t)) => t.push(zeichen),
                    None => start = Some((spalte, zeichen.to_string())),
                }
            }
        }
        if let Some((s, t)) = start {
            woerter.push(Wort {
                x0: s as f64 * BREITE,
                x1: text.chars().count() as f64 * BREITE,
                text: t,
            });
        }
        Zeile { woerter }
    }
}

/// Die Zeilen einer Seite von oben nach unten.
pub type Seite = Vec<Zeile>;

/// Seiten aus einfachem Text (eine Seite je Eintrag) – für Tests.
pub fn seiten_aus_text(seiten: &[&str]) -> Vec<Seite> {
    seiten
        .iter()
        .map(|s| {
            s.lines()
                .filter(|z| !z.trim().is_empty())
                .map(Zeile::aus_text)
                .collect()
        })
        .collect()
}

/// Der ganze Text, Zeile für Zeile (wird am Dokument gespeichert).
pub fn als_text(seiten: &[Seite]) -> String {
    let mut text = String::new();
    for seite in seiten {
        for zeile in seite {
            text.push_str(&zeile.text());
            text.push('\n');
        }
    }
    text
}

pub fn ist_pdf(inhalt: &[u8]) -> bool {
    inhalt.len() > 4
        && inhalt[..inhalt.len().min(1024)]
            .windows(5)
            .any(|f| f == b"%PDF-")
}

struct Zeichen {
    x: f64,
    y: f64,
    breite: f64,
    groesse: f64,
    text: String,
}

#[derive(Default)]
struct Sammler {
    hoehe: f64,
    zeichen: Vec<Zeichen>,
    seiten: Vec<Seite>,
}

impl OutputDev for Sammler {
    fn begin_page(
        &mut self,
        _nummer: u32,
        blatt: &MediaBox,
        _: Option<(f64, f64, f64, f64)>,
    ) -> Result<(), OutputError> {
        self.hoehe = blatt.ury - blatt.lly;
        self.zeichen.clear();
        Ok(())
    }

    fn end_page(&mut self) -> Result<(), OutputError> {
        let zeichen = std::mem::take(&mut self.zeichen);
        self.seiten.push(zeilen_bilden(zeichen));
        Ok(())
    }

    fn output_character(
        &mut self,
        lage: &Transform,
        breite: f64,
        _abstand: f64,
        schriftgroesse: f64,
        zeichen: &str,
    ) -> Result<(), OutputError> {
        let massstab = (lage.m11 * lage.m22 - lage.m12 * lage.m21).abs().sqrt();
        let groesse = (schriftgroesse * massstab).abs().max(1.0);
        self.zeichen.push(Zeichen {
            x: lage.m31,
            y: self.hoehe - lage.m32,
            breite: breite * groesse,
            groesse,
            text: zeichen.to_string(),
        });
        Ok(())
    }

    fn begin_word(&mut self) -> Result<(), OutputError> {
        Ok(())
    }
    fn end_word(&mut self) -> Result<(), OutputError> {
        Ok(())
    }
    fn end_line(&mut self) -> Result<(), OutputError> {
        Ok(())
    }
}

/// Ordnet die Zeichen einer Seite: erst zu Zeilen (gleiche Höhe), dann zu Wörtern (kleine Lücken).
fn zeilen_bilden(mut zeichen: Vec<Zeichen>) -> Seite {
    zeichen.retain(|z| z.x.is_finite() && z.y.is_finite());
    zeichen.sort_by(|a, b| a.y.total_cmp(&b.y).then(a.x.total_cmp(&b.x)));
    let mut gruppen: Vec<(f64, Vec<Zeichen>)> = Vec::new();
    for z in zeichen {
        match gruppen.last_mut() {
            Some((y, gruppe)) if (z.y - *y).abs() <= z.groesse * 0.35 => gruppe.push(z),
            _ => gruppen.push((z.y, vec![z])),
        }
    }
    let mut seite = Vec::new();
    for (_, mut gruppe) in gruppen {
        gruppe.sort_by(|a, b| a.x.total_cmp(&b.x));
        let mut zeile = Zeile::default();
        let mut offen: Option<Wort> = None;
        for z in gruppe {
            let leer = z.text.trim().is_empty();
            let luecke = offen.as_ref().is_some_and(|w| z.x - w.x1 > z.groesse * 0.2);
            if (leer || luecke)
                && let Some(w) = offen.take()
            {
                zeile.woerter.push(w);
            }
            if leer {
                continue;
            }
            match &mut offen {
                Some(w) => {
                    w.text.push_str(&z.text);
                    w.x1 = w.x1.max(z.x + z.breite);
                }
                None => {
                    offen = Some(Wort {
                        x0: z.x,
                        x1: z.x + z.breite,
                        text: z.text,
                    })
                }
            }
        }
        if let Some(w) = offen {
            zeile.woerter.push(w);
        }
        if !zeile.woerter.is_empty() {
            seite.push(zeile);
        }
    }
    seite
}

/// Liest die Textebene eines PDF. Ein PDF ohne Text (Scan, Foto) ergibt Seiten ohne Zeilen.
pub fn lesen(inhalt: &[u8]) -> Ergebnis<Vec<Seite>> {
    let inhalt = inhalt.to_vec();
    // Die PDF-Bibliothek kann bei kaputten Dateien abbrechen; das darf das Programm nicht mitreißen.
    let ergebnis = std::panic::catch_unwind(move || -> Result<Vec<Seite>, String> {
        let mut dokument = Document::load_mem(&inhalt).map_err(|e| e.to_string())?;
        if dokument.is_encrypted() {
            dokument
                .decrypt("")
                .map_err(|_| "mit Kennwort geschützt".to_string())?;
        }
        let mut sammler = Sammler::default();
        pdf_extract::output_doc(&dokument, &mut sammler).map_err(|e| e.to_string())?;
        Ok(sammler.seiten)
    });
    match ergebnis {
        Ok(Ok(seiten)) => Ok(seiten),
        Ok(Err(grund)) if grund.contains("Kennwort") => Err(Fehler::Ungueltig(
            "Das PDF ist mit einem Kennwort geschützt und lässt sich nicht lesen.".into(),
        )),
        _ => Err(Fehler::Ungueltig(
            "Das PDF ließ sich nicht lesen. Es ist vermutlich beschädigt.".into(),
        )),
    }
}

/// Schreibt ein schlichtes einseitiges PDF mit Text in fester Schrift.
/// Für die erfundenen Dokumente des Beispielhaushalts – keine Gestaltung, nur lesbarer Text.
pub fn einfaches_pdf(zeilen: &[String]) -> Vec<u8> {
    let mut inhalt = String::from("BT\n/F1 9 Tf\n11 TL\n40 800 Td\n");
    for zeile in zeilen {
        inhalt.push('(');
        for zeichen in zeile.chars() {
            match zeichen {
                '(' | ')' | '\\' => {
                    inhalt.push('\\');
                    inhalt.push(zeichen);
                }
                // Der Inhalt wird unten als Latin-1 geschrieben; „€“ und „−“ haben dort feste Plätze.
                '€' => inhalt.push('\u{80}'),
                '–' | '−' => inhalt.push('-'),
                '„' | '“' | '”' => inhalt.push('"'),
                z if (z as u32) < 256 => inhalt.push(z),
                _ => inhalt.push('?'),
            }
        }
        inhalt.push_str(") Tj\nT*\n");
    }
    inhalt.push_str("ET\n");
    let strom: Vec<u8> = inhalt.chars().map(|z| z as u32 as u8).collect();

    let mut pdf: Vec<u8> = b"%PDF-1.4\n".to_vec();
    let mut stellen = Vec::new();
    let mut objekt = |pdf: &mut Vec<u8>, koerper: &[u8]| {
        stellen.push(pdf.len());
        pdf.extend_from_slice(format!("{} 0 obj\n", stellen.len()).as_bytes());
        pdf.extend_from_slice(koerper);
        pdf.extend_from_slice(b"\nendobj\n");
    };
    objekt(&mut pdf, b"<< /Type /Catalog /Pages 2 0 R >>");
    objekt(&mut pdf, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>");
    objekt(
        &mut pdf,
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Contents 5 0 R \
          /Resources << /Font << /F1 4 0 R >> >> >>",
    );
    objekt(
        &mut pdf,
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Courier /Encoding /WinAnsiEncoding >>",
    );
    let mut fuenf = format!("<< /Length {} >>\nstream\n", strom.len()).into_bytes();
    fuenf.extend_from_slice(&strom);
    fuenf.extend_from_slice(b"\nendstream");
    objekt(&mut pdf, &fuenf);
    let xref = pdf.len();
    pdf.extend_from_slice(format!("xref\n0 {}\n", stellen.len() + 1).as_bytes());
    pdf.extend_from_slice(b"0000000000 65535 f \n");
    for stelle in &stellen {
        pdf.extend_from_slice(format!("{stelle:010} 00000 n \n").as_bytes());
    }
    pdf.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            stellen.len() + 1
        )
        .as_bytes(),
    );
    pdf
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn einfaches_pdf_laesst_sich_wieder_lesen() {
        let zeilen = vec![
            "Kontoauszug Nr. 11".to_string(),
            "03.11.2026  Bäckerei Korn (Filiale)      -12,50 €".to_string(),
        ];
        let pdf = einfaches_pdf(&zeilen);
        assert!(ist_pdf(&pdf));
        let seiten = lesen(&pdf).unwrap();
        assert_eq!(seiten.len(), 1);
        assert_eq!(seiten[0][0].text(), "Kontoauszug Nr. 11");
        assert_eq!(
            seiten[0][1].text(),
            "03.11.2026 Bäckerei Korn (Filiale) -12,50 €"
        );
        // Spalten bleiben erkennbar: der Betrag steht weit rechts.
        let betrag = &seiten[0][1].woerter[4];
        assert_eq!(betrag.text, "-12,50");
        assert!(betrag.x0 > 200.0);
    }

    #[test]
    fn kaputtes_pdf_gibt_verstaendlichen_fehler() {
        let fehler = lesen(b"%PDF-1.4 das ist kein PDF").unwrap_err();
        assert!(fehler.to_string().contains("nicht lesen"));
    }

    #[test]
    fn zeile_aus_text_behaelt_spalten() {
        let z = Zeile::aus_text("ab   cd");
        assert_eq!(z.woerter.len(), 2);
        assert_eq!(z.woerter[1].x0, 25.0);
        assert_eq!(z.text(), "ab cd");
    }
}
