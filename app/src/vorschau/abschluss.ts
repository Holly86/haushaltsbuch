// Vorschau-Antworten von P2 für den Browser (ohne Programmkern).
// Daten: vorschauDaten()['<schlüssel>'] – erzeugt in crates/kern/src/vorschau_daten/abschluss.rs.

import type { AbschlussBefehle } from '../vertrag/abschluss';
import type { TeilAntworten } from '../vorschau';

export const antworten: TeilAntworten<AbschlussBefehle> = {};
