// Vorschau-Antworten von AP3 für den Browser (ohne Programmkern).
// Daten: vorschauDaten()['<schlüssel>'] – erzeugt in crates/kern/src/vorschau_daten/buchungen.rs.

import type { BuchungenBefehle } from '../vertrag/buchungen';
import type { TeilAntworten } from '../vorschau';

export const antworten: TeilAntworten<BuchungenBefehle> = {};
