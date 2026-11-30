// Vorschau-Antworten von P5 für den Browser (ohne Programmkern).
// Daten: vorschauDaten()['<schlüssel>'] – erzeugt in crates/kern/src/vorschau_daten/ki.rs.

import type { KiBefehle } from '../vertrag/ki';
import type { TeilAntworten } from '../vorschau';

export const antworten: TeilAntworten<KiBefehle> = {};
