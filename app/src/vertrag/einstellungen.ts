// Vertrag von T1 · Einstellungen (docs/PLAN-SCHRITT-4.md). Gegenstück: app/src-tauri/src/befehle/einstellungsseite.rs.
// Muster je Befehl:  befehl_name: { args: { feld: Typ } | undefined; antwort: Typ };
// Alle Werte kommen als fertige Texte aus dem Kern; die Oberfläche formatiert und rechnet nichts.

export interface EinstellungAuswahlpunkt {
  wert: string;
  text: string;
}

/** Welche Eingabe zur Einstellung passt. */
export interface EinstellungEingabe {
  /** „kategorien“ (U4): Kästchen, mehrere wählbar; `wert` = Kennungen mit Komma. */
  art: 'text' | 'mehrzeilig' | 'zahl' | 'betrag' | 'prozent' | 'janein' | 'wahl' | 'kategorien';
  /** Einheit hinter dem Feld („Tage“, „€“, „%“); leer bei Text und Wahl. */
  einheit: string;
  /** Möglichkeiten bei „wahl“, „janein“ und „kategorien“. */
  wahl: EinstellungAuswahlpunkt[];
  /** Inhalt des Felds beim Öffnen (Betrag „1.000,00“, Wahl als Kennung). */
  wert: string;
}

export interface EinstellungZeile {
  schluessel: string;
  titel: string;
  hinweis: string;
  /** Wert im Klartext („1.000,00 €“, „15 Tage“). Geheimnisse nur „eingetragen“. */
  wert_text: string;
  standard_text: string;
  geaendert: boolean;
  geheim: boolean;
  eingabe: EinstellungEingabe;
  /** Schritt 10 · A: steht zuerst (üblich oder geändert); sonst hinter „Weitere Einstellungen“. */
  ueblich: boolean;
}

export interface EinstellungsGruppe {
  kennung: string;
  titel: string;
  /** „1 von 4 geändert“ oder leer. */
  geaendert_text: string;
  /** Schritt 10 · A: „Weitere Einstellungen (6)“ oder leer. */
  weitere_text: string;
  /** Übliche zuerst. */
  eintraege: EinstellungZeile[];
}

/** Einstellungen, die an anderer Stelle stehen (Sprung dorthin). */
export interface EinstellungOrtVerweis {
  titel: string;
  inhalt: string;
  anzahl_text: string;
  seite: string;
  reiter: string | null;
}

export interface BerechnungAnsicht {
  gruppen: EinstellungsGruppe[];
  anderswo: EinstellungOrtVerweis[];
  nur_lesen: boolean;
}

export interface PersonZeile {
  id: number;
  name: string;
  bezuege_text: string;
  entfernbar: boolean;
  entfernen_hinweis: string;
}

export interface HaushaltAnsicht {
  name: string;
  personen: PersonZeile[];
  bundesland: EinstellungZeile;
  /** Schritt 10 · A: Personen im Haushalt für den Vergleich mit Durchschnittshaushalten. */
  haushaltsgroesse: EinstellungZeile;
  /** Schritt 10 · A: „Erklärungen und Hinweise zeigen“. */
  erklaerungen: EinstellungZeile;
  hinweise: HinweiseStand;
  module: ModulStand;
  nur_lesen: boolean;
}

// ── Schritt 10 · A: Hinweise und Module ──

export interface HinweisAusgeblendet {
  schluessel: string;
  /** „Überblick › Auswertungen: Der gewählte Zeitraum läuft noch“ */
  text: string;
  /** „ausgeblendet am 30.11.2026“ */
  seit: string;
}

export interface HinweiseStand {
  /** Einstellung „Erklärungen und Hinweise zeigen“. */
  modus: 'immer' | 'neue' | 'nie';
  /** Schlüssel, die mit „Verstanden“ ausgeblendet wurden. */
  verstanden: string[];
  ausgeblendet: HinweisAusgeblendet[];
  /** „3 Hinweise ausgeblendet“ */
  ausgeblendet_text: string;
}

export interface ModulZeile {
  kennung: string;
  titel: string;
  text: string;
  an: boolean;
  /** „eingeblendet“ oder „ausgeblendet seit 30.11.2026“ */
  zustand: string;
}

export interface ModulStand {
  zeilen: ModulZeile[];
  aus: string[];
  /** Unterseiten als „seite/teil“ (Teil klein mit Bindestrichen), die in der Seitenleiste fehlen. */
  unterseiten_aus: string[];
  /** Einträge von „+ Neu“, die fehlen. */
  neu_aus: string[];
  /** Abschnitte auf bleibenden Seiten, die fehlen (z. B. „notfall“). */
  abschnitte_aus: string[];
  /** „Alle Module eingeblendet“ oder „2 Module ausgeblendet“ */
  kurz: string;
}

/** Was jede Seite braucht, um Hinweise und Module richtig zu zeigen. */
export interface OberflaecheAnsicht {
  hinweise: HinweiseStand;
  module: ModulStand;
}

/** U4: Eine Einstellung an ihrem eigenen Ort (Sicherung, KI, Nebenkosten …). */
export interface EinstellungAmOrt {
  zeile: EinstellungZeile;
  /** „KI und Automatik“ – wo sie steht. */
  ort: string;
  nur_lesen: boolean;
}

/** Kennung des Orts, wie der Kern sie kennt (`Ort::kennung`). */
export type EinstellungOrt =
  | 'haushalt'
  | 'kategorien-und-regeln'
  | 'daten-und-sicherung'
  | 'ki'
  | 'nebenkosten';

export interface EinstellungenBefehle {
  einstellungen_berechnung: { args: undefined; antwort: BerechnungAnsicht };
  /** Eingabe in deutscher Schreibweise; der Kern prüft. Antwort: Meldungstext. */
  einstellung_eingeben: { args: { schluessel: string; eingabe: string }; antwort: string };
  /** Standard wiederherstellen. Antwort: Meldungstext mit dem Standard. */
  einstellung_standard: { args: { schluessel: string }; antwort: string };
  /** U4: Anzeige an ihrem Ort; andere Einstellungen und Geheimnisse lehnt der Kern ab. */
  einstellung_am_ort: { args: { ort: EinstellungOrt; schluessel: string }; antwort: EinstellungAmOrt };
  /** U4: Eingabe an ihrem Ort (Art und Prüfungen des Orts im Kern). Antwort: Meldungstext. */
  einstellung_am_ort_eingeben: {
    args: { ort: EinstellungOrt; schluessel: string; eingabe: string };
    antwort: string;
  };
  /** U4: Standard wiederherstellen an ihrem Ort. Antwort: Meldungstext. */
  einstellung_am_ort_standard: { args: { ort: EinstellungOrt; schluessel: string }; antwort: string };
  haushalt_ansicht: { args: undefined; antwort: HaushaltAnsicht };
  haushalt_name_setzen: { args: { name: string }; antwort: string };
  haushalt_person_anlegen: { args: { name: string }; antwort: string };
  haushalt_person_umbenennen: { args: { id: number; name: string }; antwort: string };
  /** Nur ohne Bezüge; sonst Fehler mit dem Satz, warum nicht. */
  haushalt_person_entfernen: { args: { id: number }; antwort: string };
  // Schritt 10 · A
  oberflaeche_ansicht: { args: undefined; antwort: OberflaecheAnsicht };
  /** „Verstanden“: blendet den Hinweis in diesem Haushalt dauerhaft aus. */
  hinweis_verstanden: { args: { kennung: string }; antwort: OberflaecheAnsicht };
  /** Antwort: Meldungstext. */
  hinweis_wieder_zeigen: { args: { kennung: string }; antwort: string };
  hinweise_zuruecksetzen: { args: undefined; antwort: string };
  /** Modul ein- oder ausblenden; die Daten bleiben. Antwort: Meldungstext. */
  modul_setzen: { args: { kennung: string; an: boolean }; antwort: string };
}
