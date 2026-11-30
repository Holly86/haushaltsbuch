// Vorschau-Antworten von AP1 für den Browser (ohne Programmkern).
// Daten: vorschauDaten()['<schlüssel>'] – erzeugt in crates/kern/src/vorschau_daten/import.rs.

import type { ImportBefehle } from '../vertrag/import';
import type { TeilAntworten } from '../vorschau';

export const antworten: TeilAntworten<ImportBefehle> = {};
