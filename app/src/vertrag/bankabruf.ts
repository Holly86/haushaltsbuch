// Vertrag von S3 · Bankabruf (FinTS) (docs/PLAN-SCHRITT-3.md). Gegenstück: app/src-tauri/src/befehle/bankabruf.rs.
// Muster je Befehl:  befehl_name: { args: { feld: Typ } | undefined; antwort: Typ };
// Beträge immer als BetragAnzeige (aus '../vertrag'), nie als Kommazahl.
// Nur lesend: Es gibt keinen Befehl, der bei der Bank etwas auslöst außer Kontostand und Umsätze abzurufen.

import type { BetragAnzeige, Kennzahl } from '../vertrag';

/** Felder des Bankzugangs, alles als Text wie im Formular. */
export interface BankzugangEingabe {
  blz: string;
  adresse: string;
  benutzerkennung: string;
  /** Code des TAN-Verfahrens aus der Liste der Bank; leer = noch nicht gewählt. */
  tan_verfahren: string;
  tan_medium: string;
  /** IBAN aus der Kontenliste der Bank; leer = IBAN des Kontos. */
  bank_iban: string;
}

export interface BankAuswahl {
  wert: string;
  text: string;
  /** Nur bei TAN-Verfahren: Die Bank will den Namen des TAN-Geräts wissen. */
  medium_noetig: boolean;
}

/** Abschnitt „Bankzugang“ im Seitenpanel eines Kontos. */
export interface BankzugangAnsicht {
  konto_id: number;
  eingerichtet: boolean;
  eingabe: BankzugangEingabe;
  /** TAN-Verfahren der Bank; leer, solange die Verbindung nicht geprüft ist. */
  verfahren: BankAuswahl[];
  bank_konten: BankAuswahl[];
  /** Nur ob eine Produktnummer eingetragen ist – der Wert kommt nie in die Oberfläche. */
  produktnummer_eingetragen: boolean;
  produktnummer_erklaerung: string;
  stand: string;
  zuletzt: string;
  hinweis: string;
  nur_lesen: boolean;
}

/** Kontostand laut Bank neben dem Stand im Haushaltsbuch am selben Tag. */
export interface BankVergleich {
  /** z. B. „Bank meldet am 27.11.2026“ */
  bank_text: string;
  bank: BetragAnzeige;
  /** Für data-kennzahl, z. B. „bank_saldo:3“. */
  bank_schluessel: string;
  /** Kontostand im Haushaltsbuch am selben Tag (Schlüssel und Rechenweg aus dem Kern). */
  buch: Kennzahl;
  stimmt: boolean;
  /** „stimmt überein“ oder „Unterschied −12,50 €“ */
  urteil: string;
  /** Fertiger Satz: „Bank meldet am 27.11.2026 1.234,56 €, im Haushaltsbuch 1.234,56 €.“ */
  satz: string;
}

export interface AbrufKonto {
  konto_id: number;
  name: string;
  unter: string;
  zuletzt: string;
  vergleich: BankVergleich | null;
}

/** Konten derselben Anmeldung: ein Dialog, eine PIN. */
export interface AbrufGruppe {
  konto_id: number;
  /** z. B. „PIN für Musterbank“ */
  titel: string;
  text: string;
}

/** Karte „Umsätze abrufen“ im Eingang. */
export interface AbrufAnsicht {
  produktnummer_fehlt: boolean;
  /** Erklärung, wenn kein Abruf möglich ist; sonst leer. */
  hinweis: string;
  /** Wohin „→“ springt (Seitenpanel des Kontos unter Einstellungen › Konten und Banken). */
  einrichten_konto_id: number | null;
  konten: AbrufKonto[];
  gruppen: AbrufGruppe[];
  nur_lesen: boolean;
}

export interface KontoBericht {
  konto_id: number;
  name: string;
  text: string;
  neu: number;
  schon_vorhanden: number;
}

export interface AbrufBericht {
  erfolg: boolean;
  /** Fertiger Satz. */
  text: string;
  konten: KontoBericht[];
}

/** Bild für den TAN-Dialog. Der Medientyp ist im Kern geprüft: nur PNG, JPEG oder GIF. */
export interface TanBild {
  medientyp: 'image/png' | 'image/jpeg' | 'image/gif';
  base64: string;
}

/** Was nach einem Schritt zu zeigen ist: Rückfrage der Bank (mittig) oder das Ergebnis. */
export type AbrufSchritt =
  | {
      art: 'tan';
      /** z. B. „TAN für Musterbank“ oder „Freigabe für Musterbank“ */
      titel: string;
      verfahren: string;
      /** Text der Bank. */
      text: string;
      /** Freigabe in der App: kein Eingabefeld, die Oberfläche fragt nach `abstand_ms` erneut. */
      entkoppelt: boolean;
      abstand_ms: number;
      /** T4: Grafik der Bank für die TAN-App (photoTAN, QR-Code), im Kern geprüft; sonst null. */
      bild: TanBild | null;
      /** T4: Satz, wenn die Bank etwas schickt, das das Programm nicht zeigt (Flickercode). */
      hinweis: string | null;
    }
  | { art: 'fertig'; bericht: AbrufBericht };

export interface BankzugangGespeichert {
  text: string;
  ansicht: BankzugangAnsicht;
}

export interface BankabrufBefehle {
  bankabruf_ansicht: { args: undefined; antwort: AbrufAnsicht };
  bankzugang_ansicht: { args: { kontoId: number }; antwort: BankzugangAnsicht };
  bankzugang_speichern: { args: { kontoId: number; zugang: BankzugangEingabe }; antwort: BankzugangGespeichert };
  bankzugang_entfernen: { args: { kontoId: number }; antwort: BankzugangGespeichert };
  /** Leer löscht die Nummer. */
  bankabruf_produktnummer_setzen: { args: { kontoId: number; wert: string }; antwort: BankzugangGespeichert };
  /** Startet Abruf (oder nur „Verbindung prüfen“) für alle Konten der Anmeldung dieses Kontos. */
  bankabruf_starten: { args: { kontoId: number; pin: string; nurPruefen: boolean }; antwort: AbrufSchritt };
  bankabruf_tan: { args: { tan: string }; antwort: AbrufSchritt };
  /** Bei Freigabe in der App: nachfragen. */
  bankabruf_weiter: { args: undefined; antwort: AbrufSchritt };
  bankabruf_abbrechen: { args: undefined; antwort: null };
}
