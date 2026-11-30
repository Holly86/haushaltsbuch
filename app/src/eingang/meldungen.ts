// Rückmeldungen nach dem Ablegen von Dateien – ein gemeinsamer Platz für Ziehen (teile/Ablage)
// und „Dateien wählen“ (seiten/Eingang). Angezeigt werden sie in teile/Ablage.

import { useSyncExternalStore } from 'react';
import { datenGeaendert } from '../ansicht';
import { aufrufen, fehlertext } from '../api';
import type { EingangMeldung } from '../vertrag/eingang';

let aktuell: EingangMeldung[] = [];
const horcher = new Set<() => void>();

function setzen(neu: EingangMeldung[]): void {
  aktuell = neu;
  horcher.forEach((melden) => melden());
}

export function meldungenSchliessen(): void {
  setzen([]);
}

/** Die Rückmeldungen des letzten Ablegens (leer, wenn nichts zu zeigen ist). */
export function useMeldungen(): EingangMeldung[] {
  return useSyncExternalStore(
    (melden) => {
      horcher.add(melden);
      return () => horcher.delete(melden);
    },
    () => aktuell,
  );
}

function alsFehler(grund: unknown): EingangMeldung[] {
  return [{ dateiname: '', text: fehlertext(grund), ton: 'achtung', dokument_id: null }];
}

/** Ins Fenster gezogene Dateien an den Kern geben. Danach laden alle Ansichten neu. */
export async function pfadeAufnehmen(pfade: string[]): Promise<void> {
  if (pfade.length === 0) return;
  try {
    setzen(await aufrufen('eingang_pfade_aufnehmen', { pfade }));
  } catch (grund) {
    setzen(alsFehler(grund));
  }
  datenGeaendert();
}

/** Dateidialog öffnen (im Kern) und die gewählten Dateien aufnehmen. */
export async function dateienWaehlen(): Promise<void> {
  try {
    const meldungen = await aufrufen('eingang_dateien_waehlen');
    if (meldungen === null) return; // abgebrochen
    setzen(meldungen);
  } catch (grund) {
    setzen(alsFehler(grund));
  }
  datenGeaendert();
}
