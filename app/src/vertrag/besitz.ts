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
  /** Tag dieser Frist als „2026-12-04“, nur zum Sortieren; null ohne offene Frist. */
  frist_bis: string | null;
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
  /** Foto als Beleg der Ablesung (Kennung des Dokuments) – U2. */
  foto: number | null;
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

// ── U2 Zählerstand per Foto ──

/** Eine Ein-Klick-Antwort auf die Rückfrage zum Zählerfoto (Zähler wählen, Stand wählen, selbst eintragen). */
export interface FotoAntwort {
  kennung: string;
  text: string;
}

export interface FotoRueckfrage {
  aufgabe_id: number;
  /** Fertiger Fragetext aus dem Kern. */
  frage: string;
  antworten: FotoAntwort[];
}

/** Was aus einem Zählerfoto geworden ist. */
export interface FotoErgebnis {
  dokument_id: number;
  zaehler_id: number | null;
  /** Fertiger Satz. */
  satz: string;
  /** gut = eingetragen, achtung = Rückfrage, info = sonst. */
  ton: BesitzTon;
  /** Die Datei war schon im Eingang. */
  schon_da: boolean;
  rueckfrage: FotoRueckfrage | null;
  /** Stand von Hand eintragen anbieten (das Foto wird Beleg). */
  selbst_eintragen: boolean;
  /** Vorbelegung für den Tag: Aufnahme- oder Eingangstag. */
  tag: string;
}

/** Das Foto einer Ablesung im Panel. */
export interface FotoAnsicht {
  dokument_id: number;
  titel: string;
  angaben: BesitzAngabe[];
  /** data-URL (JPEG/PNG) oder null. */
  bild: string | null;
  /** Warum kein Bild gezeigt wird. */
  hinweis: string | null;
  satz: string;
  /** Von der Texterkennung gelesener Text. */
  text: string;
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
  /** U2: Dateiauswahl beim Zähler, dann über den Eingang. null = abgebrochen. */
  energie_foto_waehlen: { args: { zaehlerId: number }; antwort: FotoErgebnis | null };
  energie_foto_antworten: { args: { aufgabeId: number; antwort: string }; antwort: FotoErgebnis };
  /** Stand von Hand, das Foto wird Beleg der Ablesung. */
  energie_foto_eintragen: {
    args: { dokumentId: number; zaehlerId: number; datum: string; stand: string };
    antwort: FotoErgebnis;
  };
  energie_foto: { args: { dokumentId: number }; antwort: FotoAnsicht };
  /** Suche über alles (Strg K). */
  suchen: { args: { text: string }; antwort: SuchErgebnis };
}
