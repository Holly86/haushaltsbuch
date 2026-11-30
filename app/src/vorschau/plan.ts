// Vorschau-Antworten von AP5 für den Browser (ohne Programmkern).
// Daten: vorschauDaten()['<schlüssel>'] – erzeugt in crates/kern/src/vorschau_daten/plan.rs.

import type { PlanBefehle } from '../vertrag/plan';
import type { TeilAntworten } from '../vorschau';

export const antworten: TeilAntworten<PlanBefehle> = {};
