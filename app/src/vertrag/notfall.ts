// Vertrag von T5 · Notfallfassung (docs/PLAN-SCHRITT-4.md). Gegenstück: app/src-tauri/src/befehle/notfall.rs.
// Muster je Befehl:  befehl_name: { args: { feld: Typ } | undefined; antwort: Typ };
// Beträge immer als BetragAnzeige (aus '../vertrag'), nie als Kommazahl.

export interface Neuigkeit {
  titel: string;
  punkte: string[];
}

export interface VersionAnzeige {
  /** „Version 0.1.0“ */
  programm: string;
  /** „Aufbau der Haushaltsdatei: Stand 23“ */
  datenstand: string;
  /** Was ein Update mit den Daten macht. */
  update: string;
  /** Neuester Schritt zuerst. */
  neuigkeiten: Neuigkeit[];
}

export interface NotfallAnsicht {
  text: string;
  /** Was in der Datei steht. */
  inhalt: string[];
  schutz: string;
  mit_sicherung: boolean;
  mit_sicherung_titel: string;
  mit_sicherung_hinweis: string;
  /** „30.11.2026 um 10:12 · Haushaltsbuch-Ansicht-2026-11-30.html“ */
  letzte: string | null;
  nur_lesen: boolean;
  version: VersionAnzeige;
}

export interface NotfallBefehle {
  notfall_ansicht: { args: undefined; antwort: NotfallAnsicht };
  /** „Ansichtsfassung mit jeder Sicherung“ ein- oder ausschalten. */
  notfall_mit_sicherung_setzen: { args: { an: boolean }; antwort: NotfallAnsicht };
  /**
   * Prüft die Passphrase, erzeugt die verschlüsselte HTML-Datei und öffnet den Speichern-Dialog.
   * Antwort: fertiger Meldungstext, null = abgebrochen. Falsche Passphrase → Fehler `falsche_passphrase`.
   */
  notfall_speichern: { args: { passphrase: string }; antwort: string | null };
}
