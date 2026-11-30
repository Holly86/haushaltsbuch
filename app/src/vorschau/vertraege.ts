// Vorschau-Antworten von P3 für den Browser (ohne Programmkern).
// Daten: vorschauDaten()['<schlüssel>'] – erzeugt in crates/kern/src/vorschau_daten/vertraege.rs.

import type { VertraegeBefehle } from '../vertrag/vertraege';
import type { TeilAntworten } from '../vorschau';

export const antworten: TeilAntworten<VertraegeBefehle> = {};
