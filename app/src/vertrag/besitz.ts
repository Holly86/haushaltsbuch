// Vertrag von P4 (docs/PLAN-SCHRITT-2.md). Gegenstück: app/src-tauri/src/befehle/besitz.rs.
// Muster je Befehl:  befehl_name: { args: { feld: Typ } | undefined; antwort: Typ };
// Beträge immer als BetragAnzeige (aus '../vertrag'), nie als Kommazahl.

import type { BetragAnzeige, Kennzahl } from '../vertrag';
import type { Schreiben } from './schreiben';

export type BesitzTon = 'gut' | 'achtung' | 'info' | 'neutral';

export interface BesitzPille {
  text: string;
  ton: BesitzTon;
}

/** Eine Auswahl: Wert für den Kern, Text für Menschen. */
export interface BesitzWahl {
  wert: string;
  text: string;
}

export interface BesitzAngabe {
  name: string;
  wert: string;
}

// ── Gegenstände ──

export interface GegenstandZeile {
  id: number;
  name: string;
  /** „Möbelhaus Nordwerk · privat · Serien-Nr.“ */
  unter: string;
  gekauft: string;
  preis: BetragAnzeige | null;
  /** Nächste Frist, z. B. „Rückgabe bis 04.12. · noch 4 Tage“. */
  frist: BesitzPille;
}

export interface BesitzAnsicht {
  nur_lesen: boolean;
  gegenstaende: GegenstandZeile[];
  fuss: string;
  leer: string;
}

export interface FristZeile {
  art: string;
  titel: string;
  /** „04.12.2026“ oder „–“ */
  datum: string;
  pille: BesitzPille;
  /** „Wie gerechnet?“ in fertigen Sätzen. */
  rechenweg: string[];
}

export interface PositionZeile {
  text: string;
  betrag: BetragAnzeige;
}

export interface BelegKnopf {
  dokument_id: number;
  /** „Kassenbon (PDF)“ */
  text: string;
}

export interface ZahlungAnzeige {
  text: string;
  ton: BesitzTon;
  umsatz_id: number | null;
  /** „Zahlung 20.11.“ */
  sprung_text: string | null;
  /** Passende Buchungen, solange die Zahlung fehlt. Wert: „umsatz:<id>“. */
  vorschlaege: BesitzWahl[];
  /** Bar bezahlt, ohne Zahlung, Verknüpfung lösen. */
  weitere: BesitzWahl[];
}

export interface RueckgabeAnzeige {
  text: string;
  /** Werte: vorgemerkt, behalten, zurueckgegeben, offen. */
  knoepfe: BesitzWahl[];
}

/** Eingabe für „Gegenstand erfassen“ und „Ändern“. Alles als Text, wie getippt; der Kern prüft. */
export interface GegenstandEingabe {
  id: number | null;
  name: string;
  haendler: string;
  kaufdatum: string;
  lieferdatum: string;
  /** „899,00“; leer = unbekannt. */
  preis: string;
  online: boolean;
  betrieb: boolean;
  seriennummer: string;
  /** Herstellergarantie in Monaten; leer = keine. */
  garantie_monate: string;
  notiz: string;
}

export interface GegenstandDetails {
  id: number;
  name: string;
  angaben: BesitzAngabe[];
  fristen: FristZeile[];
  fristen_hinweis: string;
  positionen: PositionZeile[];
  belege: BelegKnopf[];
  zahlung: ZahlungAnzeige;
  rueckgabe: RueckgabeAnzeige | null;
  eingabe: GegenstandEingabe;
  nur_lesen: boolean;
}

// ── Belege ──

export interface BelegAnfrage {
  /** Dokumentart oder leer. */
  art: string;
  /** „2026“ oder leer. */
  jahr: string;
  /** Volltext über Dateiname und gelesenen Text. */
  text: string;
}

export interface BelegZeile {
  id: number;
  titel: string;
  unter: string;
  art: BesitzPille;
  gegenstand: string | null;
  gegenstand_id: number | null;
  fundstelle: string | null;
}

export interface BelegeAnsicht {
  arten: BesitzWahl[];
  jahre: BesitzWahl[];
  belege: BelegZeile[];
  zusammenfassung: string;
  leer: string;
}

export interface BelegDetails {
  id: number;
  titel: string;
  angaben: BesitzAngabe[];
  text: string;
  gegenstand_id: number | null;
  gegenstand: string | null;
  /** Gegenstände zum Zuordnen; Wert = Kennung. */
  zuordnen: BesitzWahl[];
  nur_lesen: boolean;
}

// ── Energie ──

export interface AblesungZeile {
  id: number;
  datum: string;
  stand: string;
  /** „+ 630 kWh in 58 Tagen“ */
  verbrauch: string;
}

export interface ZaehlerEingabe {
  id: number | null;
  /** strom, gas, wasser */
  art: string;
  name: string;
  nummer: string;
  einheit: string;
  anbieter: string;
  abrechnung_von: string;
  abrechnung_bis: string;
}

export interface TarifEingabe {
  zaehler_id: number;
  gueltig_ab: string;
  /** Cent je Einheit, z. B. „32,45“. */
  arbeitspreis: string;
  /** Euro, z. B. „13,50“. */
  grundpreis: string;
  /** monat oder jahr */
  grundpreis_je: string;
  /** Monatlicher Abschlag in Euro. */
  abschlag: string;
}

export interface ZaehlerKarte {
  id: number;
  titel: string;
  unter: string;
  einheit: string;
  tarif: string;
  zeitraum: string;
  /** Voraussichtliche Nachzahlung (negativ) oder Erstattung – mit Rechenweg. */
  hochrechnung: Kennzahl | null;
  /** Warum es noch keine Hochrechnung gibt. */
  hinweis: string | null;
  annahmen: string[];
  verbrauch: BesitzAngabe[];
  bewertung: BesitzPille | null;
  ablesungen: AblesungZeile[];
  eingabe: ZaehlerEingabe;
  tarif_eingabe: TarifEingabe;
}

export interface EnergieAnsicht {
  nur_lesen: boolean;
  zaehler: ZaehlerKarte[];
  arten: BesitzWahl[];
  leer: string;
  grenze: string;
}

// ── Suche ──

export interface SuchTreffer {
  titel: string;
  unter: string;
  betrag: BetragAnzeige | null;
  /** Ziel für springen(): Seite, Reiter, Eintrag. */
  seite: string;
  reiter: string | null;
  id: number | null;
}

export interface SuchGruppe {
  titel: string;
  treffer: SuchTreffer[];
  /** „und 23 weitere – Suche genauer fassen“ */
  weitere: string | null;
}

export interface SuchErgebnis {
  gruppen: SuchGruppe[];
  leer: string | null;
}

export interface BesitzBefehle {
  besitz_ansicht: { args: undefined; antwort: BesitzAnsicht };
  besitz_gegenstand: { args: { id: number }; antwort: GegenstandDetails };
  /** Anlegen (id null) oder ändern. Antwort: Kennung. */
  besitz_gegenstand_speichern: { args: { eingabe: GegenstandEingabe }; antwort: number };
  besitz_gegenstand_entfernen: { args: { id: number }; antwort: null };
  /** wahl: „umsatz:<id>“, „bar“, „keine“ oder „wartet“. */
  besitz_zahlung: { args: { kaufId: number; wahl: string }; antwort: null };
  /** wahl: vorgemerkt, behalten, zurueckgegeben, offen. */
  besitz_rueckgabe: { args: { kaufId: number; wahl: string }; antwort: null };
  /** Entwurf an den Händler; wird nie verschickt. */
  besitz_maengel_schreiben: { args: { kaufId: number; beschreibung: string }; antwort: Schreiben };
  besitz_belege: { args: { anfrage: BelegAnfrage }; antwort: BelegeAnsicht };
  besitz_beleg: { args: { id: number }; antwort: BelegDetails };
  besitz_beleg_zuordnen: { args: { dokumentId: number; kaufId: number }; antwort: null };
  energie_ansicht: { args: undefined; antwort: EnergieAnsicht };
  energie_zaehler_speichern: { args: { eingabe: ZaehlerEingabe }; antwort: number };
  energie_tarif_speichern: { args: { eingabe: TarifEingabe }; antwort: null };
  energie_ablesung_erfassen: { args: { zaehlerId: number; datum: string; stand: string }; antwort: null };
  energie_ablesung_entfernen: { args: { id: number }; antwort: null };
  /** Suche über alles (Strg K). */
  suchen: { args: { text: string }; antwort: SuchErgebnis };
}
