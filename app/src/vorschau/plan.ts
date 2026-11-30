// Vorschau-Antworten von AP5 für den Browser (ohne Programmkern).
// Daten: vorschauDaten()['<schlüssel>'] – erzeugt in crates/kern/src/vorschau_daten/plan.rs.
// Die Vorschau zeigt den Beispielhaushalt. Ändern wird nur nachgespielt: Gespeichert und neu
// gerechnet wird nichts, weil nur der Kern rechnet.

import type { LiquiditaetAnsicht, Monatsblatt, PlanBefehle, PlanBuchungen, PostenAngaben } from '../vertrag/plan';
import { fehler, vorschauOffen, type TeilAntworten } from '../vorschau';

interface PlanDaten {
  aktuell: string;
  blaetter: Record<string, Monatsblatt>;
  buchungen: Record<string, PlanBuchungen>;
  posten: Record<string, PostenAngaben>;
}

async function plan(aendern = false): Promise<PlanDaten> {
  const { daten } = await vorschauOffen(aendern);
  return daten['plan'] as PlanDaten;
}

function gefunden<T>(wert: T | undefined, was: string): T {
  if (wert === undefined) {
    throw fehler('ungueltig', `Die Vorschau hat ${was} nur für die Monate rund um heute.`);
  }
  return wert;
}

async function nurNachgespielt(): Promise<null> {
  await vorschauOffen(true);
  return null;
}

export const antworten: TeilAntworten<PlanBefehle> = {
  async plan_monatsblatt(args) {
    const daten = await plan();
    return gefunden(daten.blaetter[args.monat ?? daten.aktuell], 'das Monatsblatt');
  },

  async plan_posten(args) {
    const daten = await plan();
    return gefunden(daten.posten[`${args.id}:${args.monat}`], 'diesen Planposten');
  },

  async plan_posten_speichern(args) {
    await vorschauOffen(true);
    if (args.posten.name.trim() === '') {
      throw fehler('ungueltig', 'Der Planposten braucht einen Namen.');
    }
    return args.posten.id ?? 0;
  },

  plan_posten_loeschen: nurNachgespielt,

  async plan_betrag_frage(args) {
    const daten = await plan(true);
    const blatt = gefunden(daten.blaetter[args.monat], 'das Monatsblatt');
    const zeile = blatt.gruppen.flatMap((g) => g.zeilen).find((z) => z.posten_id === args.id);
    if (!/^\s*\d[\d.]*(,\d{1,2})?\s*€?\s*$/.test(args.betrag)) {
      throw fehler('ungueltig', `„${args.betrag}“ ist kein gültiger Betrag. Erwartet wird zum Beispiel 1.234,56`);
    }
    return {
      text: `${zeile?.name ?? 'Planposten'}: Planbetrag von ${zeile?.plan.text ?? ''} auf „${args.betrag.trim()}“ ändern:`,
      nur_monat: `Nur im ${blatt.monat_name}`,
      dauerhaft: `Ab ${blatt.monat_name} dauerhaft`,
      unveraendert: zeile?.plan_eingabe === args.betrag.trim(),
    };
  },

  plan_betrag_aendern: nurNachgespielt,
  plan_ausnahme_setzen: nurNachgespielt,
  plan_ausnahme_entfernen: nurNachgespielt,
  plan_ausnahme_uebernehmen: nurNachgespielt,

  async plan_buchungen(args) {
    const daten = await plan();
    return gefunden(daten.buchungen[`${args.id}:${args.monat}`], 'die Buchungen dieser Zeile');
  },

  plan_zuordnen: nurNachgespielt,
  plan_loesen: nurNachgespielt,

  async vorschau_ansicht() {
    const { daten } = await vorschauOffen();
    return daten['vorschau_ansicht'] as LiquiditaetAnsicht;
  },

  plan_engpass_beantworten: nurNachgespielt,
};
