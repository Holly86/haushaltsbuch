// Vorschau-Antworten von S3 für den Browser (ohne Programmkern).
// Daten: vorschauDaten()['<schlüssel>'] – erzeugt in crates/kern/src/vorschau_daten/bankabruf.rs.

import type { BankabrufBefehle } from '../vertrag/bankabruf';
import type { TeilAntworten } from '../vorschau';

export const antworten: TeilAntworten<BankabrufBefehle> = {};
