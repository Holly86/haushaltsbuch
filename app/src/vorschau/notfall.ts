// Vorschau-Antworten von T5 für den Browser (ohne Programmkern).
// Daten: vorschauDaten()['<schlüssel>'] – erzeugt in crates/kern/src/vorschau_daten/notfall.rs.

import type { NotfallBefehle } from '../vertrag/notfall';
import type { TeilAntworten } from '../vorschau';

export const antworten: TeilAntworten<NotfallBefehle> = {};
