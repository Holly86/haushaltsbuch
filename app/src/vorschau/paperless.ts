// Vorschau-Antworten von S4 für den Browser (ohne Programmkern).
// Daten: vorschauDaten()['<schlüssel>'] – erzeugt in crates/kern/src/vorschau_daten/paperless.rs.

import type { PaperlessBefehle } from '../vertrag/paperless';
import type { TeilAntworten } from '../vorschau';

export const antworten: TeilAntworten<PaperlessBefehle> = {};
