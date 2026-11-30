// Vorschau-Antworten von AP2 für den Browser (ohne Programmkern).
// Daten: vorschauDaten()['<schlüssel>'] – erzeugt in crates/kern/src/vorschau_daten/eingang.rs.

import type { EingangBefehle } from '../vertrag/eingang';
import type { TeilAntworten } from '../vorschau';

export const antworten: TeilAntworten<EingangBefehle> = {};
