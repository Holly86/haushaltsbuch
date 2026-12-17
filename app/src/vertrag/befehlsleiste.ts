// Schritt 10 · B2b: Befehlsleiste (Strg K, „/“) – feste Befehle mit Vorschau und „Rückgängig“.
// Kern: crates/kern/src/befehlsleiste.rs · Programmfenster: app/src-tauri/src/befehle/befehlsleiste.rs.
// Die Oberfläche zeigt nur an: Liste, Titel, Vorschau (alt → neu, Wirkung) und Meldungen kommen
// fertig aus dem Kern. Die KI wählt höchstens einen Befehl aus der Liste; geprüft, gerechnet und
// ausgeführt wird im Kern – und erst nach „Übernehmen“.

/** Typ eines Parameters – bestimmt das Eingabefeld. */
export type BefehlTyp = 'seite' | 'neu' | 'konto' | 'kategorie' | 'text' | 'betrag' | 'tag' | 'wahl';

/** Wohin ein Befehl führt. Nur „aendern“ ändert Daten (immer mit Vorschau). */
export type BefehlZiel = 'seite' | 'neu' | 'auswertung' | 'aendern' | 'assistent';

export interface BefehlAuswahl {
  wert: string;
  text: string;
}

export interface BefehlParameter {
  name: string;
  titel: string;
  typ: BefehlTyp;
  pflicht: boolean;
  /** Was zur Wahl steht; leer bei Text, Betrag, Tag. */
  auswahl: BefehlAuswahl[];
}

export interface BefehlAnzeige {
  kennung: string;
  /** „Stand von <Konto> abgleichen“ */
  name: string;
  beschreibung: string;
  ziel: BefehlZiel;
  ziel_text: string;
  parameter: BefehlParameter[];
  beispiel: string;
}

export interface BefehlSprung {
  text: string;
  seite: string;
  reiter: string | null;
  id: number | null;
}

/** Was ein Befehl öffnet, der nichts ändert. */
export type BefehlAktion =
  | { art: 'seite'; sprung: BefehlSprung }
  | { art: 'neu'; kennung: string }
  /** Abfrage für Überblick › Auswertungen (wie `Abfrage` in vertrag/auswertung.ts). */
  | { art: 'auswertung'; abfrage: unknown }
  | { art: 'assistent'; text: string };

/** Ein Befehl mit dem, was aus der Eingabe erkannt und geprüft wurde. */
export interface BefehlVorschlag {
  befehl: string;
  titel: string;
  /** Beschreibung – oder was noch fehlt. */
  unter: string;
  ziel: BefehlZiel;
  parameter: Record<string, string>;
  /** Namen der Pflicht-Parameter, die noch fehlen (dann zeigt die Leiste das Formular). */
  fehlt: string[];
  /** „liste“, „stichworte“ oder „ki“ */
  quelle: string;
  /** Was die Prüfung verworfen hat (immer sichtbar). */
  verworfen: string[];
  /** Gesetzt, wenn der Befehl nichts ändert und alles da ist. */
  aktion: BefehlAktion | null;
}

export interface BefehlsListe {
  befehle: BefehlAnzeige[];
  /** Fertige Einträge: jede Seite („Gehe zu …“) und jeder „+ Neu“-Eintrag. */
  fertig: BefehlVorschlag[];
}

export interface BefehlVorschauZeile {
  titel: string;
  /** Der Stand von vorher; null, wenn etwas neu entsteht. */
  alt: string | null;
  neu: string;
}

/** Was ein Befehl bewirken würde – gerechnet im Kern, ohne etwas zu ändern. */
export interface BefehlVorschau {
  befehl: string;
  titel: string;
  zeilen: BefehlVorschauZeile[];
  wirkung: string[];
  /** Was dagegen spricht (bleibt immer sichtbar). */
  achtung: string | null;
  uebernehmbar: boolean;
  sprung: BefehlSprung | null;
  parameter: Record<string, string>;
}

/** Antwort auf eine Eingabe in natürlicher Sprache. */
export interface BefehlAntwort {
  /** null: kein Befehl – die Eingabe geht an den Assistenten. */
  vorschlag: BefehlVorschlag | null;
  vorschau: BefehlVorschau | null;
  /** Was geschehen ist, in Schritten. */
  schritte: { text: string }[];
  /** „ki“ oder „stichworte“ */
  quelle: string;
}

export interface BefehlAusgefuehrt {
  /** Satz für die Meldung. */
  text: string;
  /** Nummer des Laufs für „Rückgängig“. */
  lauf_id: number;
  sprung: BefehlSprung | null;
}

export interface BefehlsleisteBefehle {
  befehl_liste: { args: undefined; antwort: BefehlsListe };
  /** Befehle, die zur Eingabe passen – ohne KI, während des Tippens. */
  befehl_vorschlagen: { args: { text: string }; antwort: BefehlVorschlag[] };
  /**
   * Eingabe in natürlicher Sprache → ein Befehl (mit KI ohne Sperre, sonst nach Stichworten).
   * `kennung` wie bei `assistent_fragen`; „Abbrechen“ läuft über `assistent_abbrechen`.
   */
  befehl_fragen: { args: { text: string; kennung: number }; antwort: BefehlAntwort };
  /** Prüft die Angaben aus dem Formular; bei Befehlen, die nichts ändern, steht in `aktion` das Ziel. */
  befehl_pruefen: { args: { befehl: string; parameter: Record<string, string> }; antwort: BefehlVorschlag };
  befehl_vorschau: { args: { befehl: string; parameter: Record<string, string> }; antwort: BefehlVorschau };
  befehl_ausfuehren: { args: { befehl: string; parameter: Record<string, string> }; antwort: BefehlAusgefuehrt };
  /** „Rückgängig“ für einen Lauf; Antwort: Satz für die Meldung. */
  befehl_zuruecknehmen: { args: { lauf: number }; antwort: string };
}
