// Vorschau-Antworten von S5 für den Browser (ohne Programmkern).
// Daten: vorschauDaten()['nebenkosten'] – erzeugt in crates/kern/src/vorschau_daten/nebenkosten.rs.
// Ändern wird hier nur nachgespielt: Es wird nichts gespeichert, die Ansichten bleiben wie im Kern erzeugt.

import type { Schreiben } from '../vertrag/schreiben';
import type { NebenkostenBefehle, NkDetails, NkUebersicht } from '../vertrag/nebenkosten';
import { fehler, vorschauOffen, type TeilAntworten } from '../vorschau';

interface NebenkostenDaten {
  uebersicht: NkUebersicht;
  details: Record<string, NkDetails>;
  widerspruch: Record<string, Schreiben>;
}

async function daten(aendern = false): Promise<{ d: NebenkostenDaten; nurLesen: boolean }> {
  const { daten, zustand } = await vorschauOffen(aendern);
  return { d: structuredClone(daten['nebenkosten'] as NebenkostenDaten), nurLesen: zustand.nur_lesen };
}

function eintrag<T>(alle: Record<string, T>, id: number): T {
  const wert = alle[String(id)];
  if (!wert) throw fehler('ungueltig', 'Diese Abrechnung gibt es nicht mehr.');
  return wert;
}

async function nurNachspielen(): Promise<null> {
  await vorschauOffen(true);
  return null;
}

export const antworten: TeilAntworten<NebenkostenBefehle> = {
  async nebenkosten_ansicht() {
    const { d, nurLesen } = await daten();
    return { ...d.uebersicht, nur_lesen: nurLesen };
  },

  async nebenkosten_details({ id }) {
    const { d, nurLesen } = await daten();
    return { ...eintrag(d.details, id), nur_lesen: nurLesen };
  },

  async nebenkosten_speichern({ eingabe }) {
    await vorschauOffen(true);
    if (eingabe.vermieter.trim() === '') {
      throw fehler('ungueltig', 'Bitte angeben, wer abrechnet (Vermieter oder Hausverwaltung).');
    }
    return eingabe.id ?? 0;
  },

  nebenkosten_entfernen: nurNachspielen,
  nebenkosten_posten_art: nurNachspielen,
  nebenkosten_einwand: nurNachspielen,

  async nebenkosten_widerspruch({ id }) {
    const { d } = await daten();
    return eintrag(d.widerspruch, id);
  },

  async nebenkosten_einstellung_setzen({ schluessel, wert }) {
    const { d } = await daten(true);
    if (schluessel === 'nebenkosten.vergleichswerte' && !/^\s*[a-z_]+\s*=\s*\d+\s*(;\s*[a-z_]+\s*=\s*\d+\s*)*;?\s*$/.test(wert)) {
      throw fehler('ungueltig', 'Bitte je Kostenart „kennung=Cent“ schreiben, getrennt mit Semikolon, z. B. „grundsteuer=18; wasser=29“.');
    }
    return d.uebersicht;
  },
};
