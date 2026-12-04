// Vorschau-Antworten von AP2 für den Browser (ohne Programmkern).
// Daten: vorschauDaten()['eingang'] – erzeugt in crates/kern/src/vorschau_daten/eingang.rs.
// Ablegen und Antworten werden hier nur nachgespielt; gelesen, gebucht oder gespeichert wird nichts.

import type { DokumentZeile, EingangAnsicht, EingangBefehle, EingangMeldung } from '../vertrag/eingang';
import { fehler, vorschauOffen, type TeilAntworten } from '../vorschau';
import { nachEinlesen } from './ki';

const ARTEN: [string, string][] = [
  ['kontoauszug', 'Kontoauszug'],
  ['kassenbon', 'Kassenbon'],
  ['rechnung', 'Rechnung'],
  ['garantieschein', 'Garantieschein'],
  ['vertrag', 'Vertrag oder Versicherung'],
  ['steuer', 'Steuerbeleg oder Bescheinigung'],
  ['nebenkosten', 'Nebenkostenabrechnung'],
  ['zaehler', 'Foto eines Zählerstands'],
  ['sonstiges', 'Sonstiges'],
];
const FRAGE = 'Was für ein Dokument ist das? Nach der Antwort wird es passend abgelegt.';

let ansicht: EingangAnsicht | null = null;
let naechsteNummer = 9000;

async function stand(aendern = false): Promise<EingangAnsicht> {
  const { daten, zustand } = await vorschauOffen(aendern);
  ansicht ??= structuredClone(daten['eingang'] as EingangAnsicht);
  ansicht.nur_lesen = zustand.nur_lesen;
  return ansicht;
}

function zusammenfassen(a: EingangAnsicht): void {
  const anzahl = a.dokumente.length === 1 ? '1 Dokument' : `${a.dokumente.length} Dokumente`;
  const wartend = a.dokumente.filter((d) => d.rueckfragen.length > 0).length;
  a.zusammenfassung =
    wartend === 0
      ? anzahl
      : wartend === 1
        ? `${anzahl}, 1 wartet auf eine Antwort`
        : `${anzahl}, ${wartend} warten auf eine Antwort`;
}

function dateiart(name: string): string {
  const klein = name.toLowerCase();
  if (klein.endsWith('.pdf')) return 'PDF';
  if (klein.endsWith('.csv')) return 'CSV';
  if (klein.endsWith('.xml')) return 'XML';
  if (/\.(jpe?g|png)$/.test(klein)) return 'Bild';
  return 'Datei';
}

/** Spielt das Aufnehmen einer Datei nach – nur anhand ihres Namens. */
function aufnehmen(a: EingangAnsicht, pfad: string): EingangMeldung {
  const dateiname = pfad.split(/[\\/]/).pop() ?? pfad;
  const vorhanden = a.dokumente.find((d) => d.titel === dateiname || d.unter.endsWith(` · ${dateiname}`));
  if (vorhanden) {
    return {
      dateiname,
      text: 'Diese Datei ist schon im Eingang. Es wurde nichts doppelt aufgenommen oder gebucht.',
      ton: 'info',
      dokument_id: vorhanden.id,
    };
  }
  const id = naechsteNummer++;
  const alsAuszug = /auszug/i.test(dateiname) && dateiart(dateiname) === 'PDF';
  const zeile: DokumentZeile = alsAuszug
    ? {
        id,
        titel: dateiname,
        unter: `Kontoauszug · 30.11.2026 · PDF · Vorschau`,
        art: 'kontoauszug',
        pille: { text: 'gebucht', ton: 'gut' },
        ergebnis: 'Vorschau: Hier würde der Kontoauszug gelesen und gebucht. Es wurde nichts gespeichert.',
        rueckfragen: [],
        erneut_moeglich: false,
        spalten_zuordnen: false,
      }
    : {
        id,
        titel: dateiname,
        unter: `Art noch offen · 30.11.2026 · ${dateiart(dateiname)} · Vorschau`,
        art: 'unbekannt',
        pille: { text: 'Rückfrage', ton: 'achtung' },
        ergebnis: '',
        rueckfragen: [
          {
            aufgabe_id: id,
            frage: FRAGE,
            wichtig: false,
            antworten: ARTEN.map(([kennung, text]) => ({ kennung, text })),
          },
        ],
        erneut_moeglich: false,
        spalten_zuordnen: false,
      };
  a.dokumente.unshift(zeile);
  zusammenfassen(a);
  return {
    dateiname,
    text: alsAuszug ? zeile.ergebnis : FRAGE,
    ton: alsAuszug ? 'gut' : 'achtung',
    dokument_id: id,
  };
}

/**
 * Schritt 8 · E: Wurde ein Kontoauszug (nachgespielt) gebucht, folgt wie im Programm der Lauf der KI
 * nach dem Einlesen – bzw. bei „nur fragen“ die Aufgabe in „Zu erledigen“ (vorschau/ki.ts).
 */
async function nachDemEinlesen(meldungen: EingangMeldung[]): Promise<void> {
  if (meldungen.some((m) => m.ton === 'gut' && m.text.includes('Kontoauszug'))) await nachEinlesen();
}

export const antworten: TeilAntworten<EingangBefehle> = {
  async eingang_ansicht() {
    const a = await stand();
    return structuredClone(a);
  },

  async eingang_pfade_aufnehmen(args) {
    const a = await stand(true);
    const meldungen = args.pfade.map((pfad) => aufnehmen(a, pfad));
    await nachDemEinlesen(meldungen);
    return meldungen;
  },

  async eingang_dateien_waehlen() {
    // Die Vorschau kann keinen Dateidialog von Windows öffnen: Es wird eine Beispieldatei „gewählt“.
    const a = await stand(true);
    const meldungen = [aufnehmen(a, 'Kontoauszug Girokonto Lena 11-2026.pdf')];
    await nachDemEinlesen(meldungen);
    return meldungen;
  },

  async eingang_antworten(args) {
    const a = await stand(true);
    const zeile = a.dokumente.find((d) => d.rueckfragen.some((r) => r.aufgabe_id === args.aufgabeId));
    const frage = zeile?.rueckfragen.find((r) => r.aufgabe_id === args.aufgabeId);
    if (!zeile || !frage) {
      throw fehler('ungueltig', 'Diese Aufgabe ist schon erledigt.');
    }
    const antwort = frage.antworten.find((x) => x.kennung === args.antwort);
    if (!antwort) {
      throw fehler('ungueltig', 'Diese Antwort passt nicht zur Frage.');
    }
    zeile.rueckfragen = zeile.rueckfragen.filter((r) => r !== frage);
    zeile.art = antwort.kennung;
    zeile.unter = zeile.unter.replace(/^[^·]+·/, `${antwort.text} ·`);
    if (antwort.kennung === 'kontoauszug') {
      zeile.pille = { text: 'nicht gelesen', ton: 'achtung' };
      zeile.ergebnis =
        'Vorschau: Hier würde das Dokument als Kontoauszug gelesen und gebucht. Es wurde nichts gespeichert.';
    } else {
      zeile.pille = { text: 'abgelegt', ton: 'neutral' };
      zeile.ergebnis = `Als ${antwort.text} abgelegt. Das Original bleibt hier abrufbar. Das Auswerten dieser Art kommt in einem späteren Schritt.`;
    }
    zusammenfassen(a);
    return null;
  },

  async eingang_erneut_versuchen(args) {
    const a = await stand(true);
    const zeile = a.dokumente.find((d) => d.id === args.dokumentId);
    if (!zeile) {
      throw fehler('ungueltig', 'Dieses Dokument gibt es nicht mehr.');
    }
    return {
      dateiname: zeile.titel,
      text: 'Vorschau: Hier würde das Dokument noch einmal gelesen.',
      ton: 'info',
      dokument_id: zeile.id,
    };
  },

  async eingang_original_oeffnen() {
    // Im Browser gibt es kein Standardprogramm von Windows – es passiert nichts.
    await stand();
    return null;
  },
};
