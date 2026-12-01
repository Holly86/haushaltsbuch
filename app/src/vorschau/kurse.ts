// Vorschau-Antworten von T4 für den Browser (ohne Programmkern).
// Daten: vorschauDaten()['<schlüssel>'] – erzeugt in crates/kern/src/vorschau_daten/kurse.rs.

import type { KurseBefehle } from '../vertrag/kurse';
import type { TeilAntworten } from '../vorschau';

export const antworten: TeilAntworten<KurseBefehle> = {};
