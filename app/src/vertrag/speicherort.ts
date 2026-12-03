// R2 · Speicherort (Tauri: app/src-tauri/src/befehle/speicherort.rs).
// Die Vorschau im Browser kennt keinen Dateidialog: Dort antworten diese Befehle ehrlich „nur im Programm“.
import type { Zustand } from '../vertrag';

/** Neuer Zustand und ein fertiger Satz. */
export interface OrtMeldung {
  zustand: Zustand;
  text: string;
}

export interface SpeicherortBefehle {
  /** Vor dem Anlegen: Ordner für die neue Haushaltsdatei wählen. null = abgebrochen. */
  speicherort_ordner_waehlen: { args: undefined; antwort: Zustand | null };
  /** „Speicherort ändern …“: Ordner wählen, sicher umziehen. Gesperrt braucht es die Passphrase. null = abgebrochen. */
  speicherort_aendern: {
    args: { passphrase: string | null };
    antwort: OrtMeldung | null;
  };
  /** Nach dem Umzug: alte Datei entfernen (nur nach Rückfrage) oder behalten. */
  speicherort_alte_datei: { args: { entfernen: boolean }; antwort: OrtMeldung };
  /** „Andere Haushaltsdatei öffnen …“: schließt den offenen Haushalt. null = abgebrochen. */
  haushaltsdatei_waehlen: { args: undefined; antwort: Zustand | null };
}
