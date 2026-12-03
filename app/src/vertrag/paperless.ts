// Vertrag von S4 · Paperless-ngx (docs/PLAN-SCHRITT-3.md). Gegenstück: app/src-tauri/src/befehle/paperless.rs.
// Muster je Befehl:  befehl_name: { args: { feld: Typ } | undefined; antwort: Typ };

type Ton = 'gut' | 'neutral' | 'achtung';

// ── Paperless-ngx ────────────────────────────────────────────────────────────

export interface PaperlessArt {
  kennung: string;
  text: string;
}

/** Ein Dokumenttyp aus Paperless und die Art, als die seine Dokumente in den Eingang kommen. */
export interface PaperlessTyp {
  id: number;
  name: string;
  /** Kennung der Art; leer = keine Zuordnung. */
  art: string;
}

export interface PaperlessAbgeholt {
  titel: string;
  /** „30.11.2026 um 14:05“ */
  wann: string;
  /** Klartext, z. B. „in den Eingang aufgenommen“. */
  ergebnis: string;
  ton: Ton;
  dokument_id: number | null;
}

/** Alles für den Reiter „Paperless“ und die Zeile im Eingang. Alle Texte kommen fertig aus dem Kern. */
export interface PaperlessAnsicht {
  nur_lesen: boolean;
  aktiv: boolean;
  adresse: string;
  /** Nur ob ein Token eingetragen ist. Der Wert selbst kommt nie in die Oberfläche. */
  token_eingetragen: boolean;
  abstand_minuten: string;
  melden_nach_tagen: string;
  /** „aus“, „verbunden“, „nicht erreichbar“ … */
  zustand: string;
  ton: Ton;
  /** Zuletzt erreicht, nächster Versuch. */
  stand: string;
  /** Ab wann abgeholt wird; fehlt, solange ausgeschaltet. */
  seit: string | null;
  /** Deutlicher Hinweis bei unverschlüsselter Adresse im Heimnetz. */
  hinweis_adresse: string | null;
  /** z. B. „12 Dokumente abgeholt.“ */
  zusammenfassung: string;
  /** Eingeschaltet, Adresse und Token sind da. */
  bereit: boolean;
  typen: PaperlessTyp[];
  arten: PaperlessArt[];
  letzte: PaperlessAbgeholt[];
}

export interface PaperlessMeldung {
  text: string;
  ton: 'gut' | 'info' | 'achtung';
  ansicht: PaperlessAnsicht;
}

export interface PaperlessBefehle {
  paperless_ansicht: { args: undefined; antwort: PaperlessAnsicht };
  /** Setzt `paperless.aktiv`, `.adresse`, `.token`, `.abstand_minuten` oder `.melden_nach_tagen`. */
  paperless_einstellung_setzen: { args: { schluessel: string; wert: string }; antwort: PaperlessAnsicht };
  paperless_typ_zuordnen: { args: { typId: number; art: string }; antwort: PaperlessAnsicht };
  paperless_verbindung_pruefen: { args: undefined; antwort: PaperlessMeldung };
  paperless_jetzt_abholen: { args: undefined; antwort: PaperlessMeldung };
}
