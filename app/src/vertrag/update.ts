// Vertrag von Schritt 8 · R · Versionen und Updates (docs/PLAN-SCHRITT-8.md).
// Gegenstück: app/src-tauri/src/update.rs. Alle Texte kommen fertig aus dem Programm.
import type { Neuigkeit } from './notfall';

/** nicht_gesucht · aktuell · neu (Update verfügbar) · fehler · nicht_eingerichtet (kein Signaturschlüssel). */
export type UpdateStand = 'nicht_gesucht' | 'aktuell' | 'neu' | 'fehler' | 'nicht_eingerichtet';

export interface UpdateAnsicht {
  /** „Version 0.8.0“ – die laufende Version. */
  version: string;
  stand: UpdateStand;
  /** „Version 0.8.1 verfügbar“, „Sie haben die neueste Version.“, Fehlertext … */
  text: string;
  /** Kurzzeile des zugeklappten Abschnitts („Update auf 0.8.1 verfügbar“). */
  kurz: string;
  /** „0.8.1“, nur wenn es ein Update gibt. */
  neue_version: string | null;
  /** „Veröffentlicht am 04.12.2026“ */
  veroeffentlicht: string | null;
  /** Neuigkeiten der neuen Version. */
  neuigkeiten: Neuigkeit[];
  /** „Zuletzt gesucht: 04.12.2026, 10:12“ */
  gesucht: string | null;
  /** Was beim Aktualisieren passiert (Sicherung, Neustart). */
  hinweis: string;
  eingerichtet: boolean;
  /** Läuft gerade eine Installation? */
  laeuft: boolean;
}

export interface UpdateBefehle {
  /** Stand ohne Netz: laufende Version, Ergebnis der letzten Suche dieser Sitzung. */
  update_ansicht: { args: undefined; antwort: UpdateAnsicht };
  /**
   * Sucht bei GitHub nach einer neueren Version. `beimStart`: nur, wenn die Einstellung
   * „Beim Start nach Updates suchen“ an ist und in dieser Sitzung noch nicht gesucht wurde.
   */
  update_pruefen: { args: { beimStart: boolean }; antwort: UpdateAnsicht };
  /**
   * Sichert die Haushaltsdatei, lädt das Update, prüft die Signatur und installiert es. Unter Windows
   * beendet sich das Programm dabei und startet neu. Fortschritt als Ereignis „update-fortschritt“ (Text).
   */
  update_installieren: { args: undefined; antwort: string };
}
