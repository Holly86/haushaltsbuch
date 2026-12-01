// Vorschau-Antworten von T1 für den Browser (ohne Programmkern).
// Daten: vorschauDaten()['<schlüssel>'] – erzeugt in crates/kern/src/vorschau_daten/einstellungen.rs.

import type { EinstellungenBefehle } from '../vertrag/einstellungen';
import type { TeilAntworten } from '../vorschau';

export const antworten: TeilAntworten<EinstellungenBefehle> = {};
