// Vorschau-Antworten von S1 für den Browser (ohne Programmkern).
// Daten: vorschauDaten()['steuermappe'] (je „<person>:<jahr>“) und ['steuermappe_faelle'] (je Id) –
// erzeugt in crates/kern/src/vorschau_daten/steuermappe.rs.
// Ändern wird hier nur nachgespielt: Es wird nichts gespeichert, die Ansichten bleiben wie im Kern erzeugt.

import type { FallDetails, SteuermappeAnsicht, SteuermappeBefehle } from '../vertrag/steuermappe';
import { fehler, vorschauOffen, type TeilAntworten } from '../vorschau';

async function mappen(): Promise<Record<string, SteuermappeAnsicht>> {
  const { daten } = await vorschauOffen();
  return daten['steuermappe'] as Record<string, SteuermappeAnsicht>;
}

async function faelle(): Promise<Record<string, FallDetails>> {
  const { daten } = await vorschauOffen();
  return daten['steuermappe_faelle'] as Record<string, FallDetails>;
}

async function nurNachspielen(): Promise<null> {
  await vorschauOffen(true);
  return null;
}

export const antworten: TeilAntworten<SteuermappeBefehle> = {
  async steuermappe_ansicht({ personId, jahr, fallId }) {
    const { daten, zustand } = await vorschauOffen();
    const alle = await mappen();
    const erste = alle[String(daten['steuermappe_start'])];
    if (!erste) throw fehler('sonstiges', 'Die Beispieldaten der Steuermappe fehlen.');
    let person = personId ?? erste.person_id;
    let j = jahr ?? erste.jahr;
    if (fallId !== null) {
      const fall = (await faelle())[String(fallId)];
      if (fall) {
        person = fall.person_id;
        j = fall.jahr;
      }
    }
    const ansicht = alle[`${person}:${j}`] ?? alle[`${person}:${erste.jahr}`] ?? erste;
    return { ...structuredClone(ansicht), nur_lesen: zustand.nur_lesen };
  },

  async steuermappe_fall({ id }) {
    const { zustand } = await vorschauOffen();
    const fall = (await faelle())[String(id)];
    if (!fall) throw fehler('ungueltig', 'Diesen Fall gibt es nicht mehr.');
    return { ...structuredClone(fall), nur_lesen: zustand.nur_lesen };
  },

  async steuermappe_fall_speichern({ eingabe }) {
    await vorschauOffen(true);
    if (eingabe.jahr.trim() === '' && eingabe.datum.trim() === '') {
      throw fehler('ungueltig', 'Bitte das Jahr oder das Datum angeben.');
    }
    return eingabe.id ?? 0;
  },

  steuermappe_fall_entfernen: nurNachspielen,
  steuermappe_zahlung: nurNachspielen,
  steuermappe_beleg: nurNachspielen,

  async steuermappe_uebernehmen() {
    await vorschauOffen(true);
    return 0;
  },

  steuermappe_nicht_steuerlich: nurNachspielen,
};
