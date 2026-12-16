// Vertrag von Schritt 10 · V · „Bons vom Handy“ (Einrichtungshilfe im Eingang).
// Gegenstück: app/src-tauri/src/befehle/handy_bons.rs; Typen wie kern::ordner::cloud.

export interface CloudOrdner {
  kennung: string;
  /** „OneDrive (privat)“, „Dropbox“ … */
  dienst: string;
  pfad: string;
  /** Der vorgeschlagene Unterordner für Bons. */
  ziel: string;
  /** Den Unterordner gibt es schon. */
  vorhanden: boolean;
  hinweis: string | null;
  /** Schritt für Schritt für das Handy. */
  schritte: string[];
}

export interface HandyBonsAnsicht {
  nur_lesen: boolean;
  ordner: CloudOrdner[];
  /** Kennung des Cloud-Ordners, dessen Bon-Ordner schon beobachtet wird. */
  eingerichtet: string | null;
  /** Sichtbar, wenn schon ein anderer Ordner beobachtet wird. */
  anderer_ordner: string | null;
  /** Kein Cloud-Ordner gefunden: was stattdessen geht. */
  leer: string | null;
  format_hinweis: string;
  erklaerung: string;
  unterordner: string;
}

export interface HandyBonsBefehle {
  handy_bons_ansicht: { args: undefined; antwort: HandyBonsAnsicht };
  /** Legt (wenn nötig) den Unterordner an und beobachtet ihn. */
  handy_bons_einrichten: { args: { kennung: string }; antwort: { meldung: string; ansicht: HandyBonsAnsicht } };
}
