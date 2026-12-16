// Schritt 10 · A: Was jede Seite über Hinweise und Module wissen muss – einmal aus dem Kern geholt
// (`oberflaeche_ansicht`) und über einen Kontext verteilt. Die Oberfläche entscheidet nichts
// selbst: welche Hinweise ausgeblendet sind, welcher Modus gilt und welche Unterseiten fehlen,
// sagt der Kern (`kern::hinweise`, `kern::module`).
import { createContext, useCallback, useContext, useMemo, type ReactNode } from 'react';
import { aufrufen, fehlertext } from '../api';
import { useAnsicht } from '../ansicht';
import { teilKennung, type Unterseite } from '../bereiche';
import type { OberflaecheAnsicht } from '../vertrag/einstellungen';
import { melden } from './Meldungen';

interface Wert {
  stand: OberflaecheAnsicht | null;
  /** Soll ein Hinweis mit diesem Schlüssel gezeigt werden? Ohne Stand (lädt noch): ja. */
  hinweisSichtbar: (kennung: string) => boolean;
  /** Bietet der Hinweis „Verstanden“ an? Nicht im Modus „immer“ und nicht ohne geladenen Stand. */
  ausblendbar: boolean;
  /** „Verstanden“: merkt es im Haushalt. */
  verstanden: (kennung: string) => void;
  /** Ist diese Unterseite durch ein ausgeblendetes Modul verborgen? */
  unterseiteAus: (ziel: Unterseite) => boolean;
  /** Ist dieser Abschnitt einer bleibenden Seite verborgen (z. B. „notfall“)? */
  abschnittAus: (kennung: string) => boolean;
  /** Ist dieser Eintrag von „+ Neu“ verborgen? */
  neuAus: (kennung: string) => boolean;
}

const OHNE: Wert = {
  stand: null,
  hinweisSichtbar: () => true,
  ausblendbar: false,
  verstanden: () => undefined,
  unterseiteAus: () => false,
  abschnittAus: () => false,
  neuAus: () => false,
};

const Kontext = createContext<Wert>(OHNE);

/** Schlüssel einer Unterseite, wie der Kern ihn nennt: „seite/teil“ (Teil klein mit Bindestrichen). */
export function unterseiteSchluessel(ziel: Unterseite): string {
  return `${ziel.seite}/${ziel.teil === null ? '' : teilKennung(ziel.teil)}`;
}

export function OberflaecheBereit({ children }: { children: ReactNode }) {
  const { daten, setzen } = useAnsicht('oberflaeche_ansicht');

  const verstanden = useCallback(
    (kennung: string) => {
      aufrufen('hinweis_verstanden', { kennung })
        .then(setzen)
        .catch((grund: unknown) => melden(fehlertext(grund), 'fehler'));
    },
    [setzen],
  );

  const wert = useMemo<Wert>(() => {
    if (!daten) return { ...OHNE, verstanden };
    const h = daten.hinweise;
    const weg = new Set(h.verstanden);
    const unterseiten = new Set(daten.module.unterseiten_aus);
    return {
      stand: daten,
      hinweisSichtbar: (kennung) => (h.modus === 'immer' ? true : h.modus === 'nie' ? false : !weg.has(kennung)),
      ausblendbar: h.modus !== 'immer',
      verstanden,
      unterseiteAus: (ziel) => unterseiten.has(unterseiteSchluessel(ziel)),
      abschnittAus: (kennung) => daten.module.abschnitte_aus.includes(kennung),
      neuAus: (kennung) => daten.module.neu_aus.includes(kennung),
    };
  }, [daten, verstanden]);

  return <Kontext.Provider value={wert}>{children}</Kontext.Provider>;
}

export function useOberflaeche(): Wert {
  return useContext(Kontext);
}
