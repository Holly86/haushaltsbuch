// Vorschau-Antworten von AP4 für den Browser (ohne Programmkern).
// Daten: vorschauDaten()['<schlüssel>'] – erzeugt in crates/kern/src/vorschau_daten/aufgaben.rs.

import type { AufgabenBefehle } from '../vertrag/aufgaben';
import type { TeilAntworten } from '../vorschau';

export const antworten: TeilAntworten<AufgabenBefehle> = {};
