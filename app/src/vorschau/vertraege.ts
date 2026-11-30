// Vorschau-Antworten von P3 für den Browser (ohne Programmkern).
// Daten: vorschauDaten()['vertraege'] – erzeugt in crates/kern/src/vorschau_daten/vertraege.rs.
// Die Vorschau zeigt den Beispielhaushalt. Ändern wird nur nachgespielt: Gespeichert und neu
// gerechnet wird nichts, weil nur der Kern rechnet.

import type { Schreiben } from '../vertrag/schreiben';
import type { VertraegeAnsicht, VertraegeBefehle, VertragDetail } from '../vertrag/vertraege';
import { fehler, vorschauOffen, type TeilAntworten } from '../vorschau';

interface VertraegeDaten {
  ansicht: VertraegeAnsicht;
  details: Record<string, VertragDetail>;
  kuendigungen: Record<string, Schreiben>;
  schreiben: Record<string, Schreiben>;
}

async function daten(aendern = false): Promise<VertraegeDaten> {
  const { daten: alle } = await vorschauOffen(aendern);
  return alle['vertraege'] as VertraegeDaten;
}

function gefunden<T>(wert: T | undefined, was: string): T {
  if (wert === undefined) {
    throw fehler('ungueltig', `Die Vorschau kennt ${was} nicht.`);
  }
  return wert;
}

async function nurNachgespielt(): Promise<null> {
  await vorschauOffen(true);
  return null;
}

export const antworten: TeilAntworten<VertraegeBefehle> = {
  async vertraege_ansicht() {
    return (await daten()).ansicht;
  },

  async vertrag_detail(args) {
    const detail = gefunden((await daten()).details[String(args.id)], 'diesen Vertrag');
    if (args.jahr !== null && args.jahr !== detail.zahlungen.jahr) {
      throw fehler('ungueltig', 'Die Vorschau zeigt die Zahlungen nur für das vorbereitete Jahr.');
    }
    return detail;
  },

  async vertrag_speichern(args) {
    await vorschauOffen(true);
    if (args.vertrag.name.trim() === '') {
      throw fehler('ungueltig', 'Der Vertrag braucht einen Namen.');
    }
    return args.vertrag.id ?? 0;
  },

  vertrag_loeschen: nurNachgespielt,
  vertrag_status_setzen: nurNachgespielt,
  vertrag_kondition_loeschen: nurNachgespielt,

  async vertrag_varianten(args) {
    const detail = gefunden((await daten()).details[String(args.id)], 'diesen Vertrag');
    const vorbereitet = gefunden(detail.varianten ?? undefined, 'Varianten zu diesem Vertrag');
    const e = vorbereitet.eingabe;
    if (
      args.eingabe.sondertilgung.trim() !== e.sondertilgung ||
      args.eingabe.kosten.trim() !== e.kosten ||
      args.eingabe.neuer_zins.trim() !== e.neuer_zins
    ) {
      throw fehler(
        'ungueltig',
        'Vorschau: Neu gerechnet wird nur im Programm. Hier stehen die Varianten für die vorbereiteten Angaben.',
      );
    }
    return vorbereitet;
  },

  vertrag_zahlung_zuordnen: nurNachgespielt,
  vertrag_zahlung_loesen: nurNachgespielt,

  async vertrag_frist_speichern(args) {
    await vorschauOffen(true);
    return args.frist.id ?? 0;
  },

  vertrag_frist_loeschen: nurNachgespielt,

  async vertrag_kuendigung_entwerfen(args) {
    return gefunden((await daten()).kuendigungen[String(args.id)], 'diesen Vertrag');
  },

  vertrag_frei_entscheiden: nurNachgespielt,
  waechter_in_ordnung: nurNachgespielt,

  async waechter_schreiben(args) {
    return gefunden((await daten()).schreiben[String(args.id)], 'diesen Hinweis');
  },

  async forderung_speichern(args) {
    await vorschauOffen(true);
    if (args.forderung.name.trim() === '') {
      throw fehler('ungueltig', 'Die Erstattung braucht einen Namen.');
    }
    return args.forderung.id ?? 0;
  },

  forderung_loeschen: nurNachgespielt,
  forderung_aufgeben: nurNachgespielt,
  forderung_eingang_zuordnen: nurNachgespielt,
  forderung_eingang_loesen: nurNachgespielt,
};
