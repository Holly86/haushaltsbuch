// Vertrag von AP1 (docs/PLAN-SCHRITT-1.md). Gegenstück: app/src-tauri/src/befehle/import.rs.
// Muster je Befehl:  befehl_name: { args: { feld: Typ } | undefined; antwort: Typ };
// Beträge immer als BetragAnzeige (aus '../vertrag'), nie als Kommazahl.

import type { BetragAnzeige } from '../vertrag';

/** Bedeutungen, die einer Spalte zugeordnet werden können (Feldnamen von `kern::import::Zuordnung`). */
export type Rollenname =
  | 'datum'
  | 'wertstellung'
  | 'betrag'
  | 'soll'
  | 'haben'
  | 'vorzeichen'
  | 'gegenpartei'
  | 'verwendungszweck'
  | 'buchungstext'
  | 'konto'
  | 'waehrung'
  | 'status'
  | 'mandatsreferenz'
  | 'glaeubiger_id'
  | 'gegen_iban';

/** Spalte (ab 0) je Bedeutung; null = gibt es in der Datei nicht. */
export type Zuordnung = Record<Rollenname, number | null>;

export interface Rolle {
  kennung: Rollenname;
  titel: string;
  hinweis: string;
}

/** Eine Zeile, wie der Kern sie mit der Zuordnung liest. Texte fertig formatiert. */
export interface ProbeZeile {
  /** z. B. „30.11.2026“; bei Fehlern der Rohtext der Zelle */
  datum: string;
  betrag: BetragAnzeige | null;
  gegenpartei: string;
  verwendungszweck: string;
  /** „vorgemerkt“ oder leer */
  stand: string;
  /** Gesetzt, wenn die Zeile nicht gelesen werden kann. */
  fehler: string | null;
}

export interface Spaltenprobe {
  /** Höchstens fünf Zeilen */
  zeilen: ProbeZeile[];
  lesbar: number;
  fehlerhaft: number;
  /** Was noch fehlt. Leer = bereit. */
  fehlt: string[];
  bereit: boolean;
  /** Fertiger Satz, z. B. „Alle 5 Zeilen lesbar.“ */
  text: string;
}

export interface Spaltenvorschlag {
  signatur: string;
  /** Spaltennamen aus der Kopfzeile der Datei */
  spalten: string[];
  zuordnung: Zuordnung;
  rollen: Rolle[];
  probe: Spaltenprobe;
  dateiname: string;
}

/** Ergebnis je gebuchtem Konto (Auszug aus `kern::auszug::Einlesebericht`). */
export interface Einlesebericht {
  konto_id: number;
  herkunft_id: number;
  neu: number;
  schon_vorhanden: number;
  ergaenzt: number;
  vormerkungen_gebucht: number;
  vormerkungen_entfallen: number;
  /** Fertiger Satz, z. B. „3 neue Umsätze, 1 schon vorhanden.“ */
  text: string;
}

/** Ein Auszug, dessen Konto unbekannt ist: Rückfrage in „Zu erledigen“. */
export interface WartenderAuszug {
  aufgabe_id: number;
  text: string;
}

export interface ImportErgebnis {
  format: string;
  kennung: string;
  berichte: Einlesebericht[];
  wartend: WartenderAuszug[];
  spalten_vorschlag: Spaltenvorschlag | null;
  hinweise: string[];
  /** Fertiger Satz für die Oberfläche */
  text: string;
}

export interface ImportBefehle {
  /** Vorschlag zur Spaltenzuordnung eines Dokuments aus dem Eingang. */
  import_spalten_vorschlag: { args: { dokumentId: number }; antwort: Spaltenvorschlag };
  /** Probe der ersten Zeilen mit einer geänderten Zuordnung. */
  import_spalten_probe: { args: { dokumentId: number; zuordnung: Zuordnung }; antwort: Spaltenprobe };
  /** Zuordnung merken (für diese Kopfzeile) und das Dokument einlesen. */
  import_spalten_bestaetigen: { args: { dokumentId: number; zuordnung: Zuordnung }; antwort: ImportErgebnis };
}
