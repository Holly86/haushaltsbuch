//! Einstellungen des Haushalts. Jede Einstellung hat einen Standardwert.
//! Geheimnisse (Zugänge, Schlüssel) liegen nur in der verschlüsselten Datei
//! und werden nirgends im Klartext angezeigt oder exportiert.

use crate::datei::{Haushalt, Quelle};
use crate::fehler::{Ergebnis, Fehler};
use rusqlite::params;
use serde::Serialize;

// Schritt 4 · T1: Seite Einstellungen (Anzeige und Prüfung je Art, Ort jeder Einstellung,
// Reiter Berechnung und Haushalt).
pub mod haushalt;
pub mod orte;
pub mod seite;
pub mod wert;
// ── U4 Kleinigkeiten: Mehrfachauswahl von Kategorien (z. B. „Notwendige Budgets“) ──
pub mod kategorien_wahl;

/// Monate als Auswahl (gespeichert wird die Nummer, 1 = Januar).
pub const MONATE: [(&str, &str); 12] = [
    ("1", "Januar"),
    ("2", "Februar"),
    ("3", "März"),
    ("4", "April"),
    ("5", "Mai"),
    ("6", "Juni"),
    ("7", "Juli"),
    ("8", "August"),
    ("9", "September"),
    ("10", "Oktober"),
    ("11", "November"),
    ("12", "Dezember"),
];

pub struct Definition {
    pub schluessel: &'static str,
    pub titel: &'static str,
    pub hinweis: &'static str,
    pub standard: &'static str,
    pub geheim: bool,
    /// Wie der Wert gelesen, geprüft und angezeigt wird (Schritt 4: Seite Einstellungen › Berechnung).
    pub art: Art,
}

/// Art eines Einstellungswerts. Gespeichert wird immer Text; Beträge in ganzen Cent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Art {
    /// Freier Text (einzeilig).
    Text,
    /// Mehrzeiliger Text oder Liste.
    Mehrzeilig,
    /// Ganze Zahl mit Einheit im Klartext, z. B. „Tage“, „Minuten“.
    Zahl(&'static str),
    /// Geldbetrag, gespeichert in ganzen Cent.
    Betrag,
    /// Prozent (ganze Zahl).
    Prozent,
    /// „ja“ oder „nein“.
    JaNein,
    /// Eine Auswahl: (gespeicherter Wert, Klartext).
    Wahl(&'static [(&'static str, &'static str)]),
    /// Mehrere Kategorien (Schritt 5 · U4): gespeichert als Kennungen mit Komma getrennt
    /// („lebensmittel,wohnen“), Kategorien ohne Kennung als „id:42“. Angezeigt mit Namen,
    /// eingegeben mit Kästchen (siehe [`kategorien_wahl`]).
    Kategorien,
}

pub const DEFINITIONEN: &[Definition] = &[
    Definition {
        schluessel: "sicherheit.sperren_nach_minuten",
        titel: "Automatisch sperren nach",
        hinweis: "Minuten ohne Eingabe, bis das Programm sperrt.",
        standard: "15",
        geheim: false,
        art: Art::Zahl("Minuten"),
    },
    Definition {
        schluessel: "sicherung.ziel",
        titel: "Sicherungsziel",
        hinweis: "Ordner auf USB-Stick oder NAS. Leer heißt: noch kein Ziel.",
        standard: "",
        geheim: false,
        art: Art::Text,
    },
    Definition {
        schluessel: "sicherung.automatisch",
        titel: "Automatisch sichern",
        hinweis: "Täglich, beim ersten Öffnen nach 03:00.",
        standard: "taeglich",
        geheim: false,
        art: Art::Wahl(&[
            ("taeglich", "täglich, beim ersten Öffnen nach 03:00"),
            ("aus", "aus"),
        ]),
    },
    Definition {
        schluessel: "ki.schluessel",
        titel: "KI-Schlüssel",
        hinweis: "Eigener Schlüssel beim KI-Anbieter. Ohne Schlüssel bleibt die KI aus.",
        standard: "",
        geheim: true,
        art: Art::Text,
    },
    Definition {
        schluessel: "rechnen.gehaelter_prozent",
        titel: "Erwartete Gehälter zählen mit",
        hinweis: "Prozent für die Prognose „mit Sicherheit“.",
        standard: "90",
        geheim: false,
        art: Art::Prozent,
    },
    Definition {
        schluessel: "rechnen.mindestreserve_cent",
        titel: "Mindestreserve",
        hinweis: "Wird vom freien Betrag immer abgezogen.",
        standard: "100000",
        geheim: false,
        art: Art::Betrag,
    },
    Definition {
        schluessel: "kalender.bundesland",
        titel: "Feiertage für Bankarbeitstage",
        hinweis: "Bundesland, dessen Feiertage gelten.",
        standard: "NI",
        geheim: false,
        art: Art::Wahl(&crate::plan::kalender::BUNDESLAENDER),
    },
    // ── AP1 Import ──
    Definition {
        schluessel: "import.abgleich_tage",
        titel: "Gleiche Buchung aus mehreren Quellen",
        hinweis: "So viele Tage dürfen Buchungstag oder Wertstellung abweichen, damit derselbe Betrag mit ähnlichem Text als dieselbe Buchung gilt.",
        standard: "3",
        geheim: false,
        art: Art::Zahl("Tage"),
    },
    // ── AP2 Eingang ──

    // ── AP3 Kategorien und Regeln ──
    Definition {
        schluessel: "kategorien.regelvorschlag_ab",
        titel: "Regel vorschlagen ab",
        hinweis: "So oft gleich von Hand zugeordnet, dann schlägt das Programm eine Regel vor.",
        standard: "3",
        geheim: false,
        art: Art::Zahl("Korrekturen"),
    },
    Definition {
        schluessel: "kategorien.umbuchung_tage",
        titel: "Umbuchung: Gegenstück bis",
        hinweis: "Tage Abstand, in denen das Gegenstück einer Umbuchung gesucht wird. Über ein Wochenende mit Feiertag braucht eine Überweisung oft vier bis fünf Tage.",
        standard: "5",
        geheim: false,
        art: Art::Zahl("Tage"),
    },
    // ── AP4 Aufgaben und Erfassen ──
    Definition {
        schluessel: "aufgaben.auszug_fehlt_nach_tagen",
        titel: "Kontoauszug fehlt nach",
        hinweis: "Tage ohne neuen Kontoauszug, bis „Zu erledigen“ an den Auszug erinnert.",
        standard: "35",
        geheim: false,
        art: Art::Zahl("Tage"),
    },
    // ── AP5 Plan und Liquidität ──
    Definition {
        schluessel: "plan.untergrenze_je_konto_cent",
        titel: "Untergrenze je Konto",
        hinweis: "Fällt ein Konto in der Vorschau unter diesen Betrag, meldet das Programm einen Engpass. 0,00 € heißt: erst im Minus.",
        standard: "0",
        geheim: false,
        art: Art::Betrag,
    },
    // ── P1 Planen ──
    Definition {
        schluessel: "plan.knapp_unter_cent",
        titel: "Anschaffung gilt als knapp unter",
        hinweis: "Bleibt nach einer Anschaffung am knappsten Tag weniger als dieser Betrag frei, zeigt „Leisten wir uns das?“ Gelb statt Grün.",
        standard: "50000",
        geheim: false,
        art: Art::Betrag,
    },
    Definition {
        schluessel: "plan.ruecklage_warnen_tage",
        titel: "Rücklage: erinnern vor Fälligkeit",
        hinweis: "So viele Tage vor der Fälligkeit erinnert „Zu erledigen“, wenn eine Rücklage mit ihrer Zuführung das Ziel nicht erreicht.",
        standard: "60",
        geheim: false,
        art: Art::Zahl("Tage"),
    },
    Definition {
        schluessel: "plan.schaetzung_monate",
        titel: "Ausgaben ohne Budget schätzen aus",
        hinweis: "Durchschnitt der letzten vollen Monate (mindestens zwei müssen vorliegen) für wechselnde Ausgaben ohne Budget. 0 heißt: nicht schätzen.",
        standard: "3",
        geheim: false,
        art: Art::Zahl("Monate"),
    },
    Definition {
        schluessel: "plan.notwendige_budgets",
        titel: "Notwendige Budgets",
        hinweis: "Kategorien, deren Budgets zu den notwendigen Ausgaben zählen (für die Reichweite der Notfallreserve). Unterkategorien zählen mit. Feste Ausgaben zählen immer.",
        standard: "lebensmittel,wohnen,energie,mobilitaet,gesundheit,kinder",
        geheim: false,
        art: Art::Kategorien,
    },
    Definition {
        schluessel: "plan.notfall_ziel_monate",
        titel: "Notfallreserve: Ziel",
        hinweis: "So viele Monate soll die Notfallreserve die notwendigen Ausgaben decken.",
        standard: "3",
        geheim: false,
        art: Art::Zahl("Monate"),
    },
    // ── P2 Monatsabschluss ──
    Definition {
        schluessel: "abschluss.beleg_ab_cent",
        titel: "Beleg nötig ab",
        hinweis: "Ausgaben ab diesem Betrag ohne Beleg zeigt der Monatsabschluss als „Beleg fehlt“. Lastschriften, geplante feste Zahlungen und Umbuchungen zählen nicht.",
        standard: "10000",
        geheim: false,
        art: Art::Betrag,
    },
    Definition {
        schluessel: "abschluss.erinnern_nach_tagen",
        titel: "An den Monatsabschluss erinnern nach",
        hinweis: "Tage nach Monatsende, nach denen „Zu erledigen“ an den Abschluss erinnert, auch wenn noch Kontoauszüge fehlen. Sind alle da, erinnert es sofort.",
        standard: "10",
        geheim: false,
        art: Art::Zahl("Tage"),
    },
    // ── P3 Verträge und Wächter ──
    Definition {
        schluessel: "vertraege.frist_vorlauf_tage",
        titel: "Fristen melden ab",
        hinweis: "So viele Tage vor Ablauf erscheint eine Frist (Kündigung, Zinsbindung, 0-%-Phase, Angebot) in „Zu erledigen“.",
        standard: "30",
        geheim: false,
        art: Art::Zahl("Tage"),
    },
    Definition {
        schluessel: "waechter.doppelt_tage",
        titel: "Doppelte Abbuchung: Abstand bis",
        hinweis: "Tage, in denen zwei gleiche Lastschriften desselben Gläubigers als doppelt gemeldet werden.",
        standard: "5",
        geheim: false,
        art: Art::Zahl("Tage"),
    },
    Definition {
        schluessel: "waechter.rueckblick_tage",
        titel: "Wächter: Rückblick",
        hinweis: "Abbuchungen, die älter sind als so viele Tage, meldet der Wächter nicht mehr (z. B. beim Einlesen alter Auszüge).",
        standard: "60",
        geheim: false,
        art: Art::Zahl("Tage"),
    },
    Definition {
        schluessel: "waechter.beobachtung_tage",
        titel: "Neue Lastschrift: Konto bekannt seit",
        hinweis: "Erst wenn das Programm ein Konto so viele Tage kennt, meldet es eine Lastschrift als „erstmals“.",
        standard: "45",
        geheim: false,
        art: Art::Zahl("Tage"),
    },
    // ── P4 Besitz und Energie ──
    Definition {
        schluessel: "besitz.frist_vorlauf_tage",
        titel: "Fristen von Gegenständen melden",
        hinweis: "So viele Tage vor dem Ende von Gewährleistung, Beweislastumkehr oder Herstellergarantie erscheint die Frist in „Zu erledigen“.",
        standard: "30",
        geheim: false,
        art: Art::Zahl("Tage"),
    },
    Definition {
        schluessel: "besitz.widerruf_vorlauf_tage",
        titel: "Rückgabefrist melden",
        hinweis: "So viele Tage vor dem Ende der Rückgabefrist (online gekauft, 14 Tage) fragt „Zu erledigen“: behalten oder zurückgeben?",
        standard: "7",
        geheim: false,
        art: Art::Zahl("Tage"),
    },
    Definition {
        schluessel: "besitz.gegenstand_ab_cent",
        titel: "Gegenstand anlegen ab",
        hinweis: "Kassenbons und Rechnungen unter diesem Betrag werden nur abgelegt, ohne Gegenstand mit Fristen.",
        standard: "2500",
        geheim: false,
        art: Art::Betrag,
    },
    Definition {
        schluessel: "besitz.zahlung_tage",
        titel: "Zahlung zum Kauf suchen",
        hinweis: "So viele Tage vor und nach dem Kauf (bzw. der Lieferung) wird eine Zahlung mit gleichem Betrag und ähnlichem Händlernamen gesucht.",
        standard: "10",
        geheim: false,
        art: Art::Zahl("Tage"),
    },
    // ── Schritt 6 · R3: Vorschläge aus Buchungen ──
    Definition {
        schluessel: "vorschlaege.vertrag",
        titel: "Verträge in Buchungen erkennen",
        hinweis: "Nach jedem Einlesen fragt das Programm bei wiederkehrenden Abbuchungen (oder einer Lastschrift mit Vertrags-Kategorie wie Versicherung, Miete, Strom), ob ein Vertrag dahintersteckt – mit vorausgefülltem Formular.",
        standard: "ja",
        geheim: false,
        art: Art::JaNein,
    },
    Definition {
        schluessel: "vorschlaege.mindestens_zahlungen",
        titel: "Wiederkehrend ab",
        hinweis: "So viele Zahlungen an dieselbe Gegenpartei im gleichen Abstand (Monat, Vierteljahr, Halbjahr, Jahr) mit ähnlichem Betrag braucht ein Vorschlag für Vertrag oder Planposten. Mindestens 2.",
        standard: "2",
        geheim: false,
        art: Art::Zahl("Zahlungen"),
    },
    Definition {
        schluessel: "vorschlaege.planposten",
        titel: "Planposten aus Buchungen vorschlagen",
        hinweis: "Regelmäßige Ein- und Ausgaben (auch Gehalt), die noch keinen Posten im Monatsblatt haben, als Planposten vorschlagen.",
        standard: "ja",
        geheim: false,
        art: Art::JaNein,
    },
    Definition {
        schluessel: "vorschlaege.besitz",
        titel: "Käufe für Besitz vorschlagen",
        hinweis: "Käufe in Kategorien wie Elektronik, Haushaltsgeräte oder Möbel als Gegenstand mit Garantie und Rückgabefrist vorschlagen.",
        standard: "ja",
        geheim: false,
        art: Art::JaNein,
    },
    Definition {
        schluessel: "vorschlaege.besitz_ab_cent",
        titel: "Kauf vorschlagen ab",
        hinweis: "Erst ab diesem Betrag fragt das Programm, ob ein Kauf in Besitz aufgenommen werden soll.",
        standard: "15000",
        geheim: false,
        art: Art::Betrag,
    },
    Definition {
        schluessel: "energie.abweichung_prozent",
        titel: "Energie: deutliche Abweichung ab",
        hinweis: "Prozent der Abschläge. Erst wenn die voraussichtliche Nachzahlung oder Erstattung mindestens so groß ist (und den Betrag unten erreicht), erscheint ein Hinweis.",
        standard: "15",
        geheim: false,
        art: Art::Prozent,
    },
    Definition {
        schluessel: "energie.abweichung_cent",
        titel: "Energie: Abweichung mindestens",
        hinweis: "Betrag, den die voraussichtliche Nachzahlung oder Erstattung mindestens erreichen muss, damit ein Hinweis erscheint.",
        standard: "5000",
        geheim: false,
        art: Art::Betrag,
    },
    // ── P5 KI und Automatik ──
    Definition {
        schluessel: "ki.aktiv",
        titel: "KI verwenden",
        hinweis: "Ohne KI rechnet alles weiter; Unklares wird zur Rückfrage.",
        standard: "nein",
        geheim: false,
        art: Art::JaNein,
    },
    Definition {
        schluessel: "ki.adresse",
        titel: "Adresse des KI-Anbieters",
        hinweis: "Basis-Adresse einer OpenAI-kompatiblen Schnittstelle, z. B. https://api.openai.com/v1.",
        standard: "https://api.openai.com/v1",
        geheim: false,
        art: Art::Text,
    },
    Definition {
        schluessel: "ki.modell",
        titel: "KI-Modell",
        hinweis: "Name des Modells beim Anbieter. Ohne Modell bleibt die KI aus.",
        standard: "",
        geheim: false,
        art: Art::Text,
    },
    Definition {
        schluessel: "ki.zeitlimit_sekunden",
        titel: "KI: höchstens warten",
        hinweis: "Sekunden, nach denen ein Auftrag abgebrochen wird (5 bis 1800). Auf ein lokales Modell (auf diesem PC oder im eigenen Netz) wartet das Programm mindestens 300 Sekunden – es braucht oft mehrere Minuten.",
        standard: "60",
        geheim: false,
        art: Art::Zahl("Sekunden"),
    },
    Definition {
        schluessel: "ki.monatsbudget_cent",
        titel: "KI-Monatsbudget",
        hinweis: "Ist es erreicht, geht kein Auftrag mehr hinaus; Unklares wird zur Rückfrage.",
        standard: "500",
        geheim: false,
        art: Art::Betrag,
    },
    Definition {
        schluessel: "ki.preis_eingabe_cent_je_million",
        titel: "KI-Preis Eingabe",
        hinweis: "Preis je 1 Million Token Eingabe (Preisliste des Anbieters). Daraus werden die Kosten je Auftrag geschätzt.",
        standard: "50",
        geheim: false,
        art: Art::Betrag,
    },
    Definition {
        schluessel: "ki.preis_ausgabe_cent_je_million",
        titel: "KI-Preis Ausgabe",
        hinweis: "Preis je 1 Million Token Ausgabe (Preisliste des Anbieters).",
        standard: "200",
        geheim: false,
        art: Art::Betrag,
    },
    Definition {
        schluessel: "ki.voreinstellung",
        titel: "KI: Voreinstellung der Automatik",
        hinweis: "Wie viel die Automatik selbst entscheidet. Einzelne Aktionen lassen sich abweichend einstellen.",
        standard: "ausgewogen",
        geheim: false,
        art: Art::Wahl(&[
            ("vorsichtig", "vorsichtig"),
            ("ausgewogen", "ausgewogen"),
            ("mutig", "mutig"),
        ]),
    },
    Definition {
        schluessel: "ki.schwaerzen_fallback",
        titel: "Wenn das Schwärzen nicht sicher gelingt",
        hinweis: "Was geschieht, wenn nach dem Schwärzen noch Persönliches gefunden wird: abbrechen und nachfragen (von Hand bearbeiten), trotzdem senden (im Protokoll vermerkt) oder nur ablegen.",
        standard: "abbrechen",
        geheim: false,
        art: Art::Wahl(&[
            ("abbrechen", "abbrechen und nachfragen"),
            ("ungeschwaerzt", "trotzdem senden (im Protokoll vermerkt)"),
            ("nicht_verarbeiten", "nicht verarbeiten, nur ablegen"),
        ]),
    },
    Definition {
        schluessel: "ki.anschrift",
        titel: "Eigene Anschrift (wird geschwärzt)",
        hinweis: "Straße mit Hausnummer, Postleitzahl und Ort – je Zeile ein Teil. Wird vor dem Senden durch einen Platzhalter ersetzt.",
        standard: "",
        geheim: false,
        art: Art::Mehrzeilig,
    },
    Definition {
        schluessel: "ki.schwaerzen_begriffe",
        titel: "Weitere Begriffe schwärzen",
        hinweis: "Je Zeile ein Begriff, z. B. Steuer-ID, Kundennummer, Geburtsdatum, Name eines Kindes.",
        standard: "",
        geheim: false,
        art: Art::Mehrzeilig,
    },
    // ── S1 Steuermappe ──
    Definition {
        schluessel: "steuermappe.spende_kontoauszug_bis_cent",
        titel: "Steuermappe: Spende ohne Bescheinigung bis",
        hinweis: "In Cent. Bis zu diesem Betrag gilt eine überwiesene Spende mit dem Kontoauszug als belegt (vereinfachter Nachweis, Stand 2026: 300 €). Darüber fehlt die Zuwendungsbestätigung.",
        standard: "30000",
        geheim: false,
        art: Art::Betrag,
    },
    Definition {
        schluessel: "steuermappe.zahlung_tage",
        titel: "Steuermappe: Zahlung passt bis",
        hinweis: "Tage vor und nach dem Datum eines Falls, in denen eine Buchung als seine Zahlung gilt.",
        standard: "60",
        geheim: false,
        art: Art::Zahl("Tage"),
    },
    Definition {
        schluessel: "steuermappe.erinnern_ab_monat",
        titel: "Steuermappe: an das Vorjahr erinnern ab",
        hinweis: "Ab diesem Monat steht in „Zu erledigen“, wie viele Angaben in der Mappe des Vorjahres fehlen.",
        standard: "1",
        geheim: false,
        art: Art::Wahl(&MONATE),
    },
    // ── S2 Betriebe, EÜR, WISO ──
    Definition {
        schluessel: "betrieb.gwg_grenze_cent",
        titel: "Geringwertige Wirtschaftsgüter bis",
        hinweis: "Anschaffungen eines Betriebs bis zu diesem Betrag (ohne Umsatzsteuer) werden im Jahr des Kaufs ganz abgezogen statt über Jahre abgeschrieben.",
        standard: "80000",
        geheim: false,
        art: Art::Betrag,
    },
    Definition {
        schluessel: "betrieb.reserve_cent",
        titel: "Reserve auf dem Betriebskonto",
        hinweis: "So viel bleibt auf dem Betriebskonto stehen. Nur was darüber liegt (und nicht für Steuern reserviert ist), schlägt das Programm als Entnahme vor.",
        standard: "50000",
        geheim: false,
        art: Art::Betrag,
    },
    Definition {
        schluessel: "betrieb.zahlung_tage",
        titel: "Kundenzahlung erkennen bis",
        hinweis: "So viele Tage nach der Fälligkeit wird ein passender Geldeingang noch von selbst der Rechnung zugeordnet.",
        standard: "30",
        geheim: false,
        art: Art::Zahl("Tage"),
    },
    Definition {
        schluessel: "betrieb.jahreswechsel_tage",
        titel: "Prüffall am Jahreswechsel",
        hinweis: "Regelmäßige Zahlungen eines Betriebs, die so viele Tage vor oder nach dem Jahreswechsel fließen, zeigt das Programm zum Prüfen: Sie können zum anderen Jahr gehören.",
        standard: "10",
        geheim: false,
        art: Art::Zahl("Tage"),
    },
    Definition {
        schluessel: "betrieb.ruecklage_prozent",
        titel: "Vorschlag für die Steuerrücklage",
        hinweis: "Prozent des Gewinns, die das Programm als Rücklage vorschlägt. 0 = kein Vorschlag. Das ist keine Steuerberechnung.",
        standard: "0",
        geheim: false,
        art: Art::Prozent,
    },
    Definition {
        schluessel: "betrieb.forderung_erinnern_tage",
        titel: "Überfällige Kundenrechnung melden nach",
        hinweis: "So viele Tage nach der Fälligkeit erscheint eine unbezahlte Rechnung in „Zu erledigen“.",
        standard: "7",
        geheim: false,
        art: Art::Zahl("Tage"),
    },
    Definition {
        schluessel: "betrieb.steuer_vorlauf_tage",
        titel: "Steuerzahlung ankündigen",
        hinweis: "So viele Tage vor der Fälligkeit erscheint eine eingetragene Steuerzahlung in „Zu erledigen“.",
        standard: "14",
        geheim: false,
        art: Art::Zahl("Tage"),
    },
    // ── S4 Paperless ──
    Definition {
        schluessel: "paperless.aktiv",
        titel: "Dokumente aus Paperless abholen",
        hinweis: "„ja“ oder „nein“. Abgeholt wird nur, was nach dem Einschalten in Paperless dazukommt. Das Programm liest dort nur.",
        standard: "nein",
        geheim: false,
        art: Art::JaNein,
    },
    Definition {
        schluessel: "paperless.adresse",
        titel: "Adresse von Paperless",
        hinweis: "So, wie sie im Browser steht, z. B. https://paperless.beispiel.example oder http://192.168.1.50:8000 im Heimnetz.",
        standard: "",
        geheim: false,
        art: Art::Text,
    },
    Definition {
        schluessel: "paperless.token",
        titel: "Paperless-Zugang (Token)",
        hinweis: "Token eines Paperless-Benutzers (dort unter „Mein Profil“). Empfohlen: ein eigener Benutzer, der nur ansehen darf.",
        standard: "",
        geheim: true,
        art: Art::Text,
    },
    Definition {
        schluessel: "paperless.abstand_minuten",
        titel: "Paperless: nachsehen alle",
        hinweis: "Minuten zwischen zwei Abfragen, solange der Haushalt geöffnet ist.",
        standard: "15",
        geheim: false,
        art: Art::Zahl("Minuten"),
    },
    Definition {
        schluessel: "paperless.melden_nach_tagen",
        titel: "Paperless nicht erreichbar: melden nach",
        hinweis: "Tage ohne Verbindung, bis „Zu erledigen“ darauf hinweist. Vorher wird still später nachgeholt.",
        standard: "3",
        geheim: false,
        art: Art::Zahl("Tage"),
    },
    // ── S5 Nebenkosten und KI-Aktionen ──
    Definition {
        schluessel: "nebenkosten.vergleichswerte",
        titel: "Nebenkosten: Vergleichswerte je m² und Monat",
        hinweis: "Grobe Orientierung in Cent je Quadratmeter und Monat, je Kostenart „kennung=Cent“, getrennt mit Semikolon. Standard: Betriebskostenspiegel des Deutschen Mieterbunds (Durchschnitt Deutschland). Eigene Werte (z. B. örtlicher Mietspiegel) dürfen sie ersetzen; dann Quelle und Stand mit ändern.",
        standard: "grundsteuer=18; wasser=29; heizung=132; aufzug=20; strassenreinigung=4; muell=16; gebaeudereinigung=21; gartenpflege=15; beleuchtung=6; schornstein=4; versicherung=31; hauswart=37; antenne=7; sonstige=7",
        geheim: false,
        art: Art::Mehrzeilig,
    },
    Definition {
        schluessel: "nebenkosten.vergleich_quelle",
        titel: "Nebenkosten: Quelle der Vergleichswerte",
        hinweis: "Wird bei jedem Vergleich genannt.",
        standard: "Betriebskostenspiegel des Deutschen Mieterbunds, Abrechnungsjahr 2024 (Durchschnitt Deutschland)",
        geheim: false,
        art: Art::Text,
    },
    Definition {
        schluessel: "nebenkosten.vergleich_stand",
        titel: "Nebenkosten: Stand der Vergleichswerte",
        hinweis: "Datum der Veröffentlichung der Vergleichswerte.",
        standard: "18.12.2025",
        geheim: false,
        art: Art::Text,
    },
    Definition {
        schluessel: "nebenkosten.abweichung_prozent",
        titel: "Nebenkosten: auffällig ab",
        hinweis: "Prozent über dem Vergleichswert, ab denen ein Posten als auffällig hoch gezeigt wird. Der Vergleich ist nur eine Orientierung, kein Einwand.",
        standard: "50",
        geheim: false,
        art: Art::Zahl("%"),
    },
    Definition {
        schluessel: "nebenkosten.vorlauf_tage",
        titel: "Nebenkosten: Erinnerung vor Ende der Einwandfrist",
        hinweis: "So viele Tage vor Ablauf der Einwandfrist wird die Aufgabe als wichtig markiert.",
        standard: "30",
        geheim: false,
        art: Art::Zahl("Tage"),
    },
    // ── Schritt 4: T2 Verträge, Versicherungen, Markt ──
    Definition {
        schluessel: "markt.bald_tage",
        titel: "Markt: Hinweis vor Ablauf",
        hinweis: "So viele Tage vor „gültig bis“ wird ein Angebot oder eine Marktkondition als bald ablaufend markiert. Nach Ablauf gilt der Eintrag als veraltet und wird nicht mehr verglichen.",
        standard: "14",
        geheim: false,
        art: Art::Zahl("Tage"),
    },
    Definition {
        schluessel: "massnahmen.wirkung_ab_zahlungen",
        titel: "Wirkung messen: ab so vielen Abbuchungen",
        hinweis: "Erst ab so vielen gebuchten Abbuchungen seit der Umsetzung nennt das Programm eine realisierte Ersparnis. Davor heißt es „noch zu früh“.",
        standard: "2",
        geheim: false,
        art: Art::Zahl("Abbuchungen"),
    },
    // ── T3 KI erklärt, Rückgängig ──
    Definition {
        schluessel: "ki.schritte_tage",
        titel: "Protokoll automatischer Schritte",
        hinweis: "So viele Tage zurück zeigt System › KI und Automatik › Automatische Schritte, was KI, Regeln und Automatik von selbst getan haben – mit „Zurücknehmen“, wo es fachlich geht.",
        standard: "90",
        geheim: false,
        art: Art::Zahl("Tage"),
    },
    // ── T4 Fremdwährung, Bank, Suche ──
    Definition {
        schluessel: "kurse.vorlaeufig_ab_tagen",
        titel: "Fremdwährung: Kurs gilt als alt nach",
        hinweis: "Ist der jüngste Kurs einer Fremdwährung älter als so viele Tage, gilt der Euro-Gegenwert des Kontos und die Summe „Auf allen Konten“ als vorläufig, bis ein neuerer Kurs eingetragen ist.",
        standard: "7",
        geheim: false,
        art: Art::Zahl("Tage"),
    },
    // ── T5 Notfallfassung ──
    Definition {
        schluessel: "notfall.mit_sicherung",
        titel: "Ansichtsfassung mit jeder Sicherung",
        hinweis: "Legt bei jeder Sicherung zusätzlich eine Ansichtsfassung (eine HTML-Datei, mit der Passphrase verschlüsselt) neben die Sicherung. Sie lässt sich ohne Programm in jedem Browser lesen und wird jedes Mal durch die neueste ersetzt.",
        standard: "nein",
        geheim: false,
        art: Art::JaNein,
    },
    // ── Schritt 5: U1 Excel-Exporte ──

    // ── U2 Zählerstand per Foto ──
    Definition {
        schluessel: "energie.foto_hoechstens_fach",
        titel: "Zählerfoto: Verbrauch je Tag höchstens",
        hinweis: "Ein aus einem Foto gelesener Zählerstand wird nur von selbst eingetragen, wenn der Verbrauch je Tag seit der letzten Ablesung höchstens so viel mal so hoch ist wie bisher. Sonst kommt eine Rückfrage mit dem gelesenen Stand als Vorschlag. Mit weniger als zwei früheren Ablesungen gibt es diesen Rahmen nicht.",
        standard: "5",
        geheim: false,
        art: Art::Zahl("mal so hoch wie bisher"),
    },
    // ── U3 Beobachteter Ordner ──
    Definition {
        schluessel: "ordner.aktiv",
        titel: "Ordner beobachten",
        hinweis: "Übernimmt neue Dateien aus einem Ordner (z. B. Fotos vom Handy über OneDrive oder Dropbox, Scans auf einem Netzlaufwerk) von selbst in den Eingang. Im Ordner wird nur gelesen: nichts wird dort geändert, verschoben oder gelöscht. Standard: aus.",
        standard: "nein",
        geheim: false,
        art: Art::JaNein,
    },
    Definition {
        schluessel: "ordner.pfad",
        titel: "Beobachteter Ordner",
        hinweis: "Der Ordner, in dem neue Dateien gesucht werden – mit vollem Pfad, z. B. der Kamera-Upload von OneDrive oder ein Ordner auf dem Netzlaufwerk.",
        standard: "",
        geheim: false,
        art: Art::Text,
    },
    Definition {
        schluessel: "ordner.abstand_minuten",
        titel: "Ordner: nachsehen alle",
        hinweis: "So oft wird bei geöffnetem Haushalt im Ordner nach neuen Dateien gesehen.",
        standard: "5",
        geheim: false,
        art: Art::Zahl("Minuten"),
    },
    Definition {
        schluessel: "ordner.unterordner",
        titel: "Ordner: Unterordner mitnehmen",
        hinweis: "Sieht auch in den Unterordnern nach (z. B. wenn die Kamera je Monat einen Ordner anlegt). Standard: nur der Ordner selbst.",
        standard: "nein",
        geheim: false,
        art: Art::JaNein,
    },
    Definition {
        schluessel: "ordner.art",
        titel: "Ordner: Art für alle Dateien",
        hinweis: "Kennung einer Dokumentart (z. B. kassenbon), wenn in diesem Ordner immer dasselbe landet. Leer: Der Eingang erkennt die Art selbst oder fragt nach.",
        standard: "",
        geheim: false,
        art: Art::Text,
    },
    Definition {
        schluessel: "ordner.melden_nach_tagen",
        titel: "Ordner: melden nach",
        hinweis: "Ist der Ordner so viele Tage nicht erreichbar (z. B. Netzlaufwerk aus), erscheint ein Hinweis in „Zu erledigen“. Vorher gilt das nicht als Fehler – es wird später nachgeholt.",
        standard: "3",
        geheim: false,
        art: Art::Zahl("Tage"),
    },
    // ── U4 Kleinigkeiten ──
    // ── Schritt 7 · U Umbuchungen ──
    Definition {
        schluessel: "plan.umbuchung_weitere_ibans",
        titel: "Weitere eigene Konten (IBAN)",
        hinweis: "IBANs eigener Konten, die nicht im Programm geführt sind (z. B. Depot, Bausparvertrag, Konto eines Kindes), eine je Zeile. Überweisungen dorthin gelten als Umbuchung nach draußen und zählen nicht als Ausgabe.",
        standard: "",
        geheim: false,
        art: Art::Mehrzeilig,
    },
    Definition {
        schluessel: "plan.umbuchung_eigene_namen",
        titel: "Eigene Namen auf Kontoauszügen",
        hinweis: "Namen, unter denen Sie selbst als Empfänger oder Absender auf Kontoauszügen steht (z. B. „Tom Beispiel, Lena Beispiel“). Eine Überweisung an diese Namen gilt als Umbuchung, auch wenn das Konto nicht im Programm geführt ist. Die Personen des Haushalts und Namen aus erkannten Umbuchungen kennt das Programm schon.",
        standard: "",
        geheim: false,
        art: Art::Text,
    },
    Definition {
        schluessel: "plan.umbuchung_vorschlagen",
        titel: "Regelmäßige Umbuchungen vorschlagen",
        hinweis: "Wiederkehrende Umbuchungen zwischen eigenen Konten (z. B. Haushaltsgeld, Sparrate, Kreditkartenausgleich), die noch nicht im Plan stehen, als regelmäßige Umbuchung vorschlagen – damit die Vorschau beider Konten sie kennt.",
        standard: "ja",
        geheim: false,
        art: Art::JaNein,
    },
    // ── Schritt 7 · K KI-Kategorisierung ──
    Definition {
        schluessel: "kategorien.haendlerwissen",
        titel: "Eingebautes Händlerwissen verwenden",
        hinweis: "Ordnet bekannte Händler und Marken ohne KI zu (Tankstellen, Supermärkte, Drogerien, Apotheken, Streaming, Mobilfunk, Bahn, Versicherungen …). Eigene Regeln gehen vor; eine Änderung von Hand bleibt.",
        standard: "ja",
        geheim: false,
        art: Art::JaNein,
    },
    Definition {
        schluessel: "ki.stapel_gruppen",
        titel: "KI: Gegenparteien je Auftrag",
        hinweis: "So viele Gegenparteien gehen beim Kategorisieren höchstens in einen Auftrag. Kleinere Aufträge passen auch in den kurzen Kontext lokaler Modelle; dann gibt es mehr Aufträge.",
        standard: "25",
        geheim: false,
        art: Art::Zahl("Gegenparteien"),
    },
    Definition {
        schluessel: "ki.neue_kategorien",
        titel: "KI darf Kategorien anlegen",
        hinweis: "Passt keine Kategorie, legt die KI eine Unterkategorie an (höchstens 10 je Lauf, gekennzeichnet „von der KI angelegt“, zurücknehmbar).",
        standard: "ja",
        geheim: false,
        art: Art::JaNein,
    }, // ── Schritt 8 · R: Updates ──
    Definition {
        schluessel: "update.beim_start",
        titel: "Beim Start nach Updates suchen",
        hinweis: "Fragt nach dem Öffnen des Haushalts einmal bei GitHub, ob es eine neuere Version gibt. Dabei wird nichts aus dem Haushalt gesendet. Installiert wird nur auf Klick, vorher wird die Haushaltsdatei gesichert.",
        standard: "ja",
        geheim: false,
        art: Art::JaNein,
    },
    // ── Schritt 8 · E: KI nach dem Einlesen ──
    Definition {
        schluessel: "ki.nach_einlesen",
        titel: "KI nach dem Einlesen",
        hinweis: "Was nach jedem Einlesen (Kontoauszug, Export, Ordner) mit den neuen Buchungen geschieht: automatisch einordnen, erst fragen oder nichts (dann ordnen nur Regeln und Händlerwissen zu). „Passend zum Anbieter“: automatisch bei einem kostenlosen Modell, sonst erst fragen.",
        standard: "standard",
        geheim: false,
        art: Art::Wahl(&[
            ("standard", "passend zum Anbieter"),
            ("automatisch", "automatisch"),
            ("fragen", "nur fragen"),
            ("aus", "aus"),
        ]),
    },
    // ── Schritt 8 · P Prognose und Planung ──
    Definition {
        schluessel: "plan.band_prozent",
        titel: "Prognose: Spanne der Schätzungen",
        hinweis: "Budgets und aus den bisherigen Ausgaben geschätzte Beträge sind Schätzungen. Die Prognose „in 3, 6, 12 Monaten“ zeigt als Band, wie es aussieht, wenn sie um so viel Prozent höher oder niedriger ausfallen. 0 heißt: ohne Band.",
        standard: "10",
        geheim: false,
        art: Art::Prozent,
    },
    // ── Schritt 8 · J: Steuer-Jahresabschluss ──
    Definition {
        schluessel: "steuermappe.abgabe_monate",
        titel: "Abgabefrist der Steuererklärung",
        hinweis: "Bis zum Ende des wievielten Monats nach Jahresende die Steuererklärung abgegeben sein soll. 7 = Ende Juli des Folgejahres (allgemeine Frist, wenn Sie die Erklärung selbst machen). Mit Steuerberatung gilt meist eine längere Frist, z. B. 14 = Ende Februar des übernächsten Jahres. Fällt das Ende auf ein Wochenende oder einen Feiertag, zeigt das Programm den nächsten Werktag. Bitte die für Sie gültige Frist selbst prüfen; das Programm gibt keine Steuerberatung.",
        standard: "7",
        geheim: false,
        art: Art::Zahl("Monate nach Jahresende"),
    },
    // ── Schritt 9 · K: Zinsvergleich mit der Bundesbank ──
    Definition {
        schluessel: "markt.bundesbank_automatisch",
        titel: "Marktzinsen der Bundesbank automatisch abrufen",
        hinweis: "Höchstens einmal im Monat holt das Programm beim Start die Durchschnittszinsen für Konsumenten- und Wohnungsbaukredite aus der öffentlichen Zinsstatistik der Deutschen Bundesbank. Das geschieht nur, wenn es einen laufenden Kredit oder Ratenkauf mit Zins gibt – sonst bleibt das Programm still. Gesendet werden nur die Reihenschlüssel – keine Daten des Haushalts; die Bundesbank sieht wie bei jedem Abruf die Internet-Adresse des Anschlusses. „nein“ = nur von Hand mit „Marktzinsen abrufen“ unter Verträge › Vergleichen.",
        standard: "ja",
        geheim: false,
        art: Art::JaNein,
    },
    Definition {
        schluessel: "markt.bundesbank_reihen",
        titel: "Marktzinsen: Reihen der Bundesbank",
        hinweis: "Eine Reihe je Zeile: Name | Art (konsum oder wohnbau) | anfängliche Zinsbindung (insgesamt, bis1, 1bis5, ueber5, 5bis10, ueber10) | Reihenschlüssel der MFI-Zinsstatistik (BBIM1.…). Eine Reihe, die die Bundesbank nicht kennt, wird beim Abruf mit „Reihe nicht gefunden – Schlüssel prüfen“ übersprungen.",
        standard: crate::vertraege::zinsstatistik::STANDARD_REIHEN,
        geheim: false,
        art: Art::Mehrzeilig,
    },
    // ── Schritt 9 · G: Erstattungen dem Kauf zuordnen ──
    Definition {
        schluessel: "erstattungen.automatisch",
        titel: "Erstattungen automatisch verbinden",
        hinweis: "Kommt eine Gutschrift über denselben Betrag von derselben Gegenpartei und passt genau ein Kauf, verbindet das Programm beide beim Einlesen. Die Gutschrift zählt dann in der Kategorie des Kaufs und nicht als Einnahme. Unter der Buchung steht „automatisch verbunden“; „Lösen“ nimmt es zurück. Andere Fälle erscheinen als Vorschlag in „Zu erledigen“. Über Zahlungsdienste (PayPal, Klarna …) wird nie automatisch verbunden.",
        standard: "ja",
        geheim: false,
        art: Art::JaNein,
    },
    Definition {
        schluessel: "erstattungen.frist_tage",
        titel: "Erstattung: Kauf gesucht bis",
        hinweis: "So viele Tage vor einer Gutschrift sucht das Programm den passenden Kauf. Rücksendungen dauern oft einige Wochen.",
        standard: "90",
        geheim: false,
        art: Art::Zahl("Tage"),
    },
    // ── Schritt 10 · V: Vergleich mit Durchschnittshaushalten ──
    Definition {
        schluessel: "vergleich.haushaltsgroesse",
        titel: "Personen im Haushalt (für den Vergleich)",
        hinweis: "Mit Haushalten dieser Größe vergleicht Überblick › Auswertungen › „Vergleich mit Durchschnitt“ die eigenen Ausgaben. Bitte alle mitzählen, die im Haushalt leben – auch Kinder. Ohne Angabe fragt die Ansicht nach und vergleicht nichts.",
        standard: "0",
        geheim: false,
        art: Art::Wahl(crate::vergleich::GROESSEN),
    },
    // ── Schritt 10 · C: Stand mit der Banking-App abgleichen, lokale KI ──
    Definition {
        schluessel: "konten.abgleich_erinnerung",
        titel: "An den Abgleich mit der Banking-App erinnern",
        hinweis: "Für Konten, deren Stand zuletzt mit der Banking-App abgeglichen wurde (statt durch einen Kontoauszug belegt): Sobald der Stand als vorläufig gilt (Frist „Kontostand gilt als vorläufig nach“), erinnert „Zu erledigen“ an den nächsten Abgleich.",
        standard: "vorlaeufig",
        geheim: false,
        art: Art::Wahl(&[
            ("vorlaeufig", "sobald der Stand vorläufig wird"),
            ("aus", "nicht erinnern"),
        ]),
    },
    Definition {
        schluessel: "ki.stapel_gruppen_lokal",
        titel: "KI: Gegenparteien je Auftrag (lokales Modell)",
        hinweis: "Gilt, wenn die KI ein lokales Modell ist (auf diesem PC oder im eigenen Netz): So viele Gegenparteien gehen beim Kategorisieren höchstens in einen Auftrag. Größere Aufträge sind schneller fertig und kosten bei einem lokalen Modell nichts; antwortet das Modell unvollständig, hilft eine kleinere Zahl.",
        standard: "40",
        geheim: false,
        art: Art::Zahl("Gegenparteien"),
    },
    // ── Schritt 10 · R: Budget-Hochrechnung und Berichte ──
    Definition {
        schluessel: "budgets.hochrechnung_schwelle_prozent",
        titel: "Budget-Hochrechnung: Hinweis ab",
        hinweis: "Im laufenden Monat rechnet das Programm je Budget hoch, wo die Ausgaben am Monatsende stehen („Bei diesem Tempo …“). Ein Hinweis erscheint erst, wenn die Hochrechnung das Budget um mehr als so viel Prozent überschreitet. 0 heißt: bei jeder Überschreitung.",
        standard: "10",
        geheim: false,
        art: Art::Prozent,
    },
    Definition {
        schluessel: "budgets.hochrechnung_ab_tag",
        titel: "Budget-Hochrechnung: frühestens ab dem",
        hinweis: "Tag des Monats, ab dem hochgerechnet wird (1 bis 28). In den ersten Tagen sagt ein einzelner Einkauf noch nichts über den ganzen Monat.",
        standard: "5",
        geheim: false,
        art: Art::Zahl("Tag des Monats"),
    },
    // ── Schritt 10 · A: Aufräumen ──
    Definition {
        schluessel: "konten.vorlaeufig_nach_tagen",
        titel: "Kontostand gilt als vorläufig nach",
        hinweis: "So viele Tage darf der letzte Nachweis eines Kontos (Kontoauszug oder Abgleich mit der Banking-App) zurückliegen. Danach steht „vorläufig“ am Stand, in der Kopfleiste und an den Zahlen der Auswertungen.",
        standard: "20",
        geheim: false,
        art: Art::Zahl("Tage"),
    },
    Definition {
        schluessel: "hinweise.erklaerungen",
        titel: "Erklärungen und Hinweise zeigen",
        hinweis: "Hinweise sind die einzeiligen Erläuterungen auf den Seiten. „Nur neue“ zeigt sie, bis „Verstanden“ gewählt wurde. Warnungen („Achtung“, „vorläufig“) bleiben immer sichtbar; Erklärungen hinter „?“ auch.",
        standard: "neue",
        geheim: false,
        art: Art::Wahl(&[
            ("immer", "immer"),
            ("neue", "nur neue (bis „Verstanden“)"),
            ("nie", "nie"),
        ]),
    },
    // ── Schritt 10 · I: Analyse im Hintergrund („Aufgefallen“ auf dem Start) ──
    Definition {
        schluessel: "ki.analyse",
        titel: "Analyse im Hintergrund",
        hinweis: "Das Programm sieht die Zahlen einmal am Tag und nach jedem Einlesen selbst durch und zeigt Auffälliges auf dem Start („Aufgefallen“): Ausreißer, Trends, Preiserhöhungen, nahende Fristen, Prognosen. Gerechnet wird immer vom Programm, auch ohne KI.",
        standard: "an",
        geheim: false,
        art: Art::Wahl(&[("an", "an"), ("aus", "aus")]),
    },
    Definition {
        schluessel: "ki.analyse_bei_kosten",
        titel: "Aufgefallenes von einem Anbieter mit Kosten formulieren lassen",
        hinweis: "Ein lokales Modell ordnet und formuliert die Funde von selbst. Mit einem Anbieter, der Geld kostet, geschieht das nur, wenn es hier eingeschaltet ist; die Kosten stehen im Protokoll. Sonst stehen feste Texte da.",
        standard: "nein",
        geheim: false,
        art: Art::JaNein,
    },
    Definition {
        schluessel: "ki.analyse_mindestens_cent",
        titel: "Aufgefallen: Unterschiede erst ab",
        hinweis: "Kleinere Unterschiede (Ausreißer, Trends, Nachzahlungen) meldet die Analyse nicht.",
        standard: "5000",
        geheim: false,
        art: Art::Betrag,
    },
    Definition {
        schluessel: "ki.analyse_ausreisser_prozent",
        titel: "Aufgefallen: Ausreißer im Monat ab",
        hinweis: "Ein Bereich fällt auf, wenn der letzte Monat mindestens so viel Prozent des Üblichen erreicht (mittlerer Wert der bis zu sechs Monate davor). 150 heißt: die Hälfte mehr als üblich.",
        standard: "150",
        geheim: false,
        art: Art::Zahl("% des Üblichen"),
    },
    Definition {
        schluessel: "ki.analyse_trend_monate",
        titel: "Aufgefallen: Trend ab",
        hinweis: "So viele Monate in Folge müssen die Ausgaben eines Bereichs steigen oder sinken, damit es als Trend gilt.",
        standard: "3",
        geheim: false,
        art: Art::Zahl("Monaten in Folge"),
    },
    Definition {
        schluessel: "ki.analyse_fristen_tage",
        titel: "Aufgefallen: Fristen im Voraus",
        hinweis: "So viele Tage vorher weist die Analyse auf Kündigungsfristen, Vertragsenden, Steuertermine und Fristen bei Gegenständen hin.",
        standard: "30",
        geheim: false,
        art: Art::Zahl("Tage"),
    },
    Definition {
        schluessel: "ki.analyse_puffer_cent",
        titel: "Aufgefallen: Puffer auf dem Girokonto",
        hinweis: "Fällt ein Girokonto laut Vorschau bis zum Monatsende unter diesen Betrag, weist die Analyse darauf hin.",
        standard: "50000",
        geheim: false,
        art: Art::Betrag,
    },
];

pub fn definition(schluessel: &str) -> Ergebnis<&'static Definition> {
    DEFINITIONEN
        .iter()
        .find(|d| d.schluessel == schluessel)
        .ok_or_else(|| Fehler::Ungueltig(format!("Unbekannte Einstellung: {schluessel}")))
}

/// Wert lesen; ist nichts gesetzt, gilt der Standard.
pub fn lesen(h: &Haushalt, schluessel: &str) -> Ergebnis<String> {
    let d = definition(schluessel)?;
    let mut stmt = h
        .conn
        .prepare_cached("SELECT wert FROM einstellung WHERE schluessel = ?1")?;
    let mut rows = stmt.query(params![schluessel])?;
    Ok(match rows.next()? {
        Some(r) => r.get(0)?,
        None => d.standard.to_string(),
    })
}

/// Hat der Haushalt diese Einstellung selbst gesetzt (auch auf den Wert des Standards)? `false`:
/// Es gilt der Standard. Damit lässt sich ein Standard später ändern oder vom Umfeld abhängig
/// machen (z. B. lokales KI-Modell), ohne eine bewusste Wahl zu überschreiben.
pub fn gesetzt(h: &Haushalt, schluessel: &str) -> Ergebnis<bool> {
    definition(schluessel)?;
    let mut stmt = h
        .conn
        .prepare_cached("SELECT 1 FROM einstellung WHERE schluessel = ?1")?;
    Ok(stmt.exists(params![schluessel])?)
}

/// Wert in gespeicherter Form setzen (Beträge in ganzen Cent, Zahlen als Ziffern, Wahl als Kennung).
/// Geprüft wird nach der Art der Einstellung (siehe [`wert::gespeichert_pruefen`]); Texte bleiben,
/// wie sie sind. Für Eingaben in deutscher Schreibweise (z. B. „1.000,00 €“) gibt es [`seite::eingeben`].
pub fn setzen(h: &Haushalt, schluessel: &str, wert: &str) -> Ergebnis<()> {
    h.schreibbar()?;
    let d = definition(schluessel)?;
    let wert = wert::gespeichert_pruefen(d, wert)?;
    let wert = wert.as_str();
    h.conn.execute(
        "INSERT INTO einstellung(schluessel, wert, geheim) VALUES (?1, ?2, ?3)
         ON CONFLICT(schluessel) DO UPDATE SET wert = excluded.wert, geheim = excluded.geheim",
        params![schluessel, wert, d.geheim],
    )?;
    let angezeigt = if d.geheim {
        "••••".to_string()
    } else {
        format!("„{wert}“")
    };
    h.protokollieren(
        Quelle::Hand,
        "einstellung",
        &format!("{} auf {angezeigt} gesetzt", d.titel),
    )
}

pub fn zuruecksetzen(h: &Haushalt, schluessel: &str) -> Ergebnis<()> {
    h.schreibbar()?;
    let d = definition(schluessel)?;
    h.conn.execute(
        "DELETE FROM einstellung WHERE schluessel = ?1",
        params![schluessel],
    )?;
    h.protokollieren(
        Quelle::Hand,
        "einstellung",
        &format!("{} auf Standard zurückgesetzt", d.titel),
    )
}

#[derive(Clone, Debug, Serialize)]
pub struct EinstellungAnzeige {
    pub schluessel: String,
    pub titel: String,
    pub hinweis: String,
    /// Bei Geheimnissen nur „eingetragen“ oder leer, nie der Wert.
    pub wert: String,
    pub standard: String,
    pub geaendert: bool,
    pub geheim: bool,
}

pub fn uebersicht(h: &Haushalt) -> Ergebnis<Vec<EinstellungAnzeige>> {
    let mut liste = Vec::new();
    for d in DEFINITIONEN {
        let gesetzt: Option<String> = h
            .conn
            .query_row(
                "SELECT wert FROM einstellung WHERE schluessel = ?1",
                params![d.schluessel],
                |r| r.get(0),
            )
            .ok();
        let wert = gesetzt.clone().unwrap_or_else(|| d.standard.to_string());
        liste.push(EinstellungAnzeige {
            schluessel: d.schluessel.into(),
            titel: d.titel.into(),
            hinweis: d.hinweis.into(),
            wert: if d.geheim {
                if wert.is_empty() {
                    String::new()
                } else {
                    "eingetragen".into()
                }
            } else {
                wert
            },
            standard: d.standard.into(),
            geaendert: gesetzt.is_some(),
            geheim: d.geheim,
        });
    }
    Ok(liste)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn standard_setzen_zuruecksetzen_und_geheimnisse() {
        let dir = tempfile::tempdir().unwrap();
        let h = Haushalt::anlegen(&dir.path().join("h.hhb"), "geheim-1234", "T").unwrap();
        assert_eq!(lesen(&h, "rechnen.gehaelter_prozent").unwrap(), "90");
        setzen(&h, "rechnen.gehaelter_prozent", "85").unwrap();
        assert_eq!(lesen(&h, "rechnen.gehaelter_prozent").unwrap(), "85");
        zuruecksetzen(&h, "rechnen.gehaelter_prozent").unwrap();
        assert_eq!(lesen(&h, "rechnen.gehaelter_prozent").unwrap(), "90");

        setzen(&h, "paperless.token", "ERFUNDEN-1234").unwrap();
        assert_eq!(lesen(&h, "paperless.token").unwrap(), "ERFUNDEN-1234");
        let liste = uebersicht(&h).unwrap();
        let token = liste
            .iter()
            .find(|e| e.schluessel == "paperless.token")
            .unwrap();
        assert_eq!(token.wert, "eingetragen");
        let protokoll: String = h
            .conn
            .query_row("SELECT group_concat(inhalt, '|') FROM protokoll", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert!(!protokoll.contains("ERFUNDEN-1234"));
        assert!(lesen(&h, "gibt.es.nicht").is_err());
    }
}
