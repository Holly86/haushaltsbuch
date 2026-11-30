// Vorschau-Antworten von P2 für den Browser (ohne Programmkern).
// Daten: vorschau-daten.json › „abschluss“ – erzeugt in crates/kern/src/vorschau_daten/abschluss.rs.
// Die Vorschau rechnet nichts: Sie zeigt die fertigen Monate des Beispielhaushalts. Änderungen
// (abschließen, Kontrollbuchung …) werden nur nachgespielt – die Seite bleibt, wie sie ist.

import type { AbschlussAnsicht, AbschlussBefehle } from '../vertrag/abschluss';
import { fehler, vorschauOffen, type TeilAntworten } from '../vorschau';

interface AbschlussDaten {
  standard: string;
  monate: Record<string, AbschlussAnsicht>;
}

const NUR_NACHGESPIELT = 'Vorschau: Hier würde jetzt gespeichert. In der Vorschau bleibt alles, wie es ist.';

async function daten(aendern = false): Promise<AbschlussDaten> {
  const { daten } = await vorschauOffen(aendern);
  const a = daten['abschluss'] as AbschlussDaten | undefined;
  if (!a) throw fehler('sonstiges', 'Die Beispieldaten für den Monatsabschluss fehlen.');
  return a;
}

function monat(a: AbschlussDaten, m: string | null): AbschlussAnsicht {
  const gefunden = a.monate[m ?? a.standard];
  if (!gefunden) throw fehler('ungueltig', 'Für diesen Monat gibt es in der Vorschau keine Daten.');
  return gefunden;
}

async function nachgespielt(m: string): Promise<AbschlussAnsicht> {
  const a = await daten(true);
  return { ...monat(a, m), meldung: NUR_NACHGESPIELT };
}

function pflicht(text: string, meldung: string): void {
  if (text.trim() === '') throw fehler('ungueltig', meldung);
}

export const antworten: TeilAntworten<AbschlussBefehle> = {
  async abschluss_ansicht(args) {
    return monat(await daten(), args.monat);
  },

  async abschluss_abschliessen(args) {
    const a = await daten(true);
    const knopf = monat(a, args.monat).abschliessen;
    if (!knopf) throw fehler('ungueltig', 'Dieser Monat ist schon abgeschlossen.');
    if (!knopf.moeglich) throw fehler('ungueltig', knopf.grund ?? 'Abschließen geht noch nicht.');
    return nachgespielt(args.monat);
  },

  async abschluss_wieder_oeffnen(args) {
    pflicht(args.grund, 'Bitte einen Grund angeben, warum der Monat wieder geöffnet wird.');
    return nachgespielt(args.monat);
  },

  async abschluss_kontrollbuchung(args) {
    return nachgespielt(args.monat);
  },

  async abschluss_bestand_zaehlen(args) {
    pflicht(args.betrag, 'Bitte den gezählten Betrag eingeben, z. B. 84,00.');
    return nachgespielt(args.monat);
  },

  async abschluss_nachtrag(args) {
    pflicht(args.nachtrag.grund, 'Bitte begründen, warum die Buchung erst nach dem Abschluss kommt.');
    pflicht(args.nachtrag.betrag, 'Bitte einen Betrag eingeben.');
    return nachgespielt(args.monat);
  },

  async abschluss_begruenden(args) {
    pflicht(args.grund, 'Bitte einen Grund angeben.');
    return nachgespielt(args.monat);
  },

  async abschluss_beleg_nicht_noetig(args) {
    return nachgespielt(args.monat);
  },
};
