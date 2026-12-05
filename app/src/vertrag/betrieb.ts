// Vertrag von S2 · Betriebe, EÜR und Übergabe an WISO (docs/PLAN-SCHRITT-3.md). Gegenstück: app/src-tauri/src/befehle/betrieb.rs.
// Muster je Befehl:  befehl_name: { args: { feld: Typ } | undefined; antwort: Typ };
// Beträge immer als BetragAnzeige (aus '../vertrag'), nie als Kommazahl.
// Eingaben (Beträge, Daten) gehen als Text an den Kern; er liest und prüft sie.

import type { BetragAnzeige, Kennzahl, RechenZeile } from '../vertrag';

export interface Pille {
  text: string;
  /** `achtung`, `info`, `gut` oder `neutral` (CSS-Klasse `pille--…`). */
  ton: string;
}

export interface Wahl {
  id: number;
  name: string;
}

export interface Auswahlpunkt {
  wert: string;
  text: string;
}

export interface Fakt {
  name: string;
  wert: string;
}

export interface JahrWahl {
  jahr: number;
  text: string;
}

export interface BetriebEingabe {
  id: number | null;
  name: string;
  person_id: number;
  taetigkeit: string;
  steuernummer: string;
  /** Monat, in dem das Wirtschaftsjahr beginnt (1 = Kalenderjahr). */
  wj_beginn: number;
  konten: number[];
  entnahme_konto_id: number | null;
  entnahme_tag: number | null;
  kredit_vertrag_id: number | null;
}

export interface PostenEingabe {
  id: number | null;
  betrieb_id: number;
  umsatz_id: number | null;
  teil_id: number | null;
  /** einnahme, ausgabe, einlage, entnahme, kreditrate, anschaffung, steuer */
  art: string;
  zeile: string;
  text: string;
  partner: string;
  zahlungsdatum: string;
  rechnungsdatum: string;
  leistungsdatum: string;
  /** „1.234,56“; bei einer Buchung leer = ihr ganzer Betrag. */
  betrag: string;
  ust_satz: number;
  zins: string;
  regelmaessig: boolean;
  dokument_id: number | null;
  notiz: string;
}

export interface RechnungEingabe {
  id: number | null;
  betrieb_id: number;
  /** „forderung“ oder „verbindlichkeit“ */
  richtung: string;
  partner: string;
  nummer: string;
  beschreibung: string;
  rechnungsdatum: string;
  leistungsdatum: string;
  faellig: string;
  betrag: string;
  ust_satz: number;
  zeile: string;
  dokument_id: number | null;
  notiz: string;
}

export interface AnlageEingabe {
  id: number | null;
  betrieb_id: number;
  name: string;
  angeschafft: string;
  kosten: string;
  nutzungsjahre: number;
  /** null = das Programm entscheidet nach der Grenze für geringwertige Wirtschaftsgüter. */
  sofort: boolean | null;
  abgang: string;
  dokument_id: number | null;
  notiz: string;
}

export interface SteuerEingabe {
  id: number | null;
  betrieb_id: number;
  bezeichnung: string;
  betrag: string;
  faellig: string;
  festgesetzt: boolean;
  notiz: string;
}

export interface Auswahl {
  personen: Wahl[];
  konten: Wahl[];
  kredite: Wahl[];
  arten: Auswahlpunkt[];
  zeilen_ausgabe: Auswahlpunkt[];
  zeilen_einnahme: Auswahlpunkt[];
  ust_saetze: Auswahlpunkt[];
  monate: Auswahlpunkt[];
}

export interface BuchungZeile {
  umsatz_id: number;
  teil_id: number | null;
  titel: string;
  unter: string;
  betrag: BetragAnzeige;
  /** Vorbereitete Eingabe für das Formular. */
  eingabe: PostenEingabe;
}

export interface Pruefall {
  text: string;
  jahre: JahrWahl[];
}

export interface JournalZeile {
  id: number;
  datum: string;
  titel: string;
  unter: string;
  art: Pille;
  betrag: BetragAnzeige;
  fakten: Fakt[];
  pruefen: Pruefall | null;
  eingabe: PostenEingabe;
}

export interface EuerZeile {
  kennung: string;
  text: string;
  einnahme: boolean;
  betrag: BetragAnzeige;
  schluessel: string;
  posten: RechenZeile[];
}

export interface ZahlungZeile {
  posten_id: number;
  text: string;
  betrag: BetragAnzeige;
}

export interface RechnungZeile {
  id: number;
  titel: string;
  unter: string;
  betrag: BetragAnzeige;
  status: Pille;
  offen: Kennzahl;
  ist_offen: boolean;
  aufgegeben: boolean;
  fakten: Fakt[];
  zahlungen: ZahlungZeile[];
  kandidaten: BuchungZeile[];
  erwartet: string;
  eingabe: RechnungEingabe;
}

export interface AnlageJahr {
  jahr: string;
  afa: BetragAnzeige;
  buchwert: BetragAnzeige;
}

export interface AnlageZeile {
  id: number;
  name: string;
  unter: string;
  kosten: BetragAnzeige;
  afa: Kennzahl;
  buchwert: Kennzahl;
  verlauf: AnlageJahr[];
  eingabe: AnlageEingabe;
}

export interface SteuerZeile {
  id: number;
  titel: string;
  unter: string;
  betrag: BetragAnzeige;
  status: Pille;
  bezahlt: boolean;
  kandidaten: BuchungZeile[];
  eingabe: SteuerEingabe;
}

export interface RuecklageSicht {
  kennzahlen: Kennzahl[];
  steuern: SteuerZeile[];
  hat_topf: boolean;
  topf_text: string;
  leer: string;
}

export interface UstZeile {
  ab: string;
  text: string;
}

export interface BetriebSicht {
  id: number;
  name: string;
  unter: string;
  jahr: number;
  jahr_text: string;
  jahre: JahrWahl[];
  ust_text: string;
  ust: UstZeile[];
  /** Gründe, warum die Zahlen vorläufig sind. */
  hinweise: string[];
  kennzahlen: Kennzahl[];
  euer: EuerZeile[];
  euer_leer: string;
  journal: JournalZeile[];
  journal_leer: string;
  offene_buchungen: BuchungZeile[];
  forderungen: RechnungZeile[];
  verbindlichkeiten: RechnungZeile[];
  forderungen_offen: Kennzahl;
  forderungen_leer: string;
  anlagen: AnlageZeile[];
  anlagen_leer: string;
  gwg_text: string;
  ruecklage: RuecklageSicht;
  eingabe: BetriebEingabe;
}

export interface BetriebWahl {
  id: number;
  name: string;
  unter: string;
}

export interface BetriebeAnsicht {
  nur_lesen: boolean;
  betriebe: BetriebWahl[];
  leer: string;
  auswahl: Auswahl;
  gewaehlt: BetriebSicht | null;
}

// ── Übergabe an WISO ──

export type UebergabeStatus = 'offen' | 'in_wiso' | 'abgeglichen';

export interface UebergabeEinzel {
  datum: string;
  text: string;
  betrag: BetragAnzeige;
}

export interface UebergabePosten {
  schluessel: string;
  text: string;
  unter: string;
  betrag: BetragAnzeige;
  /** Kennzahl-Name, wenn dieselbe Zahl auch im Reiter Betriebe steht. */
  kennzahl: string | null;
  status: UebergabeStatus;
  status_text: string;
  einzel: UebergabeEinzel[];
  /** Belege für die WISO-Steuer-Box, je Einzelposten. */
  belege: SteuerboxBeleg[];
  /** „1 Beleg · 1 fehlt“ – leer ohne Einzelposten. */
  belege_text: string;
}

/** Ein Beleg zu einem Posten: Datei im ZIP oder ehrliche Lücke. */
export interface SteuerboxBeleg {
  /** „24.11.2026 · Elektro Beispiel GmbH“ */
  wozu: string;
  /** `datei`, `papier` oder `fehlt` */
  art: string;
  /** Dateiname im Ordner für die Steuer-Box; nur bei `datei`. */
  datei: string | null;
  /** „Im ZIP: 01-….pdf“, „Liegt auf Papier vor – …“, „Fehlt – …“ */
  text: string;
}

export interface UebergabeSumme {
  text: string;
  betrag: BetragAnzeige;
  kennzahl: string | null;
}

export interface JournalDruck {
  datum: string;
  text: string;
  art: string;
  zeile: string;
  zahlweg: string;
  beleg: string;
  betrag: BetragAnzeige;
}

export interface AnlageDruck {
  name: string;
  angeschafft: string;
  kosten: BetragAnzeige;
  nutzung: string;
  afa: BetragAnzeige;
  buchwert: BetragAnzeige;
  abgang: string;
}

export interface BelegDruck {
  nr: number;
  dateiname: string;
  wozu: string;
}

export interface UebergabeAbschnitt {
  titel: string;
  unter: string;
  kurz: string;
  betrieb: boolean;
  hinweis: string | null;
  /** Kurzform für die zugeklappte Zeile („2 Punkte offen“, „vorläufig“). */
  hinweis_kurz: string | null;
  posten: UebergabePosten[];
  summen: UebergabeSumme[];
  journal: JournalDruck[];
  anlagen: AnlageDruck[];
  belege: BelegDruck[];
}

export interface Differenz {
  /** `neu`, `geaendert` oder `entfallen` */
  art: string;
  art_text: string;
  text: string;
  vorher: BetragAnzeige | null;
  jetzt: BetragAnzeige | null;
}

export interface UebergabeAnsicht {
  nur_lesen: boolean;
  haushalt: string;
  jahr: number;
  jahre: JahrWahl[];
  stand: string;
  fassung_text: string;
  /** `gut`, `achtung` oder `neutral` */
  fassung_ton: string;
  pruefsumme: string;
  pruefsumme_kurz: string;
  bestaetigen_moeglich: boolean;
  bestaetigen_text: string;
  differenzen: Differenz[];
  fassungen: { nummer: number; text: string }[];
  zusammenfassung: string;
  status_wahl: Auswahlpunkt[];
  abschnitte: UebergabeAbschnitt[];
  leer: string;
  export_hinweis: string;
  /** „2 Belege als Datei · 1 auf Papier · 3 fehlen“ – leer ohne Einzelposten. */
  steuerbox_text: string;
  /** Wie es weitergeht: ZIP speichern, Belege in die Steuer-Box, eintragen und abhaken. */
  schritte: string[];
}

export interface BetriebBefehle {
  /** Reiter Betriebe. Ohne Angaben: der erste Betrieb im laufenden Jahr. */
  betriebe_ansicht: { args: { betriebId: number | null; jahr: number | null }; antwort: BetriebeAnsicht };
  betrieb_speichern: { args: { eingabe: BetriebEingabe }; antwort: number };
  /** `status`: „kleinunternehmer“ oder „regel“. */
  betrieb_ust_setzen: { args: { betriebId: number; ab: string; status: string }; antwort: null };
  betrieb_ust_entfernen: { args: { betriebId: number; ab: string }; antwort: null };
  /** Buchungen, die noch nirgends steuerlich zählen und zum Suchtext passen. */
  betrieb_buchungen_suchen: { args: { betriebId: number; jahr: number; text: string }; antwort: BuchungZeile[] };
  betrieb_posten_speichern: { args: { eingabe: PostenEingabe }; antwort: number };
  betrieb_posten_entfernen: { args: { id: number }; antwort: null };
  betrieb_jahreswechsel: { args: { postenId: number; jahr: number }; antwort: null };
  betrieb_rechnung_speichern: { args: { eingabe: RechnungEingabe }; antwort: number };
  betrieb_rechnung_loeschen: { args: { id: number }; antwort: null };
  betrieb_rechnung_aufgeben: { args: { id: number; aufgegeben: boolean }; antwort: null };
  /** Leerer Text = wieder zur Fälligkeit. */
  betrieb_rechnung_erwartet: { args: { id: number; tagText: string }; antwort: null };
  betrieb_rechnung_zahlung: { args: { rechnungId: number; umsatzId: number }; antwort: number };
  betrieb_rechnung_bar: { args: { rechnungId: number; tagText: string; betragText: string }; antwort: number };
  betrieb_anlage_speichern: { args: { eingabe: AnlageEingabe }; antwort: number };
  betrieb_anlage_entfernen: { args: { id: number }; antwort: null };
  betrieb_steuer_speichern: { args: { eingabe: SteuerEingabe }; antwort: number };
  betrieb_steuer_loeschen: { args: { id: number }; antwort: null };
  betrieb_steuer_zahlung: { args: { steuerId: number; umsatzId: number }; antwort: null };
  betrieb_ruecklage_einrichten: {
    args: { betriebId: number; kontoId: number; reserviert: string; zufuehrung: string };
    antwort: number;
  };
  uebergabe_ansicht: { args: { jahr: number | null }; antwort: UebergabeAnsicht };
  uebergabe_status_setzen: { args: { jahr: number; schluessel: string; status: UebergabeStatus }; antwort: null };
  /** Bestätigt den heutigen Stand als Fassung. Antwort: ihre Nummer. */
  uebergabe_bestaetigen: { args: { jahr: number }; antwort: number };
  /** Speichert das Paket als ZIP; der Mensch wählt den Ort. null = abgebrochen. */
  uebergabe_exportieren: { args: { jahr: number }; antwort: string | null };
}
