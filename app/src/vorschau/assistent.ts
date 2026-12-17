// Vorschau-Antworten von Schritt 8 · A: Assistent „Suchen oder fragen …“ (ohne Programmkern).
// Daten: crates/kern/src/vorschau_daten/assistent.rs – fertige Antworten des Kerns auf
// Beispielfragen, einmal mit KI (vorbereitete, unordentliche Antworten eines lokalen Modells, vom
// Kern gelesen und geprüft) und einmal ohne KI (Stichworte). Die Vorschau sucht nur nach.
//
// ?ki=1 spielt „KI eingeschaltet“: Antworten mit KI, vorher ein paar Sekunden „Das Modell antwortet“
// (Statusanzeige wie im Programm). &tempo=schnell (Tests) kürzt das Warten, &tempo=halt bleibt
// beim Warten stehen (Bilder vom Status).

import type { KiArbeitAnzeige, KiArbeitMeldung } from '../vertrag/ki';
import type { AssistentAntwort, AssistentBefehle, AssistentStand } from '../vertrag/assistent';
import type { KiBefehle } from '../vertrag/ki';
import { fehler, vorschauOffen, type TeilAntworten } from '../vorschau';
import { antworten as kiAntworten, KI_ARBEIT_EREIGNIS } from './ki';

interface AssistentDaten {
  stand_aus: AssistentStand;
  stand_an: AssistentStand;
  beispiele_vorschau: string[];
  warten: KiArbeitAnzeige[];
  ki: Record<string, AssistentAntwort>;
  ohne: Record<string, AssistentAntwort>;
}

async function daten(): Promise<AssistentDaten> {
  const { daten: alle } = await vorschauOffen();
  const a = alle['assistent'] as AssistentDaten | undefined;
  if (!a) throw fehler('sonstiges', 'Die Beispieldaten für den Assistenten fehlen.');
  return a;
}

function kiAn(): boolean {
  return new URLSearchParams(window.location.search).get('ki') === '1';
}

function tempo(): 'normal' | 'schnell' | 'halt' {
  const t = new URLSearchParams(window.location.search).get('tempo');
  return t === 'schnell' || t === 'halt' ? t : 'normal';
}

/** Wie `frage_schluessel` in vorschau_daten/assistent.rs. */
function frageSchluessel(frage: string): string {
  return frage.trim().split(/\s+/).join(' ').toLowerCase().replace(/[?!.]+$/, '').trim();
}

function senden(meldung: KiArbeitMeldung) {
  window.dispatchEvent(new CustomEvent<KiArbeitMeldung>(KI_ARBEIT_EREIGNIS, { detail: meldung }));
}

/** Das laufende Warten auf das (nachgespielte) Modell, mit der Kennung der Frage. */
let laufend: { kennung: number; anzeige: KiArbeitAnzeige; abbrechen: () => void; ersetzen: () => void } | null = null;

/**
 * Spielt „Das Modell antwortet seit … s“ ab, wie die Statusanzeige im Programm. `false` = abgebrochen.
 * Wie im Programm bricht eine neue Frage die laufende ab.
 */
function warten(staende: KiArbeitAnzeige[], kennung: number): Promise<boolean> {
  laufend?.ersetzen();
  return new Promise((fertig) => {
    const modus = tempo();
    const takt = modus === 'schnell' ? 30 : 700;
    let i = 0;
    let uhr: number | null = null;
    let vorbei = false;
    const ende = (ok: boolean, still = false) => {
      if (vorbei) return;
      vorbei = true;
      if (uhr !== null) window.clearTimeout(uhr);
      if (laufend?.kennung === kennung) laufend = null;
      if (!still) senden({ laeuft: false, anzeige: null, ende: null });
      fertig(ok);
    };
    const weiter = () => {
      if (i >= staende.length) {
        ende(true);
        return;
      }
      const anzeige = staende[i] as KiArbeitAnzeige;
      if (laufend) laufend.anzeige = anzeige;
      senden({ laeuft: true, anzeige, ende: null });
      i += 1;
      if (modus === 'halt' && i >= 2) return;
      uhr = window.setTimeout(weiter, takt);
    };
    laufend = {
      kennung,
      anzeige: staende[0] as KiArbeitAnzeige,
      // Ersetzt: sofort aufhören; die Anzeige gehört gleich der neuen Frage.
      ersetzen: () => ende(false, true),
      abbrechen: () => {
        if (!laufend) return;
        const anzeige = { ...laufend.anzeige, schritt: 'Wird nach dem laufenden Schritt beendet …', abbrechen_angefragt: true };
        senden({ laeuft: true, anzeige, ende: null });
        if (uhr !== null) window.clearTimeout(uhr);
        uhr = window.setTimeout(() => ende(false), modus === 'schnell' ? 30 : 400);
      },
    };
    weiter();
  });
}

/** Für die Befehlsleiste (Schritt 10 · B2b): dasselbe Warten „Das Modell antwortet …“. `false` = abgebrochen. */
export async function wartenAufKi(kennung: number): Promise<boolean> {
  return warten((await daten()).warten, kennung);
}

function ohneVorbereitung(frage: string): AssistentAntwort {
  return {
    frage,
    quelle: 'vorschau',
    quelle_text: 'Vorschau ohne Programmkern.',
    titel: 'Suche',
    text: 'Vorschau: Für diese Frage liegt keine vorbereitete Antwort vor – im Programm erkennt der Kern Stichworte oder fragt die KI. Probieren Sie eine der Beispielfragen.',
    ton: 'info',
    verstanden: [],
    verworfen: [],
    knopf: null,
    knopf_haupt: true,
    aktion: { art: 'suchen', text: frage },
  };
}

export const antworten: TeilAntworten<AssistentBefehle> = {
  async assistent_stand() {
    const d = await daten();
    const s = structuredClone(kiAn() ? d.stand_an : d.stand_aus);
    return s;
  },

  async assistent_fragen({ frage, kennung }) {
    const d = await daten();
    if (frage.trim() === '') throw fehler('ungueltig', 'Bitte eine Frage oder Bitte eingeben, z. B. „Wann ist die Kfz-Versicherung fällig?“.');
    const schluessel = frageSchluessel(frage);
    if (!kiAn()) return structuredClone(d.ohne[schluessel] ?? ohneVorbereitung(frage));
    const vorbereitet = d.ki[schluessel];
    // Zahlungen, Kündigungen, Löschen fragt das Programm die KI gar nicht.
    if (vorbereitet?.aktion.art !== 'ablehnen') {
      const ok = await warten(d.warten, kennung);
      if (!ok) {
        const ohne = structuredClone(d.ohne[schluessel] ?? ohneVorbereitung(frage));
        ohne.text = `Abgebrochen – die KI wurde nicht weiter gefragt. ${ohne.text}`;
        ohne.ton = 'info';
        return ohne;
      }
    }
    return structuredClone(vorbereitet ?? d.ohne[schluessel] ?? ohneVorbereitung(frage));
  },

  async assistent_abbrechen({ kennung }) {
    if (laufend?.kennung !== kennung) return false;
    laufend.abbrechen();
    return true;
  },
};

/**
 * Ergänzt „Abbrechen“ und den Stand der Statusanzeige um das Warten des Assistenten. Läuft dort
 * nichts, gilt die Antwort der Vorschau der KI-Seite (`vorschau/ki.ts`).
 */
export const kiErgaenzung: Pick<TeilAntworten<KiBefehle>, 'ki_arbeit_abbrechen' | 'ki_arbeit_stand'> = {
  async ki_arbeit_abbrechen(args) {
    if (laufend) {
      laufend.abbrechen();
      return true;
    }
    return kiAntworten.ki_arbeit_abbrechen(args);
  },
  async ki_arbeit_stand(args) {
    if (laufend) return structuredClone(laufend.anzeige);
    return kiAntworten.ki_arbeit_stand(args);
  },
};
