//! Schwellen je Aktion („automatisch ab x %“, „immer fragen“, „aus“), Voreinstellungen
//! (vorsichtig / ausgewogen / mutig) und die Statistik (automatisch, gefragt, korrigiert).
//!
//! Andere Programmteile fragen mit [`entscheiden`], ob ein Schritt von selbst laufen darf, und
//! halten das Ergebnis mit [`festhalten`] fest. Ändert ein Mensch später einen Vorschlag, meldet
//! der Programmteil das mit [`korrektur_melden`] (bei Kategorien und Dokumentarten erkennt die
//! Statistik es selbst).

use crate::datei::Quelle;
use crate::datum::{self, Tag};
use crate::sperre::zeit_schreiben;
use crate::{Ergebnis, Fehler, Haushalt, einstellungen};
use rusqlite::{OptionalExtension, params};
use serde::Serialize;
use time::{Duration, OffsetDateTime};

pub const DOKUMENTART: &str = "dokumentart";
pub const KATEGORIE: &str = "kategorie";
pub const KAUF_ANLEGEN: &str = "kauf_anlegen";
pub const ZAHLUNG_VERKNUEPFEN: &str = "zahlung_verknuepfen";
pub const BARGELD: &str = "bargeld";
pub const GARANTIESCHEIN: &str = "garantieschein";
pub const BETRIEBSAUSGABE: &str = "betriebsausgabe";
pub const FORDERUNG: &str = "forderung";
pub const NEBENKOSTEN: &str = "nebenkosten";
/// T3: Kontoauszug von der KI lesen lassen, wenn die lokale Erkennung keinen Auszug findet.
pub const KONTOAUSZUG: &str = "kontoauszug";
/// T3: Rechenweg in Klartext erklären (ohne Schwelle: es wird nichts verändert).
pub const ERKLAEREN: &str = "erklaeren";
/// T3: Szenario aus einer Frage vorschlagen (ohne Schwelle: immer nur Vorschlag).
pub const SZENARIO: &str = "szenario";

/// Die Statistik zählt die letzten 90 Tage.
pub const STATISTIK_TAGE: i64 = 90;

pub struct AktionDef {
    pub kennung: &'static str,
    pub titel: &'static str,
    /// Steuerliches braucht mehr Sicherheit.
    pub steuerlich: bool,
    /// Wird nie von selbst entschieden, solange niemand es ausdrücklich einstellt.
    pub heikel: bool,
    /// Nutzt das Programm diese Schwelle schon? Sonst zeigt die Oberfläche „noch ohne Wirkung“.
    pub angeschlossen: bool,
}

pub const AKTIONEN: &[AktionDef] = &[
    AktionDef {
        kennung: DOKUMENTART,
        titel: "Dokumentart erkennen",
        steuerlich: false,
        heikel: false,
        angeschlossen: true,
    },
    AktionDef {
        kennung: KATEGORIE,
        titel: "Kategorie vergeben",
        steuerlich: false,
        heikel: false,
        angeschlossen: true,
    },
    AktionDef {
        kennung: ZAHLUNG_VERKNUEPFEN,
        titel: "Zahlung mit Beleg verknüpfen",
        steuerlich: false,
        heikel: false,
        angeschlossen: true,
    },
    AktionDef {
        kennung: KAUF_ANLEGEN,
        titel: "Kauf und Fristen anlegen",
        steuerlich: false,
        heikel: false,
        angeschlossen: true,
    },
    AktionDef {
        kennung: BARGELD,
        titel: "Bargeld-Ausgabe erfassen",
        steuerlich: false,
        heikel: false,
        angeschlossen: true,
    },
    AktionDef {
        kennung: GARANTIESCHEIN,
        titel: "Garantieschein zuordnen",
        steuerlich: false,
        heikel: false,
        angeschlossen: true,
    },
    AktionDef {
        kennung: BETRIEBSAUSGABE,
        titel: "Betriebsausgabe (EÜR)",
        steuerlich: true,
        heikel: false,
        angeschlossen: true,
    },
    AktionDef {
        kennung: FORDERUNG,
        titel: "Rechnung an Kunden → Forderung",
        steuerlich: true,
        heikel: false,
        angeschlossen: true,
    },
    AktionDef {
        kennung: NEBENKOSTEN,
        titel: "Nebenkostenabrechnung bewerten",
        steuerlich: false,
        heikel: true,
        angeschlossen: true,
    },
    // T3: Gebucht wird erst, wenn die Saldenprobe stimmt; Standard „immer fragen“ (heikel).
    AktionDef {
        kennung: KONTOAUSZUG,
        titel: "Kontoauszug lesen (KI)",
        steuerlich: false,
        heikel: true,
        angeschlossen: true,
    },
];

pub fn aktion(kennung: &str) -> Ergebnis<&'static AktionDef> {
    AKTIONEN
        .iter()
        .find(|a| a.kennung == kennung)
        .ok_or_else(|| Fehler::Ungueltig(format!("Unbekannte Aktion: {kennung}")))
}

/// Klartext einer Aktion (auch für Einträge im Protokoll, die keine Schwelle haben).
pub fn titel(kennung: &str) -> String {
    match kennung {
        "verbindungstest" => "Verbindung testen".into(),
        crate::vertraege::markt::KI_AKTION => "Marktkondition aus Text lesen".into(),
        crate::energie::foto_ki::KI_AKTION => "Zählerstand lesen".into(),
        ERKLAEREN => "Rechenweg erklären".into(),
        SZENARIO => "Szenario vorschlagen".into(),
        crate::berichte::text::KI_AKTION => "Begleittext eines Berichts schreiben".into(), // Schritt 10 · R
        crate::analyse::KI_AKTION => "Aufgefallenes ordnen und formulieren".into(), // Schritt 10 · I
        crate::jahresabschluss::ki::KI_AKTION => "Fehlende Bescheinigungen vorschlagen".into(), // Schritt 8 · J
        super::vorschlag::KI_AKTION => "Vorschlag aus Buchungen ergänzen".into(),
        super::vorschlag::EINORDNEN_AKTION => "Vorschläge aus Buchungen einordnen".into(),
        k => AKTIONEN
            .iter()
            .find(|a| a.kennung == k)
            .map(|a| a.titel.to_string())
            .unwrap_or_else(|| k.to_string()),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Modus {
    /// Automatisch ab dieser Sicherheit in Prozent.
    Automatisch(u8),
    Fragen,
    Aus,
}

impl Modus {
    pub fn kennung(self) -> &'static str {
        match self {
            Modus::Automatisch(_) => "automatisch",
            Modus::Fragen => "fragen",
            Modus::Aus => "aus",
        }
    }

    pub fn text(self) -> String {
        match self {
            Modus::Automatisch(p) => format!("automatisch ab {p} %"),
            Modus::Fragen => "immer fragen".into(),
            Modus::Aus => "aus".into(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Voreinstellung {
    Vorsichtig,
    Ausgewogen,
    Mutig,
}

impl Voreinstellung {
    pub const ALLE: [Voreinstellung; 3] = [
        Voreinstellung::Vorsichtig,
        Voreinstellung::Ausgewogen,
        Voreinstellung::Mutig,
    ];

    pub fn kennung(self) -> &'static str {
        match self {
            Voreinstellung::Vorsichtig => "vorsichtig",
            Voreinstellung::Ausgewogen => "ausgewogen",
            Voreinstellung::Mutig => "mutig",
        }
    }

    pub fn aus_text(text: &str) -> Option<Voreinstellung> {
        Self::ALLE.into_iter().find(|v| v.kennung() == text)
    }

    /// Was diese Voreinstellung für eine Aktion vorsieht.
    ///
    /// Schritt 7: „Kategorie vergeben“ läuft schon ab niedriger Sicherheit von selbst (ausgewogen
    /// und mutig 50 %, vorsichtig 75 %): Die KI ordnet zu, der Mensch korrigiert, was ihm auffällt;
    /// jede Zuordnung der KI ist in der Buchung erkennbar. Darunter fragt die KI nach.
    pub fn modus(self, a: &AktionDef) -> Modus {
        if a.kennung == KATEGORIE {
            return Modus::Automatisch(match self {
                Voreinstellung::Vorsichtig => 75,
                Voreinstellung::Ausgewogen | Voreinstellung::Mutig => 50,
            });
        }
        match (self, a.heikel, a.steuerlich) {
            (Voreinstellung::Mutig, true, _) => Modus::Automatisch(90),
            (_, true, _) => Modus::Fragen,
            (Voreinstellung::Vorsichtig, _, true) => Modus::Fragen,
            (Voreinstellung::Vorsichtig, _, false) => Modus::Automatisch(97),
            (Voreinstellung::Ausgewogen, _, true) => Modus::Automatisch(95),
            (Voreinstellung::Ausgewogen, _, false) => Modus::Automatisch(90),
            (Voreinstellung::Mutig, _, true) => Modus::Automatisch(90),
            (Voreinstellung::Mutig, _, false) => Modus::Automatisch(80),
        }
    }
}

pub fn voreinstellung(h: &Haushalt) -> Ergebnis<Voreinstellung> {
    Ok(
        Voreinstellung::aus_text(&einstellungen::lesen(h, "ki.voreinstellung")?)
            .unwrap_or(Voreinstellung::Ausgewogen),
    )
}

/// Wählt eine Voreinstellung. Abweichende Einstellungen einzelner Aktionen entfallen.
pub fn voreinstellung_waehlen(h: &Haushalt, kennung: &str) -> Ergebnis<()> {
    h.schreibbar()?;
    let v = Voreinstellung::aus_text(kennung)
        .ok_or_else(|| Fehler::Ungueltig("Diese Voreinstellung gibt es nicht.".into()))?;
    let schritt = h.schritt()?;
    h.conn.execute("DELETE FROM ki_schwelle", [])?;
    einstellungen::setzen(h, "ki.voreinstellung", v.kennung())?;
    schritt.commit()
}

/// Gibt es Aktionen, die von der Voreinstellung abweichen?
pub fn hat_abweichungen(h: &Haushalt) -> Ergebnis<bool> {
    Ok(h.conn
        .query_row("SELECT EXISTS(SELECT 1 FROM ki_schwelle)", [], |r| r.get(0))?)
}

/// Die gültige Einstellung einer Aktion.
pub fn schwelle(h: &Haushalt, kennung: &str) -> Ergebnis<Modus> {
    let a = aktion(kennung)?;
    let eigene: Option<(String, i64)> = h
        .conn
        .query_row(
            "SELECT modus, prozent FROM ki_schwelle WHERE aktion = ?1",
            params![kennung],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    Ok(match eigene {
        Some((modus, prozent)) => match modus.as_str() {
            "automatisch" => Modus::Automatisch(prozent.clamp(50, 100) as u8),
            "aus" => Modus::Aus,
            _ => Modus::Fragen,
        },
        None => voreinstellung(h)?.modus(a),
    })
}

/// Stellt eine Aktion abweichend von der Voreinstellung ein. `prozent` zählt nur bei „automatisch“.
pub fn schwelle_setzen(h: &Haushalt, kennung: &str, modus: &str, prozent: i64) -> Ergebnis<()> {
    h.schreibbar()?;
    let a = aktion(kennung)?;
    let neu = match modus {
        "automatisch" if (50..=100).contains(&prozent) => Modus::Automatisch(prozent as u8),
        "automatisch" => {
            return Err(Fehler::Ungueltig(
                "Die Schwelle muss zwischen 50 % und 100 % liegen.".into(),
            ));
        }
        "fragen" => Modus::Fragen,
        "aus" => Modus::Aus,
        _ => {
            return Err(Fehler::Ungueltig("Diese Einstellung gibt es nicht.".into()));
        }
    };
    let schritt = h.schritt()?;
    if neu == voreinstellung(h)?.modus(a) {
        h.conn.execute(
            "DELETE FROM ki_schwelle WHERE aktion = ?1",
            params![kennung],
        )?;
    } else {
        let p = match neu {
            Modus::Automatisch(p) => p as i64,
            _ => 90,
        };
        h.conn.execute(
            "INSERT INTO ki_schwelle(aktion, modus, prozent) VALUES (?1, ?2, ?3)
             ON CONFLICT(aktion) DO UPDATE SET modus = excluded.modus, prozent = excluded.prozent",
            params![kennung, neu.kennung(), p],
        )?;
    }
    h.protokollieren(
        Quelle::Hand,
        "ki_schwelle",
        &format!("{}: {}", a.titel, neu.text()),
    )?;
    schritt.commit()
}

/// Was mit einem Schritt dieser Sicherheit geschieht.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Entscheidung {
    /// Sicher genug: von selbst ausführen.
    Automatisch,
    /// Als Rückfrage mit fertigem Vorschlag zeigen.
    Fragen,
    /// Diese Aktion ist ausgeschaltet: die KI macht hier nichts.
    Aus,
}

/// Entscheidet nach der eingestellten Schwelle. Die Grenze selbst zählt als „sicher genug“.
pub fn entscheiden(h: &Haushalt, kennung: &str, sicherheit: u8) -> Ergebnis<Entscheidung> {
    Ok(match schwelle(h, kennung)? {
        Modus::Automatisch(ab) if sicherheit >= ab => Entscheidung::Automatisch,
        Modus::Automatisch(_) | Modus::Fragen => Entscheidung::Fragen,
        Modus::Aus => Entscheidung::Aus,
    })
}

/// Eine Entscheidung für die Statistik.
pub struct Festhalten<'a> {
    pub aktion: &'a str,
    /// `true` = lief automatisch, `false` = wurde gefragt bzw. nur vorgeschlagen.
    pub automatisch: bool,
    pub sicherheit: u8,
    /// Worum es ging, z. B. ("umsatz", 17) oder ("dokument", 3).
    pub bezug: Option<(&'a str, i64)>,
    /// Der Vorschlag der KI (Kennung, Id …), damit eine spätere Änderung als Korrektur zählt.
    pub wert: &'a str,
    pub auftrag_id: Option<i64>,
}

/// Hält fest, wie ein Schritt ausging. Je Aktion und Bezug zählt nur die neueste Einschätzung.
pub fn festhalten(h: &Haushalt, heute: Tag, f: &Festhalten) -> Ergebnis<i64> {
    h.schreibbar()?;
    aktion(f.aktion)?;
    if let Some((art, id)) = f.bezug {
        h.conn.execute(
            "DELETE FROM ki_entscheidung WHERE aktion = ?1 AND bezug_art = ?2 AND bezug_id = ?3",
            params![f.aktion, art, id],
        )?;
    }
    h.conn.execute(
        "INSERT INTO ki_entscheidung(zeit, tag, aktion, ausgang, sicherheit, bezug_art, bezug_id, wert, auftrag_id)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            zeit_schreiben(OffsetDateTime::now_utc()),
            datum::iso(heute),
            f.aktion,
            if f.automatisch { "automatisch" } else { "gefragt" },
            f.sicherheit.min(100),
            f.bezug.map(|b| b.0),
            f.bezug.map(|b| b.1),
            f.wert,
            f.auftrag_id,
        ],
    )?;
    Ok(h.conn.last_insert_rowid())
}

/// Ein Mensch hat einen Vorschlag der KI geändert. Kein Fehler, wenn es keinen gab.
pub fn korrektur_melden(
    h: &Haushalt,
    kennung: &str,
    bezug_art: &str,
    bezug_id: i64,
) -> Ergebnis<()> {
    h.schreibbar()?;
    h.conn.execute(
        "UPDATE ki_entscheidung SET korrigiert = 1 WHERE aktion = ?1 AND bezug_art = ?2 AND bezug_id = ?3",
        params![kennung, bezug_art, bezug_id],
    )?;
    Ok(())
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Statistik {
    pub automatisch: i64,
    pub gefragt: i64,
    pub korrigiert: i64,
}

/// Zahlen der letzten 90 Tage (Stichtag eingeschlossen) für eine Aktion.
///
/// „Korrigiert“ heißt: Ein Mensch hat den Vorschlag der KI geändert. Bei Kategorien ist das an
/// der Herkunft „von Hand“ mit anderer Kategorie zu sehen, bei Dokumenten an einer anderen Art.
pub fn statistik(h: &Haushalt, kennung: &str, heute: Tag) -> Ergebnis<Statistik> {
    let von = datum::iso(heute - Duration::days(STATISTIK_TAGE - 1));
    let bis = datum::iso(heute);
    Ok(h.conn.query_row(
        "SELECT
            COALESCE(SUM(e.ausgang = 'automatisch'), 0),
            COALESCE(SUM(e.ausgang = 'gefragt'), 0),
            COALESCE(SUM(
                e.korrigiert = 1
                OR (e.aktion = 'kategorie' AND e.bezug_art = 'umsatz' AND EXISTS(
                        SELECT 1 FROM umsatz u WHERE u.id = e.bezug_id
                          AND u.kategorie_herkunft = 'hand'
                          AND COALESCE(CAST(u.kategorie_id AS TEXT), '') <> e.wert))
                OR (e.aktion = 'dokumentart' AND e.bezug_art = 'dokument' AND EXISTS(
                        SELECT 1 FROM dokument d WHERE d.id = e.bezug_id
                          AND d.art NOT IN ('unbekannt', e.wert)))
                OR (e.aktion = 'garantieschein' AND e.bezug_art = 'dokument' AND EXISTS(
                        SELECT 1 FROM kauf_beleg b WHERE b.dokument_id = e.bezug_id
                          AND 'kauf:' || b.kauf_id <> e.wert))
                OR (e.aktion = 'zahlung_verknuepfen' AND e.bezug_art = 'kauf' AND EXISTS(
                        SELECT 1 FROM kauf k WHERE k.id = e.bezug_id AND k.zahlung_quelle = 'hand'
                          AND COALESCE('umsatz:' || k.umsatz_id, k.zahlung) <> e.wert))
            ), 0)
         FROM ki_entscheidung e WHERE e.aktion = ?1 AND e.tag BETWEEN ?2 AND ?3",
        params![kennung, von, bis],
        |r| {
            Ok(Statistik {
                automatisch: r.get(0)?,
                gefragt: r.get(1)?,
                korrigiert: r.get(2)?,
            })
        },
    )?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn voreinstellungen_wie_festgelegt() {
        let normal = aktion(KATEGORIE).unwrap();
        let steuer = aktion(BETRIEBSAUSGABE).unwrap();
        let heikel = aktion(NEBENKOSTEN).unwrap();
        // Schritt 7: Kategorien laufen schon ab 50 % (vorsichtig 75 %) von selbst.
        assert_eq!(
            Voreinstellung::Ausgewogen.modus(normal),
            Modus::Automatisch(50)
        );
        assert_eq!(Voreinstellung::Mutig.modus(normal), Modus::Automatisch(50));
        let dokument = aktion(DOKUMENTART).unwrap();
        assert_eq!(
            Voreinstellung::Ausgewogen.modus(dokument),
            Modus::Automatisch(90)
        );
        assert_eq!(
            Voreinstellung::Ausgewogen.modus(steuer),
            Modus::Automatisch(95)
        );
        assert_eq!(Voreinstellung::Ausgewogen.modus(heikel), Modus::Fragen);
        assert_eq!(
            Voreinstellung::Vorsichtig.modus(normal),
            Modus::Automatisch(75)
        );
        assert_eq!(
            Voreinstellung::Vorsichtig.modus(dokument),
            Modus::Automatisch(97)
        );
        assert_eq!(Voreinstellung::Vorsichtig.modus(steuer), Modus::Fragen);
        assert_eq!(
            Voreinstellung::Mutig.modus(dokument),
            Modus::Automatisch(80)
        );
        assert_eq!(Voreinstellung::Mutig.modus(steuer), Modus::Automatisch(90));
        assert_eq!(Modus::Automatisch(90).text(), "automatisch ab 90 %");
    }
}
