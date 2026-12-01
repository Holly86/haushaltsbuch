// Vorschau-Antworten von U3 für den Browser (ohne Programmkern).
// Daten: vorschauDaten()['ordner_ansicht…'] – erzeugt in crates/kern/src/vorschau_daten/ordner.rs.
// Im Browser wird nie ein Ordner gelesen: Das Beobachten wird nur nachgespielt. Im Beispielhaushalt
// ist es aus; beim Einschalten zeigt die Vorschau die im Kern erzeugten Zustände „eingeschaltet,
// Ordner fehlt“ und „beobachtet“ (alle Texte stammen also weiter aus dem Kern).
// Mit `&ordner=ein` in der Adresse ist das Beobachten von Anfang an eingeschaltet.

import type { OrdnerAnsicht, OrdnerBefehle } from '../vertrag/ordner';
import { fehler, vorschauOffen, type TeilAntworten } from '../vorschau';

const NUR_VORSCHAU = 'Vorschau: Im Browser wird kein Ordner gelesen. Es wurde nichts übernommen.';

interface Zustaende {
  aus: OrdnerAnsicht;
  ohne: OrdnerAnsicht;
  ein: OrdnerAnsicht;
}

let zustaende: Zustaende | null = null;
let aktiv = false;
let pfad = '';
/** Der erfundene Ordner des Beispielhaushalts – ihn „wählt“ der nachgespielte Ordnerdialog. */
let beispielPfad = '';

async function ordner(aendern = false): Promise<{ a: OrdnerAnsicht; alle: OrdnerAnsicht[] }> {
  const { daten, zustand } = await vorschauOffen(aendern);
  if (!zustaende) {
    zustaende = {
      aus: structuredClone(daten['ordner_ansicht'] as OrdnerAnsicht),
      ohne: structuredClone(daten['ordner_ansicht_ohne'] as OrdnerAnsicht),
      ein: structuredClone(daten['ordner_ansicht_ein'] as OrdnerAnsicht),
    };
    beispielPfad = zustaende.ein.pfad;
    if (new URLSearchParams(window.location.search).get('ordner') === 'ein') {
      aktiv = true;
      pfad = beispielPfad;
    }
  }
  const a = !aktiv ? zustaende.aus : pfad === '' ? zustaende.ohne : zustaende.ein;
  a.pfad = pfad;
  a.nur_lesen = zustand.nur_lesen;
  return { a, alle: [zustaende.aus, zustaende.ohne, zustaende.ein] };
}

function ganzeZahl(wert: string, von: number, bis: number, was: string): string {
  const zahl = /^\d+$/.test(wert) ? Number(wert) : Number.NaN;
  if (!(zahl >= von && zahl <= bis)) {
    throw fehler('ungueltig', `${was}: Bitte eine ganze Zahl von ${von} bis ${bis} eingeben.`);
  }
  return String(zahl);
}

async function antwort(): Promise<OrdnerAnsicht> {
  return structuredClone((await ordner()).a);
}

export const antworten: TeilAntworten<OrdnerBefehle> = {
  async ordner_ansicht() {
    return antwort();
  },

  async ordner_einstellung_setzen(args) {
    const { alle } = await ordner(true);
    const { schluessel } = args;
    const wert = args.wert.trim();
    if (schluessel === 'ordner.aktiv') {
      aktiv = wert === 'ja';
    } else if (schluessel === 'ordner.pfad') {
      if (wert !== '' && !/^([A-Za-z]:[\\/]|\\\\|\/)/.test(wert)) {
        throw fehler(
          'ungueltig',
          'Bitte den vollen Pfad des Ordners angeben, so wie er im Explorer oben in der Adresszeile steht (zum Beispiel C:\\Users\\…\\OneDrive\\Bilder).',
        );
      }
      pfad = wert;
    } else {
      // Diese Angaben gelten für alle nachgespielten Zustände.
      for (const a of alle) {
        if (schluessel === 'ordner.unterordner') {
          a.unterordner = wert === 'ja';
        } else if (schluessel === 'ordner.art') {
          a.art = wert;
        } else if (schluessel === 'ordner.abstand_minuten') {
          a.abstand_minuten = ganzeZahl(wert, 1, 1440, 'Abstand in Minuten');
        } else if (schluessel === 'ordner.melden_nach_tagen') {
          a.melden_nach_tagen = ganzeZahl(wert, 0, 60, 'Tage');
        } else {
          throw fehler('ungueltig', 'Diese Einstellung gibt es hier nicht.');
        }
      }
    }
    return antwort();
  },

  // Die Vorschau kann keinen Ordnerdialog öffnen: „gewählt“ wird der erfundene Ordner des Beispiels.
  async ordner_waehlen() {
    await ordner(true);
    pfad = beispielPfad;
    return antwort();
  },

  async ordner_jetzt_nachsehen() {
    await ordner(true);
    return { text: NUR_VORSCHAU, ton: 'info' as const, ansicht: await antwort() };
  },

  async ordner_vorhandene_uebernehmen() {
    await ordner(true);
    return { text: NUR_VORSCHAU, ton: 'info' as const, ansicht: await antwort() };
  },
};
