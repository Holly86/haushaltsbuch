// Vertrag von AP3 (docs/PLAN-SCHRITT-1.md). Gegenstück: app/src-tauri/src/befehle/buchungen.rs.
// Muster je Befehl:  befehl_name: { args: { feld: Typ } | undefined; antwort: Typ };
// Beträge immer als BetragAnzeige (aus '../vertrag'), nie als Kommazahl.
// Felder in verschachtelten Objekten heißen wie im Kern (snake_case); nur die obersten
// Argumente eines Befehls schreibt Tauri in camelCase (z. B. gegenId).

import type { BetragAnzeige, EinstellungAnzeige, Kennzahl } from '../vertrag';

export interface Auswahlpunkt {
  wert: string;
  text: string;
}

/** Filter der Buchungsliste. Leere Texte heißen „alle“. */
export interface BuchungsAnfrage {
  /** „2026-11“; null = Monat von heute. */
  monat: string | null;
  konto: number | null;
  /** „“ = alle, „ohne“ = ohne Kategorie, sonst Id der Kategorie als Text. */
  kategorie: string;
  /** „“ = alle, „gemeinsam“ oder „person:<id>“. */
  person: string;
  text: string;
  /** „“ = alle, sonst „ki“, „haendler“, „regel“, „hand“, „uebernommen“, „vorschlag“ oder „ohne“. */
  herkunft?: string;
  /** Schritt 8 · S: „“ = alle, „ohne“ = ohne Schlagwort, sonst Id des Schlagworts als Text. */
  schlagwort?: string;
  /** Schritt 8 · S: „“ = alle, „ohne“ = nur Buchungen ohne Planposten („Nicht im Plan“). */
  plan?: string;
  /** Schritt 9 · G: „“ = alle, „erstattet“ = Käufe mit Gutschrift und ihre Gutschriften, „ohne_kauf“ = Gutschrift ohne Kauf. */
  erstattung?: string;
  /** Ab 1. */
  seite: number | null;
}

/** Zeichen an der Kategorie – automatisch von der KI oder vom Händlerwissen zugeordnet. */
export interface HerkunftMarke {
  art: 'ki' | 'haendler';
  /** „KI“ bzw. „Händler“ */
  kurz: string;
  /** „von der KI zugeordnet“ – Beschriftung und Hinweis. */
  text: string;
}

export interface KategoriePille {
  text: string;
  /** Nur für die Farbe. */
  art: 'normal' | 'umbuchung' | 'ohne' | 'vorschlag' | 'aufgeteilt';
}

export interface BuchungZeile {
  id: number;
  /** „30.11.“ */
  datum: string;
  name: string;
  zweck: string;
  kategorie: KategoriePille;
  konto: string;
  stufe: 'vorgemerkt' | 'gebucht' | 'nachgewiesen';
  /** Mit Plus bei Eingängen, z. B. „+3.150,00 €“. */
  betrag: BetragAnzeige;
  eingang: boolean;
}

export interface KategorieSummeZeile {
  /** Wert für den Kategorie-Filter. */
  wert: string;
  name: string;
  anzahl_text: string;
  kennzahl: Kennzahl;
  gewaehlt: boolean;
}

export interface BuchungenAnsicht {
  monat: string;
  monat_text: string;
  vorheriger: string | null;
  naechster: string | null;
  monate: Auswahlpunkt[];
  konten: Auswahlpunkt[];
  kategorien: Auswahlpunkt[];
  personen: Auswahlpunkt[];
  /** Auswahl „Herkunft“ hinter „Filter ▾“. */
  herkuenfte?: Auswahlpunkt[];
  /** Mit Herkunftsfilter „von der KI“/„Händlerwissen“ ein Satz, was man hier tun kann. */
  herkunft_hinweis?: string;
  zeilen: BuchungZeile[];
  /** Zeichen an der Kategorie je Zeile (Schlüssel: Kennung der Buchung als Text). */
  herkunft_marken?: Record<string, HerkunftMarke>;
  /** Schritt 8 · S: Auswahl „Schlagwort“ („“ alle, „ohne“, Id). */
  schlagwoerter?: Auswahlpunkt[];
  /** Schlagwörter je Zeile (Schlüssel: Kennung der Buchung als Text), auch die ihrer Teile. */
  schlagwort_marken?: Record<string, string[]>;
  /** Alle vorhandenen Schlagwörter (für „Schlagwort vergeben“ bei mehreren Buchungen). */
  alle_schlagwoerter?: string[];
  /** Auswahl „Plan“ („“ alle, „ohne“ = ohne Planposten). */
  plaene?: Auswahlpunkt[];
  /** Mit „ohne Planposten“: „Nicht im Plan“ aus dem Monatsblatt (gleiche Kennzahl). */
  nicht_im_plan?: NichtImPlan;
  /** Schritt 9 · G: Auswahl „Erstattung“ („“ alle, „erstattet“, „ohne_kauf“). */
  erstattungen?: Auswahlpunkt[];
  /** Zeichen „erstattet“, „teilweise erstattet“ bzw. „Erstattung“ je Zeile (Schlüssel: Kennung als Text). */
  erstattung_marken?: Record<string, ErstattungMarke>;
  /** Mit Filter „Gutschrift ohne Kauf“ ein Satz, was man hier tun kann. */
  erstattung_hinweis?: string;
  seite: number;
  seiten: number;
  seiten_text: string;
  anzahl_text: string;
  einnahmen: Kennzahl;
  ausgaben: Kennzahl;
  hinweis_umbuchungen: string;
  /** Schritt 7 · U: „8 Umbuchungen erkannt, davon 6 regelmäßig“ mit Liste; null ohne Umbuchungen. */
  umbuchungen: UmbuchungenUebersicht | null;
  summen_titel: string;
  kategorie_summen: KategorieSummeZeile[];
  leer_text: string;
  hinweis: string | null;
}

/** Schritt 8 · S: Über der Liste mit „ohne Planposten“. */
export interface NichtImPlan {
  kennzahl: Kennzahl;
  text: string;
  /** Nur wenn die Liste die Zahl nicht genau ergibt (oder weiter gefiltert ist). */
  hinweis?: string;
}

/** Schritt 8 · S: Antwort auf „Vorschlag der KI“ – nur Vorschläge, gesetzt wird nichts. */
export interface SchlagwortVorschlag {
  schlagwoerter: string[];
  text: string;
  ton: 'info' | 'achtung';
}

export interface Angabe {
  wert: string;
  notiz: string;
}

export interface TeilZeile {
  betrag: BetragAnzeige;
  kategorie: string;
  person: string;
  notiz: string;
  /** Schritt 8 · S: Schlagwörter nur dieses Teils. */
  schlagwoerter?: string[];
}

export interface Kandidat {
  id: number;
  text: string;
  betrag: BetragAnzeige;
}

export interface BuchungDetail {
  id: number;
  titel: string;
  betrag: BetragAnzeige;
  unterzeile: string;
  stufe: string;
  stufe_text: string;
  originaltext: string;
  herkunft: string;
  kategorie: Angabe;
  /** Wert für die Kategorie-Auswahl („“ = ohne). */
  kategorie_wahl: string;
  vorschlag: boolean;
  /** Schritt 7 · K: Die Kategorie hat die KI gesetzt (Kennzeichen „von der KI“). */
  von_der_ki?: boolean;
  /** Zeichen „KI“ bzw. „Händler“ wie in der Liste. */
  herkunft_marke?: HerkunftMarke;
  /** „Übernehmen“ (Vorschlag) oder „Stimmt so“ (KI, Händlerwissen); null = nichts zu bestätigen. */
  bestaetigen_text?: string | null;
  /** Beschriftung für „künftig immer so“; null, wenn die Buchung keine Gegenpartei hat. */
  kuenftig_text: string | null;
  aufgeteilt: boolean;
  teile: TeilZeile[];
  teile_text: string;
  umbuchung: Angabe | null;
  umbuchung_moeglich: boolean;
  kandidaten: Kandidat[];
  notiz: string;
  kategorien: Auswahlpunkt[];
  personen: Auswahlpunkt[];
  /** Schritt 8 · S: Schlagwörter der ganzen Buchung. */
  schlagwoerter?: string[];
  /** Vorschläge ohne KI: Schlagwörter anderer Buchungen derselben Gegenpartei. */
  schlagwort_vorschlaege?: string[];
  /** Alle vorhandenen Schlagwörter (zum Auswählen beim Eintippen). */
  alle_schlagwoerter?: string[];
  /** Schritt 9 · G: Abschnitt „Erstattung“; fehlt, wenn es nichts zu sagen gibt. */
  erstattung?: ErstattungAngabe;
  /** Schritt 9 · G: Die Kategorie kommt vom verbundenen Kauf – „Ändern“ gibt es dann hier nicht. */
  kategorie_vom_kauf?: boolean;
}

/** Schritt 9 · G: Zeichen in der Buchungsliste. */
export interface ErstattungMarke {
  art: 'erstattet' | 'teilweise' | 'gutschrift';
  /** „erstattet“, „teils erstattet“, „Erstattung“ */
  kurz: string;
  /** Ausgeschrieben für Hinweis und Vorleseprogramme. */
  text: string;
}

/** Eine verbundene Gutschrift (bei einer Gutschrift: ihre Verbindung), je mit „Lösen“. */
export interface ErstattungZeile {
  gutschrift_id: number;
  ausgabe_id: number;
  text: string;
  betrag: BetragAnzeige;
  /** „automatisch verbunden“, „Vorschlag bestätigt“, „von Hand verbunden“ */
  herkunft: string;
}

/** Ein möglicher Partner zum Verbinden – ein Klick verbindet. */
export interface ErstattungKandidat {
  gutschrift_id: number;
  ausgabe_id: number;
  /** Teil einer aufgeteilten Ausgabe; null = ganze Ausgabe. */
  teil_id: number | null;
  text: string;
  betrag: BetragAnzeige;
  /** Gleiche Gegenpartei (sonst „weitere Ausgaben“). */
  passend: boolean;
}

/** Abschnitt „Erstattung“ im Buchungsdialog. */
export interface ErstattungAngabe {
  rolle: 'gutschrift' | 'ausgabe';
  wert: string;
  notiz: string;
  verbunden: boolean;
  zeilen: ErstattungZeile[];
  /** Kauf nach Erstattungen (Kennzahl mit Rechenweg), nur bei einer Ausgabe mit Gutschriften. */
  netto?: Kennzahl;
  kandidaten: ErstattungKandidat[];
  /** Warum hier nichts verbunden werden kann – sichtbar. */
  hinweis?: string;
}

/** So war die Gutschrift verbunden (nur für „Rückgängig“; die Oberfläche liest nichts daraus). */
export interface ErstattungRueckweg {
  ausgabe_id: number;
  teil_id: number | null;
  herkunft: string;
}

export interface ErstattungGeloest extends Aenderung<BuchungDetail> {
  rueckweg: ErstattungRueckweg;
}

/** Ein Teil im Formular „Aufteilen“: Betrag („60,00“) oder Prozent („60“) als Text. Der Kern prüft und rechnet. */
export interface TeilWunsch {
  wert: string;
  kategorie: number | null;
  person: number | null;
  notiz: string;
}

export interface UnterZeile {
  id: number;
  name: string;
  aktiv: boolean;
  buchungen_text: string;
  /** Schritt 10 · V: gewählter Bereich für den Vergleich („“ = Standard). */
  vergleich: string;
  /** „Standard: Wohnen und Energie“ – erste Zeile der Auswahl. */
  vergleich_standard: string;
}

export interface HauptZeile {
  id: number;
  name: string;
  richtung_text: string;
  fest: boolean;
  aktiv: boolean;
  ausblendbar: boolean;
  buchungen_text: string;
  unter: UnterZeile[];
  /** Schritt 10 · V: gewählter Bereich für den Vergleich („“ = Standard). */
  vergleich: string;
  vergleich_standard: string;
  /** Nur Ausgaben werden verglichen. */
  vergleich_moeglich: boolean;
}

export interface RegelZeile {
  id: number;
  art: 'stichwort' | 'gegenpartei' | 'iban';
  art_text: string;
  muster: string;
  kategorie_id: number;
  kategorie: string;
  vorrang: number;
  treffer: number;
  treffer_text: string;
  herkunft_text: string;
}

export interface KategorienAnsicht {
  kategorien: HauptZeile[];
  regeln: RegelZeile[];
  regel_arten: Auswahlpunkt[];
  kategorie_auswahl: Auswahlpunkt[];
  /** Schritt 10 · V: Auswahl für „Bereich für den Vergleich“ (ohne die Zeile „Standard“). */
  vergleich_bereiche: Auswahlpunkt[];
  einstellungen: EinstellungAnzeige[];
  erklaerung: string;
}

export interface RegelWunsch {
  /** null = neue Regel */
  id: number | null;
  art: string;
  muster: string;
  kategorie: number | null;
  /** Ganze Zahl als Text, leer = 0. */
  vorrang: string;
}

/** Antwort auf eine Änderung: fertige Meldung und die neuen Daten. */
export interface Aenderung<T> {
  meldung: string;
  daten: T;
}

/** So stand die Buchung vor dem Zuordnen (nur für „Rückgängig“; die Oberfläche liest nichts daraus). */
export interface KategorieRueckweg {
  kategorie_id: number | null;
  herkunft: string | null;
  regel_id: number | null;
}

export interface KategorieGesetzt extends Aenderung<BuchungDetail> {
  /** Fehlt bei „künftig immer so“: Die Regel hat dann schon andere Buchungen zugeordnet. */
  rueckweg: KategorieRueckweg | null;
}

export interface BuchungenBefehle {
  buchungen_ansicht: { args: { anfrage: BuchungsAnfrage }; antwort: BuchungenAnsicht };
  buchung_detail: { args: { id: number }; antwort: BuchungDetail };
  /** kuenftig = „künftig immer so“: legt eine Regel für die Gegenpartei an. */
  buchung_kategorie_setzen: {
    args: { id: number; kategorie: number | null; kuenftig: boolean };
    antwort: KategorieGesetzt;
  };
  /** „Rückgängig“: den Rückweg aus `buchung_kategorie_setzen` unverändert zurückgeben. */
  buchung_kategorie_zuruecknehmen: {
    args: { id: number; rueckweg: KategorieRueckweg };
    antwort: Aenderung<BuchungDetail>;
  };
  buchung_vorschlag_bestaetigen: { args: { id: number }; antwort: Aenderung<BuchungDetail> };
  buchung_notiz_setzen: { args: { id: number; notiz: string }; antwort: Aenderung<BuchungDetail> };
  buchung_aufteilen: {
    args: { id: number; art: 'betrag' | 'prozent'; teile: TeilWunsch[] };
    antwort: Aenderung<BuchungDetail>;
  };
  buchung_aufteilung_aufheben: { args: { id: number }; antwort: Aenderung<BuchungDetail> };
  /** Schritt 8 · S: Schlagwörter neu setzen (ganze Buchung, je Teil einer Aufteilung). */
  buchung_schlagwoerter_setzen: {
    args: { id: number; ganz: string[]; teile: string[][] };
    antwort: Aenderung<BuchungDetail>;
  };
  /** Ein Schlagwort an mehrere Buchungen hängen oder von ihnen nehmen. Antwort: Meldung. */
  buchungen_schlagwort: { args: { ids: number[]; name: string; entfernen: boolean }; antwort: string };
  /** „Vorschlag der KI“ – setzt nichts. */
  buchung_schlagwort_vorschlag: { args: { id: number }; antwort: SchlagwortVorschlag };
  /** Buchungsliste mit Filter als CSV speichern (Datei-Dialog). Antwort: Meldung, null = abgebrochen. */
  buchungen_csv_speichern: { args: { anfrage: BuchungsAnfrage }; antwort: string | null };
  umbuchung_verbinden: { args: { id: number; gegenId: number }; antwort: Aenderung<BuchungDetail> };
  umbuchung_loesen: { args: { id: number }; antwort: Aenderung<BuchungDetail> };
  /** Schritt 9 · G: Gutschrift mit Kauf verbinden; `id` = Buchung, deren Dialog offen ist. */
  erstattung_verbinden: {
    args: { id: number; gutschriftId: number; ausgabeId: number; teilId: number | null };
    antwort: Aenderung<BuchungDetail>;
  };
  erstattung_loesen: { args: { id: number; gutschriftId: number }; antwort: ErstattungGeloest };
  /** „Rückgängig“ nach dem Lösen: den Rückweg unverändert zurückgeben. */
  erstattung_zuruecknehmen: {
    args: { id: number; gutschriftId: number; rueckweg: ErstattungRueckweg };
    antwort: Aenderung<BuchungDetail>;
  };
  kategorien_ansicht: { args: undefined; antwort: KategorienAnsicht };
  /** Mit elternId eine Unterkategorie (Richtung wie die Hauptkategorie), sonst eine Hauptkategorie. */
  kategorie_anlegen: {
    args: { elternId: number | null; name: string; richtung: 'einnahme' | 'ausgabe' | 'neutral' | null };
    antwort: Aenderung<KategorienAnsicht>;
  };
  kategorie_umbenennen: { args: { id: number; name: string }; antwort: Aenderung<KategorienAnsicht> };
  kategorie_ausblenden: { args: { id: number; ausblenden: boolean }; antwort: Aenderung<KategorienAnsicht> };
  regel_speichern: { args: { regel: RegelWunsch }; antwort: Aenderung<KategorienAnsicht> };
  regel_loeschen: { args: { id: number }; antwort: Aenderung<KategorienAnsicht> };
}

/** Eine Umbuchung im Monat (Schritt 7 · U). Alle Texte aus dem Kern. */
export interface UmbuchungEintrag {
  umsatz_id: number;
  datum: string;
  /** „Gemeinschaftskonto → Tagesgeld“ */
  weg: string;
  betrag: BetragAnzeige;
  /** „beide Seiten verbunden“, „nur eine Seite eingelesen“, „an eigenes Konto außerhalb“ … */
  art: string;
  /** „monatlich · geplant“, „monatlich · noch nicht geplant“ oder leer. */
  regelmaessig: string;
  /** Erfüllt einen Termin im Plan. */
  geplant: boolean;
  /** Offener Vorschlag „regelmäßige Umbuchung“ – „Planen →“ öffnet das Formular. */
  aufgabe_id?: number;
}

export interface UmbuchungenUebersicht {
  text: string;
  hinweis: string;
  zeilen: UmbuchungEintrag[];
}
