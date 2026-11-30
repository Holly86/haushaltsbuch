// Vorschau-Antwort für „Schreiben speichern“ (ohne Programmkern).
import type { SchreibenBefehle } from '../vertrag/schreiben';
import type { TeilAntworten } from '../vorschau';

export const antworten: TeilAntworten<SchreibenBefehle> = {
  async schreiben_speichern({ dateiname }) {
    return `Vorschau: „${dateiname}“ würde jetzt gespeichert.`;
  },
};
