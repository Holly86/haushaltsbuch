// Vorschau-Antworten von S1 für den Browser (ohne Programmkern).
// Daten: vorschauDaten()['<schlüssel>'] – erzeugt in crates/kern/src/vorschau_daten/steuermappe.rs.

import type { SteuermappeBefehle } from '../vertrag/steuermappe';
import type { TeilAntworten } from '../vorschau';

export const antworten: TeilAntworten<SteuermappeBefehle> = {};
