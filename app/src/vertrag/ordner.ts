// Vertrag von U3 · Beobachteter Ordner (docs/PLAN-SCHRITT-5.md). Gegenstück: app/src-tauri/src/befehle/ordner.rs.
// Muster je Befehl:  befehl_name: { args: { feld: Typ } | undefined; antwort: Typ };

type Ton = 'gut' | 'neutral' | 'achtung';

export interface OrdnerArt {
  kennung: string;
  text: string;
}

/** Eine gelesene Fassung einer Datei aus dem Ordner. */
export interface OrdnerDatei {
  /** Pfad im Ordner, z. B. „2026-11/IMG_0412.jpg“. */
  name: string;
  /** „30.11.2026 um 14:05“ */
  wann: string;
  /** Klartext, z. B. „in den Eingang aufgenommen“. */
  ergebnis: string;
  ton: Ton;
  dokument_id: number | null;
}

/** Alles für den Reiter „Ordner“ und die Zeile im Eingang. Alle Texte kommen fertig aus dem Kern. */
export interface OrdnerAnsicht {
  nur_lesen: boolean;
  aktiv: boolean;
  /** Der gewählte Ordner; leer, solange keiner gewählt ist. */
  pfad: string;
  abstand_minuten: string;
  unterordner: boolean;
  /** Kennung der Art für alle Dateien; leer = der Eingang erkennt die Art selbst. */
  art: string;
  arten: OrdnerArt[];
  melden_nach_tagen: string;
  /** „PDF, JPG, … und TXT“ */
  dateitypen: string;
  /** „aus“, „beobachtet“, „nicht erreichbar“ … */
  zustand: string;
  ton: Ton;
  /** Zuletzt nachgesehen, nächster Blick. */
  stand: string;
  /** Ab wann übernommen wird; fehlt, solange ausgeschaltet. */
  seit: string | null;
  /** „Auch vorhandene übernehmen“ ist vorgemerkt und läuft noch. */
  vorhandene_vorgemerkt: boolean;
  /** z. B. „12 Dateien übernommen.“ */
  zusammenfassung: string;
  /** Eingeschaltet und ein Ordner ist gewählt. */
  bereit: boolean;
  letzte: OrdnerDatei[];
}

export interface OrdnerMeldung {
  text: string;
  ton: 'gut' | 'info' | 'achtung';
  ansicht: OrdnerAnsicht;
}

export interface OrdnerBefehle {
  ordner_ansicht: { args: undefined; antwort: OrdnerAnsicht };
  /** Setzt `ordner.aktiv`, `.pfad`, `.abstand_minuten`, `.unterordner`, `.art` oder `.melden_nach_tagen`. */
  ordner_einstellung_setzen: { args: { schluessel: string; wert: string }; antwort: OrdnerAnsicht };
  /** Öffnet den Ordnerdialog von Windows und merkt den Ordner. null = abgebrochen. */
  ordner_waehlen: { args: undefined; antwort: OrdnerAnsicht | null };
  ordner_jetzt_nachsehen: { args: undefined; antwort: OrdnerMeldung };
  /** Einmalig auch, was schon vor dem Einschalten im Ordner lag – mit einem ersten Durchgang. */
  ordner_vorhandene_uebernehmen: { args: undefined; antwort: OrdnerMeldung };
}
