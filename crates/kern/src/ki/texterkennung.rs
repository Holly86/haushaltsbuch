//! Texterkennung für Scans und Fotos – lokal, mit der Texterkennung von Windows
//! (`Windows.Media.Ocr`). Nichts verlässt dabei den PC.
//!
//! Unter anderen Betriebssystemen gibt es sie nicht: [`text_erkennen`] liefert dann `Ok(None)`,
//! und der Aufrufer fragt wie bisher nach.

use crate::Ergebnis;
use serde::Serialize;

/// Höchstens so viele Seiten eines PDFs werden gelesen.
pub const HOECHSTENS_SEITEN: u32 = 8;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Verfuegbarkeit {
    pub verfuegbar: bool,
    /// Fertiger Satz für die Oberfläche.
    pub text: String,
}

/// Liest Text aus einem Bild (JPEG, PNG, …) oder einem PDF ohne Textebene.
///
/// - `Ok(Some(text))`: Text erkannt (kann unvollständig sein – harte Fakten immer gegenprüfen).
/// - `Ok(None)`: Auf diesem System gibt es keine Texterkennung, oder es wurde kein Text gefunden.
/// - `Err(..)`: Die Texterkennung ist da, kann aber nicht arbeiten (z. B. fehlt das deutsche
///   Sprachpaket); der Satz erklärt, was zu tun ist.
pub fn text_erkennen(bild_oder_pdf: &[u8]) -> Ergebnis<Option<String>> {
    system::text_erkennen(bild_oder_pdf)
}

/// Kann dieses System Texte in Scans und Fotos lesen?
pub fn verfuegbar() -> Verfuegbarkeit {
    system::verfuegbar()
}

#[cfg(not(windows))]
mod system {
    use super::Verfuegbarkeit;
    use crate::Ergebnis;

    pub fn text_erkennen(_inhalt: &[u8]) -> Ergebnis<Option<String>> {
        Ok(None)
    }

    pub fn verfuegbar() -> Verfuegbarkeit {
        Verfuegbarkeit {
            verfuegbar: false,
            text: "Auf diesem System gibt es keine Texterkennung. Scans und Fotos kommen als Rückfrage.".into(),
        }
    }
}

#[cfg(windows)]
mod system {
    use super::{HOECHSTENS_SEITEN, Verfuegbarkeit};
    use crate::{Ergebnis, Fehler};
    use windows::Data::Pdf::{PdfDocument, PdfPageRenderOptions};
    use windows::Globalization::Language;
    use windows::Graphics::Imaging::{BitmapDecoder, BitmapPixelFormat, SoftwareBitmap};
    use windows::Media::Ocr::OcrEngine;
    use windows::Storage::Streams::{DataWriter, InMemoryRandomAccessStream};
    use windows::core::HSTRING;

    const SPRACHPAKET_FEHLT: &str = "Die Texterkennung von Windows hat kein deutsches Sprachpaket. Bitte in den Windows-Einstellungen unter „Zeit und Sprache › Sprache und Region“ bei Deutsch die Funktion „Optische Zeichenerkennung“ hinzufügen.";

    fn fehler(_: windows::core::Error) -> Fehler {
        Fehler::Ungueltig(
            "Die Texterkennung von Windows konnte dieses Dokument nicht lesen.".into(),
        )
    }

    /// Die Texterkennung für Deutsch; fehlt das Sprachpaket, gibt es keine.
    fn deutsch() -> Option<OcrEngine> {
        let sprache = Language::CreateLanguage(&HSTRING::from("de-DE")).ok()?;
        if !OcrEngine::IsLanguageSupported(&sprache).unwrap_or(false) {
            return None;
        }
        OcrEngine::TryCreateFromLanguage(&sprache).ok()
    }

    pub fn verfuegbar() -> Verfuegbarkeit {
        match deutsch() {
            Some(_) => Verfuegbarkeit {
                verfuegbar: true,
                text: "Scans und Fotos werden auf diesem PC mit der Texterkennung von Windows gelesen (Deutsch).".into(),
            },
            None => Verfuegbarkeit {
                verfuegbar: false,
                text: SPRACHPAKET_FEHLT.into(),
            },
        }
    }

    /// Legt die Bytes in einen Datenstrom im Arbeitsspeicher, Leseposition am Anfang.
    fn als_strom(inhalt: &[u8]) -> windows::core::Result<InMemoryRandomAccessStream> {
        let strom = InMemoryRandomAccessStream::new()?;
        let schreiber = DataWriter::CreateDataWriter(&strom)?;
        schreiber.WriteBytes(inhalt)?;
        schreiber.StoreAsync()?.join()?;
        schreiber.FlushAsync()?.join()?;
        // Der Strom gehört weiter uns; der Schreiber gibt ihn frei.
        schreiber.DetachStream()?;
        strom.Seek(0)?;
        Ok(strom)
    }

    /// Erkennt den Text eines Bildes, das als Datenstrom vorliegt (PNG, JPEG, BMP, TIFF …).
    fn bild_lesen(
        maschine: &OcrEngine,
        strom: &InMemoryRandomAccessStream,
    ) -> windows::core::Result<String> {
        let dekoder = BitmapDecoder::CreateAsync(strom)?.join()?;
        let bild = dekoder.GetSoftwareBitmapAsync()?.join()?;
        let bild: SoftwareBitmap = SoftwareBitmap::Convert(&bild, BitmapPixelFormat::Bgra8)?;
        let ergebnis = maschine.RecognizeAsync(&bild)?.join()?;
        let zeilen = ergebnis.Lines()?;
        let mut text = String::new();
        for i in 0..zeilen.Size()? {
            text.push_str(&zeilen.GetAt(i)?.Text()?.to_string_lossy());
            text.push('\n');
        }
        Ok(text)
    }

    fn pdf_lesen(maschine: &OcrEngine, inhalt: &[u8]) -> windows::core::Result<String> {
        let dokument = PdfDocument::LoadFromStreamAsync(&als_strom(inhalt)?)?.join()?;
        let mut text = String::new();
        for nr in 0..dokument.PageCount()?.min(HOECHSTENS_SEITEN) {
            let seite = dokument.GetPage(nr)?;
            // Breit genug für kleine Schrift, aber unter der Höchstgröße der Texterkennung.
            let optionen = PdfPageRenderOptions::new()?;
            optionen.SetDestinationWidth(2000u32.min(OcrEngine::MaxImageDimension()?))?;
            let bild = InMemoryRandomAccessStream::new()?;
            seite
                .RenderWithOptionsToStreamAsync(&bild, &optionen)?
                .join()?;
            bild.Seek(0)?;
            text.push_str(&bild_lesen(maschine, &bild)?);
            text.push('\n');
        }
        Ok(text)
    }

    pub fn text_erkennen(inhalt: &[u8]) -> Ergebnis<Option<String>> {
        if inhalt.is_empty() {
            return Ok(None);
        }
        let Some(maschine) = deutsch() else {
            return Err(Fehler::Ungueltig(SPRACHPAKET_FEHLT.into()));
        };
        let text = if inhalt.starts_with(b"%PDF") {
            pdf_lesen(&maschine, inhalt)
        } else {
            als_strom(inhalt).and_then(|strom| bild_lesen(&maschine, &strom))
        }
        .map_err(fehler)?;
        Ok(Some(text).filter(|t| !t.trim().is_empty()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg(not(windows))]
    fn ohne_windows_ehrlich_nicht_verfuegbar() {
        assert_eq!(text_erkennen(b"\x89PNG kein echtes Bild").unwrap(), None);
        assert!(!verfuegbar().verfuegbar);
    }
}
