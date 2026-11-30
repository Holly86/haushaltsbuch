// Vertrag von AP2 (docs/PLAN-SCHRITT-1.md). Gegenstück: app/src-tauri/src/befehle/eingang.rs.
// Muster je Befehl:  befehl_name: { args: { feld: Typ } | undefined; antwort: Typ };
// Beträge immer als BetragAnzeige (aus '../vertrag'), nie als Kommazahl.

/** Farbe einer Pille oder Meldung. */
export type EingangTon = 'gut' | 'achtung' | 'info' | 'neutral';

/** Eine Ein-Klick-Antwort auf eine Rückfrage. */
export interface EingangAntwort {
  kennung: string;
  text: string;
}

export interface EingangRueckfrage {
  aufgabe_id: number;
  /** Fertiger Fragetext aus dem Kern. */
  frage: string;
  wichtig: boolean;
  antworten: EingangAntwort[];
}

export interface DokumentZeile {
  id: number;
  titel: string;
  /** Zweite Zeile: Art · Eingangsdatum · Dateiart · Größe (· Dateiname). */
  unter: string;
  art: string;
  pille: { text: string; ton: EingangTon };
  /** Fertiger Satz: was mit dem Dokument passiert ist. Leer, solange nur eine Rückfrage offen ist. */
  ergebnis: string;
  rueckfragen: EingangRueckfrage[];
  /** „Noch einmal versuchen“ anbieten. */
  erneut_moeglich: boolean;
  /** Ein Export wurde nicht von selbst verstanden: Spalten zuordnen (teile/ImportZuordnung). */
  spalten_zuordnen: boolean;
}

export interface EingangAnsicht {
  nur_lesen: boolean;
  /** Fertiger Satz, z. B. „3 Dokumente, 1 wartet auf eine Antwort“. */
  zusammenfassung: string;
  /** Neueste zuerst. */
  dokumente: DokumentZeile[];
}

/** Rückmeldung zu einer abgelegten Datei. */
export interface EingangMeldung {
  dateiname: string;
  text: string;
  ton: EingangTon;
  /** null, wenn die Datei nicht aufgenommen werden konnte. */
  dokument_id: number | null;
}

export interface EingangBefehle {
  eingang_ansicht: { args: undefined; antwort: EingangAnsicht };
  /** Dateien, die ins Fenster gezogen wurden. Der Kern liest sie selbst. */
  eingang_pfade_aufnehmen: { args: { pfade: string[] }; antwort: EingangMeldung[] };
  /** Öffnet den Dateidialog von Windows (mehrere Dateien möglich). null = abgebrochen. */
  eingang_dateien_waehlen: { args: undefined; antwort: EingangMeldung[] | null };
  /** Ein-Klick-Antwort auf eine Rückfrage; die übrigen Schritte laufen im Kern. */
  eingang_antworten: { args: { aufgabeId: number; antwort: string }; antwort: null };
  eingang_erneut_versuchen: { args: { dokumentId: number }; antwort: EingangMeldung };
  /** Öffnet das Original mit dem Standardprogramm von Windows. */
  eingang_original_oeffnen: { args: { dokumentId: number }; antwort: null };
}
