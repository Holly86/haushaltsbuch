// Vorschau-Antworten von T5 für den Browser (ohne Programmkern).
// Daten: vorschauDaten()['notfall'] – erzeugt in crates/kern/src/vorschau_daten/notfall.rs.
// Speichern wird nur nachgespielt: Es entsteht keine Datei. Die fertige Ansichtsfassung des
// Beispielhaushalts liegt unter 'notfall_beispiel_html' (für die Oberflächentests).

import type { NotfallAnsicht, NotfallBefehle } from '../vertrag/notfall';
import { fehler, vorschauOffen, type TeilAntworten } from '../vorschau';

/** Passphrase des Beispielhaushalts (wie beim Entsperren der Vorschau). */
const BEISPIEL_PASSPHRASE = 'beispielhaushalt';

let stand: NotfallAnsicht | null = null;

async function ansicht(aendern = false): Promise<NotfallAnsicht> {
  const { daten, zustand } = await vorschauOffen(aendern);
  stand ??= daten['notfall'] as NotfallAnsicht;
  return { ...stand, nur_lesen: zustand.nur_lesen };
}

export const antworten: TeilAntworten<NotfallBefehle> = {
  async notfall_ansicht() {
    return ansicht();
  },

  async notfall_mit_sicherung_setzen(args) {
    const jetzt = await ansicht(true);
    stand = { ...jetzt, mit_sicherung: args.an };
    return { ...stand };
  },

  async notfall_speichern(args) {
    await vorschauOffen();
    if (args.passphrase === '') {
      throw fehler('ungueltig', 'Bitte die Passphrase eingeben.');
    }
    if (args.passphrase !== BEISPIEL_PASSPHRASE) {
      throw fehler('falsche_passphrase', 'Die Passphrase stimmt nicht.');
    }
    return 'Vorschau: Hier würde jetzt die Ansichtsfassung gespeichert. Es wurde nichts geschrieben.';
  },
};
