// Vorschau-Antworten von R2 · Speicherort für den Browser (ohne Programmkern).
// Die Vorschau kennt keinen Dateidialog von Windows: Ordner wählen, umziehen und eine andere Datei
// öffnen sagen hier ehrlich „nur im Programm“. Die Hinweise zum Ort (OneDrive, Vorschlag beim ersten
// Start) kommen aus crates/kern/src/vorschau_daten/speicherort.rs.

import type { SicherungsAnsicht, Zustand } from '../vertrag';
import type { SpeicherortBefehle } from '../vertrag/speicherort';
import { fehler, vorschauZustand, type TeilAntworten } from '../vorschau';

export const NUR_IM_PROGRAMM =
  'Nur im Programm: Die Vorschau im Browser kann keinen Ordner und keine Datei wählen. Im Programm öffnet sich hier der Dialog von Windows.';

interface OrtDaten {
  onedrive: { speicherort: string; ordner: string; ort_hinweis: string | null };
  vorschlag: {
    speicherort: string;
    ordner: string;
    ort_vorschlag: string | null;
  };
}

/** Stellt den nachgespielten Zustand nach der Adresse ein (`ort=onedrive`, `alte=1`). */
export function ortAusAdresse(
  daten: Record<string, unknown>,
  zustand: Zustand,
  sicherung: SicherungsAnsicht,
  neu: boolean,
): void {
  const adresse = new URLSearchParams(window.location.search);
  const ort = daten['speicherort'] as OrtDaten | undefined;
  if (ort && adresse.get('ort') === 'onedrive') {
    if (neu) {
      zustand.speicherort = ort.vorschlag.speicherort;
      zustand.ordner = ort.vorschlag.ordner;
      zustand.ort_vorschlag = ort.vorschlag.ort_vorschlag;
    } else {
      zustand.speicherort = ort.onedrive.speicherort;
      zustand.ordner = ort.onedrive.ordner;
      zustand.ort_hinweis = ort.onedrive.ort_hinweis;
      sicherung.speicherort = ort.onedrive.speicherort;
      sicherung.ordner = ort.onedrive.ordner;
    }
  }
  if (adresse.get('alte') === '1') {
    // Erfundener früherer Ort neben dem jetzigen.
    zustand.alte_datei = 'C:\\Users\\Beispiel\\OneDrive - Beispiel GmbH\\Dokumente\\Haushaltsbuch\\haushalt.hhb';
  }
}

function nurImProgramm(): never {
  throw fehler('ungueltig', NUR_IM_PROGRAMM);
}

export const antworten: TeilAntworten<SpeicherortBefehle> = {
  async speicherort_ordner_waehlen() {
    await vorschauZustand();
    return nurImProgramm();
  },

  async speicherort_aendern() {
    await vorschauZustand();
    return nurImProgramm();
  },

  async speicherort_alte_datei(args) {
    const { zustand } = await vorschauZustand();
    const alt = zustand.alte_datei;
    if (!alt) throw fehler('ungueltig', 'Es gibt keine alte Datei mehr.');
    zustand.alte_datei = null;
    return {
      zustand: { ...zustand },
      text: args.entfernen
        ? 'Vorschau: Hier würde die alte Haushaltsdatei entfernt. Es wurde nichts gelöscht.'
        : `Die alte Haushaltsdatei bleibt unter ${alt} liegen – als Kopie vom Stand des Umzugs. Bitte nicht mehr mit ihr weiterarbeiten.`,
    };
  },

  async haushaltsdatei_waehlen() {
    await vorschauZustand();
    return nurImProgramm();
  },
};
