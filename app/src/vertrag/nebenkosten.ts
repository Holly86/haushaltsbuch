// Vertrag von S5 · Nebenkosten und KI-Aktionen (docs/PLAN-SCHRITT-3.md). Gegenstück: app/src-tauri/src/befehle/nebenkosten.rs.
// Muster je Befehl:  befehl_name: { args: { feld: Typ } | undefined; antwort: Typ };
// Beträge immer als BetragAnzeige (aus '../vertrag'), nie als Kommazahl.

import type { BetragAnzeige, Kennzahl } from '../vertrag';
import type { Schreiben } from './schreiben';

export type NkTon = 'gut' | 'achtung' | 'info' | 'neutral';

export interface NkPille {
  text: string;
  ton: NkTon;
}

export interface NkWahl {
  wert: string;
  text: string;
}

/** Ein Posten im Formular. Alle Werte als Text, wie getippt; der Kern liest sie. */
export interface NkPostenEingabe {
  id: number | null;
  bezeichnung: string;
  /** Kennung der Kostenart oder leer. */
  art: string;
  gesamt: string;
  schluessel: string;
  anteil: string;
}

export interface NkAbrechnungEingabe {
  id: number | null;
  vermieter: string;
  vermieter_anschrift: string;
  objekt: string;
  von: string;
  bis: string;
  zugang: string;
  flaeche: string;
  gesamtflaeche: string;
  kosten: string;
  vorauszahlungen: string;
  /** Betrag ohne Vorzeichen; ob Nachzahlung oder Erstattung, sagt `ergebnis_art`. */
  ergebnis: string;
  ergebnis_art: 'nachzahlung' | 'erstattung' | string;
  notiz: string;
  posten: NkPostenEingabe[];
}

export interface NkZeile {
  id: number;
  titel: string;
  unter: string;
  /** „Nachzahlung“, „Erstattung“ oder „Ergebnis fehlt“. */
  ergebnis_titel: string;
  ergebnis: BetragAnzeige | null;
  ergebnis_schluessel: string;
  einwand: BetragAnzeige;
  einwand_schluessel: string;
  pille: NkPille;
}

export interface NkVergleich {
  werte: string;
  quelle: string;
  stand: string;
  abweichung_prozent: string;
  vorlauf_tage: string;
}

export interface NkUebersicht {
  nur_lesen: boolean;
  zeilen: NkZeile[];
  leer: string;
  hinweis: string;
  arten: NkWahl[];
  vergleich: NkVergleich;
  neu: NkAbrechnungEingabe;
}

export interface NkFrist {
  titel: string;
  text: string;
  ton: NkTon;
  rechenweg: string[];
}

export interface NkPostenZeile {
  id: number;
  bezeichnung: string;
  art: string;
  art_titel: string;
  anteil: BetragAnzeige;
  unter: string;
  pille: NkPille;
  nicht_umlagefaehig: BetragAnzeige | null;
  grund: string;
  quelle: string;
  je_qm: string | null;
  auffaellig: boolean;
  /** Vorschlag der KI, noch nicht bestätigt. */
  vorschlag: boolean;
  herkunft: string;
}

export interface NkDetails {
  id: number;
  titel: string;
  nur_lesen: boolean;
  angaben: { name: string; wert: string }[];
  fristen: NkFrist[];
  kennzahlen: Kennzahl[];
  posten: NkPostenZeile[];
  posten_hinweis: string;
  hinweise: string[];
  fehlt: string | null;
  vergleich_text: string;
  einwand_text: string;
  einwand_knoepfe: NkWahl[];
  dokument_id: number | null;
  eingabe: NkAbrechnungEingabe;
  arten: NkWahl[];
}

export interface NebenkostenBefehle {
  nebenkosten_ansicht: { args: undefined; antwort: NkUebersicht };
  nebenkosten_details: { args: { id: number }; antwort: NkDetails };
  /** Neu (ohne id) oder ändern. Antwort: Kennung. */
  nebenkosten_speichern: { args: { eingabe: NkAbrechnungEingabe }; antwort: number };
  nebenkosten_entfernen: { args: { id: number }; antwort: null };
  /** Kostenart eines Postens setzen (auch: Vorschlag der KI bestätigen). */
  nebenkosten_posten_art: { args: { postenId: number; art: string }; antwort: null };
  /** `erhoben`, `verzichtet` oder `offen`. */
  nebenkosten_einwand: { args: { id: number; wert: string }; antwort: null };
  nebenkosten_widerspruch: { args: { id: number }; antwort: Schreiben };
  nebenkosten_einstellung_setzen: { args: { schluessel: string; wert: string }; antwort: NkUebersicht };
}
