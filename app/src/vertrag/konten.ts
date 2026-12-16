// Vertrag von Schritt 10 · C · Stand mit der Banking-App abgleichen (docs/PLAN-SCHRITT-10.md).
// Gegenstück: app/src-tauri/src/befehle/konten.rs, Kern: crates/kern/src/konten/abgleich.rs.
// Beträge immer als BetragAnzeige bzw. Kennzahl (aus '../vertrag'), nie als Kommazahl.

import type { BetragAnzeige, Kennzahl } from '../vertrag';
import type { KontoEingabe, Speicherergebnis } from './aufgaben';

/** Ein Hinweis, woher eine Differenz kommen kann. */
export interface AbgleichKandidat {
  art: 'doppelt' | 'vorgemerkt' | 'luecke';
  text: string;
  /** Erklärt die Differenz auf den Cent. */
  genau: boolean;
}

/** Ein Abgleich, der nicht zum gerechneten Stand passt. */
export interface AbgleichAbweichung {
  /** Kennung des gespeicherten Abgleichs; null, solange er nur geprüft ist. */
  abgleich_id: number | null;
  /** „28.11.2026“ */
  datum: string;
  /** „Gerechnet 1.200,00 €, laut Banking-App 1.150,00 € – es fehlen Umsätze für zusammen −50,00 € oder …“ */
  satz: string;
  gerechnet: Kennzahl;
  laut_bank: Kennzahl;
  /** Stand laut Banking-App minus gerechneter Stand. */
  differenz: Kennzahl;
  /** „Seit dem Kontoauszug bis 31.10.2026: 12 Umsätze bis 28.11.2026.“ */
  zeitraum: string;
  kandidaten: AbgleichKandidat[];
  /** Text, wenn nichts Auffälliges gefunden wurde. */
  nichts_gefunden: string | null;
  /** „Anfangsstand anpassen“ gibt es nur ohne Kontoauszug. */
  anpassen_moeglich: boolean;
  /** Was „Anfangsstand anpassen“ tut – oder warum es nicht geht. */
  anpassen_text: string;
}

export interface AbgleichZeile {
  id: number;
  /** „28.11.2026“ */
  datum: string;
  stand: BetragAnzeige;
  stand_schluessel: string;
  zustand: 'passt' | 'abweichung' | 'auszug_gilt' | 'ueberholt';
  /** „passt“, „weicht um −12,00 € ab“ … */
  zustand_text: string;
  ton: 'gut' | 'achtung' | 'neutral';
  /** Aus diesem Abgleich ist der Anfangsstand zurückgerechnet. */
  anker: boolean;
}

export interface KontoAbgleich {
  konto_id: number;
  name: string;
  /** Konten „von Hand“ brauchen keinen Abgleich. */
  moeglich: boolean;
  /** „Belegt bis 27.11.2026 durch Kontoauszug.“ oder „Noch kein Nachweis.“ */
  belegt_text: string;
  belegt_art: 'kontoauszug' | 'banking_app' | null;
  /** Ein Kontoauszug belegt den Anfangsstand. */
  anfang_belegt: boolean;
  anfang_text: string;
  /** Rechenweg des zurückgerechneten Anfangsstands (sonst null). */
  anfang: Kennzahl | null;
  /** Jüngster zuerst. */
  eintraege: AbgleichZeile[];
  /** Offene Abweichungen (Achtung), jüngste zuerst. */
  abweichungen: AbgleichAbweichung[];
}

export interface AbgleichAnsicht {
  nur_lesen: boolean;
  /** Vorbelegung für das Datum: heute, „30.11.2026“. */
  heute: string;
  konten: KontoAbgleich[];
}

/** Felder von „Stand abgleichen“, als Text wie im Formular. */
export interface AbgleichEingabe {
  /** „30.11.2026“ – gelesen wird im Kern. */
  datum: string;
  /** „1.250,00“ */
  stand: string;
}

export interface AbgleichErgebnis {
  gespeichert: boolean;
  /** Fertiger Satz für die Meldung (leer, wenn erst entschieden werden muss). */
  text: string;
  /** Gesetzt, wenn der Stand nicht passt und noch entschieden werden muss. */
  abweichung: AbgleichAbweichung | null;
  ansicht: AbgleichAnsicht;
}

export interface KontenBefehle {
  konten_abgleich_ansicht: { args: undefined; antwort: AbgleichAnsicht };
  /**
   * `entscheidung` null prüft: Bei einer Abweichung wird noch nichts gespeichert. „anpassen“ rechnet den
   * Anfangsstand aus diesem Abgleich neu (nur ohne Kontoauszug), „spaeter“ speichert mit der Abweichung.
   */
  konto_abgleichen: {
    args: { konto: number; eingabe: AbgleichEingabe; entscheidung: 'anpassen' | 'spaeter' | null };
    antwort: AbgleichErgebnis;
  };
  /** „Anfangsstand anpassen“ für einen gespeicherten Abgleich mit Abweichung. */
  konto_abgleich_anpassen: { args: { id: number }; antwort: AbgleichErgebnis };
  konto_abgleich_loeschen: { args: { id: number }; antwort: AbgleichErgebnis };
  /** Konto mit „Stand heute laut Bank“ anlegen (statt Anfangsdatum und Anfangssaldo). */
  konto_anlegen_mit_stand: { args: { konto: KontoEingabe; stand: string }; antwort: Speicherergebnis };
}
