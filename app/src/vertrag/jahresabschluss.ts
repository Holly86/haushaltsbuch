// Vertrag von Schritt 8 · J · Steuer-Jahresabschluss. Gegenstück: app/src-tauri/src/befehle/jahresabschluss.rs.
// Alle Texte kommen fertig aus dem Kern (kern::jahresabschluss); die Oberfläche rechnet nichts.

import type { Kennzahl } from "../vertrag";
import type { FallEingabe, MappeArt, MappePerson } from "./steuermappe";

/** erledigt (grün), offen, wartet (noch nicht dran), entfaellt (zählt nicht mit). */
export type JahrPunktStand = "erledigt" | "offen" | "wartet" | "entfaellt";

/** Sprung „→“. Person und Jahr setzt die Oberfläche vorher als Kontext der Kopfleiste. */
export interface JahrSprung {
  text: string;
  seite: string;
  reiter: string | null;
  id: number | null;
  person_id: number | null;
  jahr: number | null;
  /** Abschnitt der Zielseite, der aufgeklappt und ins Bild gerückt wird (z. B. „ruecklage“). */
  abschnitt: string | null;
}

/** Knopf am Punkt; `wert` geht an `jahresabschluss_haken`. */
export interface JahrKnopf {
  wert: "erledigt" | "nicht_noetig" | "zuruecknehmen";
  text: string;
}

export interface JahrPunkt {
  schluessel: string;
  titel: string;
  text: string;
  stand: JahrPunktStand;
  stand_text: string;
  ton: "gut" | "neutral" | "info" | "achtung";
  sprung: JahrSprung | null;
  knoepfe: JahrKnopf[];
  /** Bescheinigung als Fall der Steuermappe erfassen (vorausgefüllt). */
  vorlage: FallEingabe | null;
  /** Zahl zum Punkt, z. B. „Fehlt in der Rücklage“ – dieselbe Kennzahl wie auf der Seite Betriebe. */
  kennzahl: Kennzahl | null;
  von_der_ki: boolean;
  eigene_id: number | null;
}

export interface JahrGruppe {
  kennung: "mappen" | "betriebe" | "bescheinigungen" | "abgabe";
  titel: string;
  /** „2 von 4 erledigt“ */
  kurz: string;
  offen: number;
  punkte: JahrPunkt[];
  leer: string;
}

export interface JahrFortschritt {
  schluessel: string;
  prozent: number;
  /** „22 %“ */
  text: string;
  /** „5 von 22 Punkten erledigt“ */
  unter: string;
  erledigt: number;
  gesamt: number;
}

export interface JahrFrist {
  /** „Montag, 02.08.2027“ */
  text: string;
  /** „noch 245 Tage“ */
  unter: string;
  ton: "gut" | "neutral" | "achtung";
  hinweis: string | null;
  erklaerung: string;
}

export interface JahresabschlussAnsicht {
  nur_lesen: boolean;
  jahr: number;
  jahre: number[];
  stand: string;
  laufend: string | null;
  fortschritt: JahrFortschritt;
  frist: JahrFrist;
  gruppen: JahrGruppe[];
  ki_bereit: boolean;
  personen: MappePerson[];
  arten: MappeArt[];
  keine_steuer: string;
  uebergabe: JahrSprung;
}

export interface BescheinigungEingabe {
  jahr: number;
  person_id: number | null;
  titel: string;
  aussteller: string;
  grund: string;
  quelle: "hand" | "ki";
}

export interface KiBescheinigung {
  titel: string;
  aussteller: string;
  grund: string;
  person_id: number | null;
  /** „für Tom“ oder „gemeinsam“ */
  person: string;
}

export interface KiBescheinigungen {
  jahr: number;
  vorschlaege: KiBescheinigung[];
  text: string;
  ton: "info" | "gut" | "achtung";
}

export interface JahresabschlussBefehle {
  /** Ohne Jahr: Vorjahr, solange seine Frist läuft (ab dem Erinnerungsmonat), sonst das laufende. */
  jahresabschluss_ansicht: {
    args: { jahr: number | null };
    antwort: JahresabschlussAnsicht;
  };
  jahresabschluss_haken: {
    args: { jahr: number; schluessel: string; wert: JahrKnopf["wert"] };
    antwort: null;
  };
  /** Antwort: Kennung der aufgenommenen Bescheinigung. */
  jahresabschluss_bescheinigung_aufnehmen: {
    args: { eingabe: BescheinigungEingabe };
    antwort: number;
  };
  jahresabschluss_bescheinigung_entfernen: {
    args: { id: number };
    antwort: null;
  };
  /** Die KI schlägt fehlende Bescheinigungen vor; gespeichert wird nichts. */
  jahresabschluss_ki_vorschlagen: {
    args: { jahr: number };
    antwort: KiBescheinigungen;
  };
}
