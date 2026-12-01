// Vertrag von S4 · Paperless-ngx und PSD2 (docs/PLAN-SCHRITT-3.md). Gegenstück: app/src-tauri/src/befehle/paperless.rs.
// Muster je Befehl:  befehl_name: { args: { feld: Typ } | undefined; antwort: Typ };
// Beträge immer als BetragAnzeige (aus '../vertrag'), nie als Kommazahl.

import type { BetragAnzeige } from '../vertrag';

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

// ── PSD2 ─────────────────────────────────────────────────────────────────────

export interface Psd2Dienst {
  adresse: string;
  anwendung_eingetragen: boolean;
  schluessel_eingetragen: boolean;
  rueckkehr_adresse: string;
  gueltigkeit_tage: string;
  vollstaendig: boolean;
}

export interface Psd2Saldo {
  /** Für data-kennzahl. */
  schluessel: string;
  betrag: BetragAnzeige;
  titel: string;
  hinweis: string | null;
  /** T4: der Stand, den das Programm für diesen Tag rechnet, wenn er abweicht (fertiger Text). */
  gerechnet: string | null;
}

/** T4: Ein Konto mit eingeschaltetem PSD2-Dienst in der Karte „Umsätze abrufen“ (Eingang). */
export interface Psd2AbrufKonto {
  konto_id: number;
  name: string;
  /** z. B. „Beispielbank · über PSD2-Dienst“ */
  unter: string;
  /** Kurz für die Pille, z. B. „verbunden“. */
  zustand: string;
  ton: Ton;
  /** „Zuletzt abgerufen am …“ oder was noch fehlt. */
  zuletzt: string;
  /** Fertiger Satz zum Kontostand laut Bank, mit Vergleich. */
  saldo_satz: string | null;
  saldo_stimmt: boolean | null;
  /** Der Abruf ist möglich; sonst führt „→“ zur Einrichtung im Konto. */
  abrufbar: boolean;
}

export type Psd2Schritt =
  | 'aus'
  | 'dienst_fehlt'
  | 'bank_fehlt'
  | 'zustimmung_fehlt'
  | 'wartet_auf_code'
  | 'verbunden'
  | 'abgelaufen';

/** Alles für den Abschnitt „PSD2-Dienst“ im Seitenpanel eines Kontos. */
export interface Psd2Ansicht {
  konto_id: number;
  nur_lesen: boolean;
  eingeschaltet: boolean;
  schritt: Psd2Schritt;
  zustand: string;
  ton: Ton;
  stand: string;
  dienst: Psd2Dienst;
  bank: string;
  land: string;
  zustimmung_adresse: string | null;
  gueltig: string | null;
  zuletzt: string | null;
  saldo: Psd2Saldo | null;
  abrufbar: boolean;
}

export interface Psd2Meldung {
  text: string;
  ton: 'gut' | 'info' | 'achtung';
  ansicht: Psd2Ansicht;
}

export interface PaperlessBefehle {
  paperless_ansicht: { args: undefined; antwort: PaperlessAnsicht };
  /** Setzt `paperless.aktiv`, `.adresse`, `.token`, `.abstand_minuten` oder `.melden_nach_tagen`. */
  paperless_einstellung_setzen: { args: { schluessel: string; wert: string }; antwort: PaperlessAnsicht };
  paperless_typ_zuordnen: { args: { typId: number; art: string }; antwort: PaperlessAnsicht };
  paperless_verbindung_pruefen: { args: undefined; antwort: PaperlessMeldung };
  paperless_jetzt_abholen: { args: undefined; antwort: PaperlessMeldung };

  psd2_ansicht: { args: { kontoId: number }; antwort: Psd2Ansicht };
  /** T4: alle Konten mit eingeschaltetem PSD2-Dienst, für die Karte „Umsätze abrufen“. */
  psd2_abruf_konten: { args: undefined; antwort: Psd2AbrufKonto[] };
  psd2_schalten: { args: { kontoId: number; ein: boolean }; antwort: Psd2Ansicht };
  /** Setzt `psd2.adresse`, `.anwendung`, `.schluessel`, `.rueckkehr_adresse` oder `.gueltigkeit_tage`. */
  psd2_einstellung_setzen: { args: { kontoId: number; schluessel: string; wert: string }; antwort: Psd2Ansicht };
  psd2_bank_setzen: { args: { kontoId: number; bank: string; land: string }; antwort: Psd2Ansicht };
  psd2_zustimmung_beginnen: { args: { kontoId: number }; antwort: Psd2Meldung };
  psd2_zustimmung_oeffnen: { args: { kontoId: number }; antwort: null };
  psd2_code_eintragen: { args: { kontoId: number; eingabe: string }; antwort: Psd2Meldung };
  psd2_abrufen: { args: { kontoId: number }; antwort: Psd2Meldung };
}
