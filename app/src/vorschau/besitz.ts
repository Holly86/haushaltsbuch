// Vorschau-Antworten von P4 für den Browser (ohne Programmkern).
// Daten: vorschauDaten()['<schlüssel>'] – erzeugt in crates/kern/src/vorschau_daten/besitz.rs.

import type { BesitzBefehle } from '../vertrag/besitz';
import type { TeilAntworten } from '../vorschau';

export const antworten: TeilAntworten<BesitzBefehle> = {};
