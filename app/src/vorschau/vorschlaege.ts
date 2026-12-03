// Vorschau-Antworten von R3 · Vorschläge aus Buchungen (ohne Programmkern).
// Daten: crates/kern/src/vorschau_daten/vorschlaege.rs. Angelegt wird in der Vorschau nichts;
// „angenommen“ nimmt den Vorschlag nur aus der Liste „Zu erledigen“ (wie eine Antwort).

import type { Folgefrage, VorschlaegeAnsicht, VorschlaegeBefehle, Vorlage } from '../vertrag/vorschlaege';
import { antworten as aufgabenAntworten } from './aufgaben';
import { fehler, vorschauOffen, type TeilAntworten } from '../vorschau';

async function daten() {
  const { daten: alle } = await vorschauOffen();
  return {
    ansichten: alle['vorschlaege_ansichten'] as Record<string, VorschlaegeAnsicht>,
    vorlagen: alle['vorschlaege_vorlagen'] as Record<string, Vorlage>,
    folgefragen: alle['vorschlaege_folgefragen'] as Record<string, Folgefrage>,
  };
}

/** Aufgaben, die in dieser Sitzung schon beantwortet oder angenommen sind. */
const erledigt = new Set<number>();

export const antworten: TeilAntworten<VorschlaegeBefehle> = {
  async vorschlaege_ansicht({ art }) {
    const ansicht = structuredClone((await daten()).ansichten[art]);
    if (!ansicht) throw fehler('ungueltig', 'Die Vorschau kennt diese Vorschläge nicht.');
    const offen = new Set((await aufgabenAntworten.zu_erledigen_ansicht(undefined)).aufgaben.map((a) => a.id));
    ansicht.aufgaben = ansicht.aufgaben.filter((a) => offen.has(a.id) && !erledigt.has(a.id));
    return ansicht;
  },

  async vorschlag_vorlage({ aufgabeId, art }) {
    const vorlage = (await daten()).vorlagen[`${aufgabeId}:${art}`];
    if (!vorlage || erledigt.has(aufgabeId)) throw fehler('ungueltig', 'Dieser Vorschlag ist schon erledigt.');
    return structuredClone(vorlage);
  },

  async vorschlag_angenommen({ aufgabeId }) {
    await vorschauOffen(true);
    erledigt.add(aufgabeId);
    try {
      const offen = await aufgabenAntworten.zu_erledigen_ansicht(undefined);
      const aufgabe = offen.aufgaben.find((a) => a.id === aufgabeId);
      const antwort = aufgabe?.antworten.find((a) => a.kennung.startsWith('formular:'));
      if (aufgabe && antwort) await aufgabenAntworten.aufgabe_beantworten({ id: aufgabeId, antwort: antwort.kennung });
    } catch {
      // schon aus der Liste
    }
    return 'Vorschau: Hier würde jetzt angelegt. Es wurde nichts gespeichert.';
  },

  async vorschlag_umbuchung_planen({ eingabe }) {
    await vorschauOffen(true);
    if (!eingabe.name.trim()) throw fehler('ungueltig', 'Bitte einen Namen eingeben.');
    if (eingabe.an_konto_id === eingabe.von_konto_id) {
      throw fehler('ungueltig', 'Eine Umbuchung verbindet zwei verschiedene Konten.');
    }
    erledigt.add(eingabe.aufgabe_id);
    try {
      await aufgabenAntworten.aufgabe_beantworten({ id: eingabe.aufgabe_id, antwort: 'formular:umbuchung' });
    } catch {
      // schon aus der Liste
    }
    return { planposten_id: 0, satz: 'Vorschau: Hier würde die regelmäßige Umbuchung jetzt geplant. Es wurde nichts gespeichert.' };
  },

  async vorschlag_zur_buchung({ umsatzId }) {
    const f = (await daten()).folgefragen[String(umsatzId)];
    return f && !erledigt.has(f.aufgabe_id) ? structuredClone(f) : null;
  },
};
