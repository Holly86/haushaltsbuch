// Vorschau-Antworten von S5 für den Browser (ohne Programmkern).
// Daten: vorschauDaten()['<schlüssel>'] – erzeugt in crates/kern/src/vorschau_daten/nebenkosten.rs.

import type { NebenkostenBefehle } from '../vertrag/nebenkosten';
import type { TeilAntworten } from '../vorschau';

export const antworten: TeilAntworten<NebenkostenBefehle> = {};
