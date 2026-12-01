// Vorschau-Antworten von S2 für den Browser (ohne Programmkern).
// Daten: vorschauDaten()['<schlüssel>'] – erzeugt in crates/kern/src/vorschau_daten/betrieb.rs.

import type { BetriebBefehle } from '../vertrag/betrieb';
import type { TeilAntworten } from '../vorschau';

export const antworten: TeilAntworten<BetriebBefehle> = {};
