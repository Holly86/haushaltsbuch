// Vorschau-Antworten von S4 für den Browser (ohne Programmkern).
// Daten: vorschauDaten()['<schlüssel>'] – erzeugt in crates/kern/src/vorschau_daten/paperless.rs.
// Im Browser geht nie etwas ins Netz: Paperless wird nur nachgespielt.
// Im Beispielhaushalt ist es aus; beim Einschalten zeigt die Vorschau die im Kern erzeugten
// Zustände „eingeschaltet“ (Texte und Zahlen stammen also weiter aus dem Kern).

import type {
  PaperlessAnsicht,
  PaperlessBefehle,
} from '../vertrag/paperless';
import { fehler, vorschauOffen, type TeilAntworten } from '../vorschau';

const NUR_VORSCHAU_PAPERLESS =
  'Vorschau: Im Browser gibt es keine Verbindung zu Paperless. Es wurde nichts abgefragt.';

// ── Paperless ────────────────────────────────────────────────────────────────

let aus: PaperlessAnsicht | null = null;
let ein: PaperlessAnsicht | null = null;
let aktiv = false;

async function paperless(aendern = false): Promise<PaperlessAnsicht> {
  const { daten, zustand } = await vorschauOffen(aendern);
  aus ??= structuredClone(daten['paperless_ansicht'] as PaperlessAnsicht);
  ein ??= structuredClone(daten['paperless_ansicht_ein'] as PaperlessAnsicht);
  const a = aktiv ? ein : aus;
  a.nur_lesen = zustand.nur_lesen;
  return a;
}

function ganzeZahl(wert: string, von: number, bis: number, was: string): string {
  const zahl = /^\d+$/.test(wert.trim()) ? Number(wert.trim()) : Number.NaN;
  if (!(zahl >= von && zahl <= bis)) {
    throw fehler('ungueltig', `${was}: Bitte eine ganze Zahl von ${von} bis ${bis} eingeben.`);
  }
  return String(zahl);
}

export const antworten: TeilAntworten<PaperlessBefehle> = {
  async paperless_ansicht() {
    return structuredClone(await paperless());
  },

  async paperless_einstellung_setzen(args) {
    await paperless(true);
    const { schluessel } = args;
    const wert = args.wert.trim();
    if (schluessel === 'paperless.aktiv') {
      aktiv = wert === 'ja';
    } else {
      // Die Angaben gelten für beide nachgespielten Zustände.
      for (const a of [aus!, ein!]) {
        if (schluessel === 'paperless.adresse') {
          if (wert !== '' && !/^https?:\/\/[^\s@?#]+$/.test(wert)) {
            throw fehler(
              'ungueltig',
              'Die Adresse muss mit https:// oder http:// beginnen, so wie sie im Browser steht.',
            );
          }
          a.adresse = wert.replace(/\/+$/, '');
        } else if (schluessel === 'paperless.token') {
          a.token_eingetragen = wert !== '';
        } else if (schluessel === 'paperless.abstand_minuten') {
          a.abstand_minuten = ganzeZahl(wert, 1, 1440, 'Abstand in Minuten');
        } else if (schluessel === 'paperless.melden_nach_tagen') {
          a.melden_nach_tagen = ganzeZahl(wert, 0, 60, 'Tage');
        } else {
          throw fehler('ungueltig', 'Diese Einstellung gibt es hier nicht.');
        }
      }
    }
    return structuredClone(await paperless());
  },

  async paperless_typ_zuordnen(args) {
    const a = await paperless(true);
    a.typen = a.typen.map((t) => (t.id === args.typId ? { ...t, art: args.art } : t));
    return structuredClone(a);
  },

  async paperless_verbindung_pruefen() {
    const a = await paperless();
    return { text: NUR_VORSCHAU_PAPERLESS, ton: 'info' as const, ansicht: structuredClone(a) };
  },

  async paperless_jetzt_abholen() {
    const a = await paperless(true);
    return { text: NUR_VORSCHAU_PAPERLESS, ton: 'info' as const, ansicht: structuredClone(a) };
  },
};
