// Vorschau-Antworten von P3 für den Browser (ohne Programmkern).
// Daten: vorschauDaten()['vertraege'] – erzeugt in crates/kern/src/vorschau_daten/vertraege.rs.
// Die Vorschau zeigt den Beispielhaushalt. Ändern wird nur nachgespielt: Gespeichert und neu
// gerechnet wird nichts, weil nur der Kern rechnet.

import type { Schreiben } from '../vertrag/schreiben';
import type {
  BundesbankBericht,
  MassnahmeEingabe,
  MassnahmenAnsicht,
  MassnahmenErgebnis,
  VergleichAnsicht,
  WirkungZeile,
  VertraegeAnsicht,
  VertraegeBefehle,
  VertragDetail,
} from '../vertrag/vertraege';
import { fehler, vorschauOffen, type TeilAntworten } from '../vorschau';

interface VertraegeDaten {
  ansicht: VertraegeAnsicht;
  details: Record<string, VertragDetail>;
  kuendigungen: Record<string, Schreiben>;
  schreiben: Record<string, Schreiben>;
  vergleich: VergleichAnsicht;
  massnahmen: MassnahmenAnsicht;
  /** Eine fertig gerechnete Auswahl – die Vorschau selbst rechnet nicht. */
  massnahmen_gerechnet: { eingaben: MassnahmeEingabe[]; ergebnis: MassnahmenErgebnis } | null;
  /** U4: „Wirkung messen“ einer Sondertilgung, fertig gerechnet (nicht gespeichert). */
  massnahme_kredit_vorschau: WirkungZeile | null;
  /** Schritt 9 · K: Antwort auf „Marktzinsen abrufen“ – feste Beispielwerte, fertig gerechnet. */
  bundesbank_bericht: BundesbankBericht | null;
}

/** Dieselbe Maßnahme mit denselben Angaben? */
function gleich(a: MassnahmeEingabe, b: MassnahmeEingabe): boolean {
  return (
    a.art === b.art &&
    a.vertrag_id === b.vertrag_id &&
    a.betrag.trim() === b.betrag &&
    a.datum.trim() === b.datum &&
    a.zins.trim() === b.zins &&
    a.kosten.trim() === b.kosten
  );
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

  // ── Schritt 4 · T2 ──
  async vergleich_ansicht() {
    return (await daten()).vergleich;
  },

  versicherung_angaben_speichern: nurNachgespielt,

  async markt_speichern(args) {
    await vorschauOffen(true);
    if (args.kondition.quelle.trim() === '') {
      throw fehler(
        'ungueltig',
        'Bitte die Quelle nennen (z. B. „Bundesbank-Zinsstatistik“ oder „Angebot per Brief“). Ohne Quelle wird nichts verglichen.',
      );
    }
    return args.kondition.id ?? 0;
  },

  markt_loeschen: nurNachgespielt,
  markt_vergleichbar_setzen: nurNachgespielt,

  async markt_aus_text() {
    await vorschauOffen(true);
    throw fehler('ungueltig', 'Vorschau: Aus Text lesen kann nur das Programm mit eingeschalteter KI.');
  },

  // ── Schritt 9 · K ──
  async markt_bundesbank_abrufen() {
    const bericht = (await daten(true)).bundesbank_bericht;
    return gefunden(bericht ?? undefined, 'den Abruf der Marktzinsen');
  },

  vertrag_kreditart_setzen: nurNachgespielt,

  async massnahmen_ansicht() {
    return structuredClone((await daten()).massnahmen);
  },

  async massnahmen_rechnen(args) {
    const vorbereitet = (await daten()).massnahmen_gerechnet;
    const gewaehlt = args.massnahmen;
    if (
      !vorbereitet ||
      gewaehlt.length !== vorbereitet.eingaben.length ||
      !vorbereitet.eingaben.every((v) => gewaehlt.some((g) => gleich(g, v)))
    ) {
      throw fehler(
        'ungueltig',
        'Vorschau: Gerechnet wird nur im Programm. Vorbereitet ist hier die Sondertilgung des Autokredits zusammen mit der Jahreszahlung für Hausrat und Haftpflicht, jeweils mit den vorbelegten Angaben.',
      );
    }
    return vorbereitet.ergebnis;
  },

  async massnahme_umgesetzt_speichern(args) {
    await vorschauOffen(true);
    const m = args.massnahme;
    if (m.name.trim() === '') {
      throw fehler('ungueltig', 'Die Maßnahme braucht einen Namen.');
    }
    // U4: Kreditmaßnahmen rechnet nur der Kern. Vorbereitet ist eine Sondertilgung.
    if (m.art !== 'wechsel' && m.id === null) {
      const d = await daten(true);
      const vorbereitet = d.massnahme_kredit_vorschau;
      const e = vorbereitet?.eingabe;
      if (
        !vorbereitet ||
        !e ||
        m.art !== e.art ||
        m.vertrag_id !== e.vertrag_id ||
        m.sondertilgung.trim() !== e.sondertilgung ||
        m.umgesetzt_am.trim() !== e.umgesetzt_am
      ) {
        throw fehler(
          'ungueltig',
          `Vorschau: Gerechnet wird nur im Programm. Vorbereitet ist eine Sondertilgung von ${e?.sondertilgung ?? ''} € zur Rate nach dem ${e?.umgesetzt_am ?? ''}.`,
        );
      }
      d.massnahmen.umgesetzt = [
        ...d.massnahmen.umgesetzt.filter((z) => z.id !== vorbereitet.id),
        { ...vorbereitet, name: m.name.trim(), eingabe: { ...e, name: m.name.trim() } },
      ];
      return vorbereitet.id;
    }
    return m.id ?? 0;
  },

  massnahme_umgesetzt_loeschen: nurNachgespielt,
};
