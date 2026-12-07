//! Personen, Konten und Umsätze anlegen. In Schritt 0 nur das Nötigste für den Beispielhaushalt;
//! Import, Abgleich und Kategorien folgen in Schritt 1 und 2.

use crate::datei::{Haushalt, Quelle};
use crate::datum::{self, Tag};
use crate::fehler::{Ergebnis, Fehler};
use crate::geld::Cent;
use rusqlite::params;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KontoArt {
    Giro,
    Tagesgeld,
    Kreditkarte,
    Bargeld,
    Kredit,
    Betrieb,
}

impl KontoArt {
    pub fn als_text(self) -> &'static str {
        match self {
            KontoArt::Giro => "giro",
            KontoArt::Tagesgeld => "tagesgeld",
            KontoArt::Kreditkarte => "kreditkarte",
            KontoArt::Bargeld => "bargeld",
            KontoArt::Kredit => "kredit",
            KontoArt::Betrieb => "betrieb",
        }
    }
}

/// Wie die Daten eines Kontos hereinkommen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Zugang {
    Import,
    Auszug,
    VonHand,
}

impl Zugang {
    pub fn als_text(self) -> &'static str {
        match self {
            Zugang::Import => "import",
            Zugang::Auszug => "auszug",
            Zugang::VonHand => "von_hand",
        }
    }

    pub fn anzeige(text: &str) -> &'static str {
        match text {
            "import" => "Import aus App (CSV)",
            "auszug" => "nur Kontoauszüge",
            _ => "von Hand",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stufe {
    Vorgemerkt,
    Gebucht,
    Nachgewiesen,
}

impl Stufe {
    pub fn als_text(self) -> &'static str {
        match self {
            Stufe::Vorgemerkt => "vorgemerkt",
            Stufe::Gebucht => "gebucht",
            Stufe::Nachgewiesen => "nachgewiesen",
        }
    }
}

pub struct NeuesKonto<'a> {
    pub name: &'a str,
    pub bank: &'a str,
    pub art: KontoArt,
    pub besitzer: &'a str,
    pub zugang: Zugang,
    pub haushaltskonto: bool,
    pub anfangsdatum: Tag,
    pub anfangssaldo: Cent,
}

pub fn person_anlegen(h: &Haushalt, name: &str) -> Ergebnis<i64> {
    h.schreibbar()?;
    h.conn
        .execute("INSERT INTO person(name) VALUES (?1)", params![name])?;
    Ok(h.conn.last_insert_rowid())
}

pub fn konto_anlegen(h: &Haushalt, k: &NeuesKonto) -> Ergebnis<i64> {
    h.schreibbar()?;
    if k.name.trim().is_empty() {
        return Err(Fehler::Ungueltig("Das Konto braucht einen Namen.".into()));
    }
    let sortierung: i64 = h.conn.query_row(
        "SELECT COALESCE(MAX(sortierung), 0) + 1 FROM konto",
        [],
        |r| r.get(0),
    )?;
    h.conn.execute(
        "INSERT INTO konto(name, bank, art, besitzer, zugang, haushaltskonto, anfangsdatum, anfangssaldo_cent, sortierung)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            k.name,
            k.bank,
            k.art.als_text(),
            k.besitzer,
            k.zugang.als_text(),
            k.haushaltskonto,
            datum::iso(k.anfangsdatum),
            k.anfangssaldo.als_cent(),
            sortierung
        ],
    )?;
    let id = h.conn.last_insert_rowid();
    h.protokollieren(
        Quelle::Hand,
        "konto",
        &format!("Konto „{}“ angelegt", k.name),
    )?;
    Ok(id)
}

pub struct NeuerUmsatz<'a> {
    pub konto_id: i64,
    pub datum: Tag,
    pub betrag: Cent,
    pub gegenpartei: &'a str,
    pub verwendungszweck: &'a str,
    pub stufe: Stufe,
    pub quelle: &'a str,
    pub kategorie: Option<&'a str>,
}

pub fn umsatz_erfassen(h: &Haushalt, u: &NeuerUmsatz) -> Ergebnis<i64> {
    h.schreibbar()?;
    h.conn.execute(
        "INSERT INTO umsatz(konto_id, datum, betrag_cent, gegenpartei, verwendungszweck, stufe, quelle, kategorie)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            u.konto_id,
            datum::iso(u.datum),
            u.betrag.als_cent(),
            u.gegenpartei,
            u.verwendungszweck,
            u.stufe.als_text(),
            u.quelle,
            u.kategorie
        ],
    )?;
    Ok(h.conn.last_insert_rowid())
}

/// Endsaldo eines Kontoauszugs festhalten.
pub fn nachweis_erfassen(
    h: &Haushalt,
    konto_id: i64,
    bis: Tag,
    endsaldo: Cent,
    quelle: &str,
) -> Ergebnis<i64> {
    h.schreibbar()?;
    h.conn.execute(
        "INSERT INTO nachweis(konto_id, bis, endsaldo_cent, quelle) VALUES (?1, ?2, ?3, ?4)",
        params![konto_id, datum::iso(bis), endsaldo.als_cent(), quelle],
    )?;
    Ok(h.conn.last_insert_rowid())
}

/// Nach jedem Buchen neuer Umsätze aufrufen – egal ob aus Auszug, Export oder von Hand.
/// Ordnet Kategorien und Umbuchungen zu (AP3) und erfüllt Planposten (AP5).
pub fn nach_dem_buchen(h: &Haushalt, neue_umsaetze: &[i64]) -> Ergebnis<()> {
    if neue_umsaetze.is_empty() {
        return Ok(());
    }
    crate::kategorien::nach_dem_buchen(h, neue_umsaetze)?;
    crate::plan::nach_dem_buchen(h, neue_umsaetze)?;
    crate::vertraege::nach_dem_buchen(h, neue_umsaetze)?; // P3: Wächter, Vertrag ↔ Abbuchung
    crate::besitz::nach_dem_buchen(h, neue_umsaetze)?; // P4: Kauf ↔ Zahlung
    crate::ki::nach_dem_buchen(h, neue_umsaetze)?; // S5: Zahlung mit Beleg verknüpfen (KI)
    crate::abschluss::nach_dem_buchen(h, neue_umsaetze)?; // P2: Nachträge in abgeschlossenen Monaten
    crate::betrieb::nach_dem_buchen(h, neue_umsaetze)?; // S2: Forderung bezahlt → EÜR-Einnahme
    crate::steuermappe::nach_dem_buchen(h, neue_umsaetze)?; // S1: Zahlung zu einem Steuerfall
    crate::vorschlaege::nach_dem_buchen(h, neue_umsaetze)?; // R3: Vertrag, Planposten, Besitz
    Ok(())
}

/// Entfernt einen Umsatz samt allem, was an ihm hängt (Quellenzeilen, Aufteilung,
/// Gegenbuchung, Planerfüllung). Nur für Fälle, in denen die Bank ihn nicht mehr meldet
/// (entfallene Vormerkung) – Gebuchtes wird nie still gelöscht.
pub fn umsatz_entfernen(h: &Haushalt, umsatz_id: i64) -> Ergebnis<()> {
    h.schreibbar()?;
    let schritt = h.schritt()?;
    h.conn.execute(
        "UPDATE umsatz SET gegenbuchung_id = NULL WHERE gegenbuchung_id = ?1",
        params![umsatz_id],
    )?;
    // Ein Kauf, dessen Zahlung verschwindet, wartet wieder auf seine Zahlung (P4).
    h.conn.execute(
        "UPDATE kauf SET zahlung = 'wartet', umsatz_id = NULL WHERE umsatz_id = ?1",
        params![umsatz_id],
    )?;
    // Schritt 9 · G: Verbindungen Gutschrift ↔ Kauf, an denen dieser Umsatz hängt, verschwinden
    // mit ihm – eine später vergebene gleiche Kennung darf sie nicht erben. War er der Kauf eines
    // Gegenstands, den eine Gutschrift als „zurückgegeben“ vermerkt hat, bleibt dieser Vermerk.
    for tabelle in ["erstattung", "erstattung_abgelehnt"] {
        let vorhanden: bool = h.conn.query_row(
            "SELECT count(*) > 0 FROM sqlite_master WHERE type = 'table' AND name = ?1",
            params![tabelle],
            |r| r.get(0),
        )?;
        if vorhanden {
            h.conn.execute(
                &format!(
                    "DELETE FROM {tabelle} WHERE gutschrift_umsatz_id = ?1 OR ausgabe_umsatz_id = ?1"
                ),
                params![umsatz_id],
            )?;
        }
    }
    for tabelle in crate::buchungen::ANHAENGENDE_TABELLEN {
        let vorhanden: bool = h.conn.query_row(
            "SELECT count(*) > 0 FROM sqlite_master WHERE type = 'table' AND name = ?1",
            params![tabelle],
            |r| r.get(0),
        )?;
        if vorhanden {
            h.conn.execute(
                &format!("DELETE FROM {tabelle} WHERE umsatz_id = ?1"),
                params![umsatz_id],
            )?;
        }
    }
    h.conn
        .execute("DELETE FROM umsatz WHERE id = ?1", params![umsatz_id])?;
    schritt.commit()
}

/// Tabellen mit einer Spalte `umsatz_id`, deren Zeilen mit dem Umsatz verschwinden.
const ANHAENGENDE_TABELLEN: &[&str] = &[
    "steuer_zuordnung", // zuerst: verweist auf umsatz_teil
    "umsatz_quelle",
    "umsatz_teil",
    "umsatz_beleg",
];
