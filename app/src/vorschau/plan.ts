// Vorschau-Antworten von AP5 für den Browser (ohne Programmkern).
// Daten: vorschauDaten()['<schlüssel>'] – erzeugt in crates/kern/src/vorschau_daten/plan.rs.
// Die Vorschau zeigt den Beispielhaushalt. Ändern wird nur nachgespielt: Gespeichert und neu
// gerechnet wird nichts, weil nur der Kern rechnet.

import type {
  LeistenEingabe,
  LeistenErgebnis,
  LiquiditaetAnsicht,
  Monatsblatt,
  PlanBefehle,
  PlanBuchungen,
  PostenAngaben,
  RuecklagenAnsicht,
  SzenarienAnsicht,
  SzenarioAntwort,
  SzenarioErgebnis,
  TopfAngaben,
  ZieleAnsicht,
} from '../vertrag/plan';
import { fehler, vorschauOffen, type TeilAntworten } from '../vorschau';

interface PlanDaten {
  aktuell: string;
  blaetter: Record<string, Monatsblatt>;
  buchungen: Record<string, PlanBuchungen>;
  posten: Record<string, PostenAngaben>;
}

async function plan(aendern = false): Promise<PlanDaten> {
  const { daten } = await vorschauOffen(aendern);
  return daten['plan'] as PlanDaten;
}

/** Vorschau-Daten von P1 (Schlüssel „planen“ aus crates/kern/src/vorschau_daten/plan.rs). */
interface PlanenDaten {
  ruecklagen: RuecklagenAnsicht;
  toepfe: Record<string, TopfAngaben>;
  szenarien: SzenarienAnsicht;
  szenario_entwurf: SzenarioErgebnis;
  leisten_eingabe: LeistenEingabe;
  leisten_ergebnis: LeistenErgebnis;
  ziele: ZieleAnsicht;
}

async function planen(aendern = false): Promise<PlanenDaten> {
  const { daten } = await vorschauOffen(aendern);
  return daten['planen'] as PlanenDaten;
}

/** Schritt 8 · P: vorbereitete Antworten auf die Beispielfragen (ohne KI; `&szenario=planki` mit nachgespielter KI). */
interface SzenarioFragen {
  hilfe: SzenarienAnsicht['frage'];
  antworten: Record<string, SzenarioAntwort>;
}

async function szenarioFragen(): Promise<SzenarioFragen> {
  const { daten } = await vorschauOffen();
  return daten['szenario_fragen'] as SzenarioFragen;
}

function gefunden<T>(wert: T | undefined, was: string): T {
  if (wert === undefined) {
    throw fehler('ungueltig', `Die Vorschau hat ${was} nur für die Monate rund um heute.`);
  }
  return wert;
}

function gefundenIn<T>(wert: T | undefined, text: string): T {
  if (wert === undefined) throw fehler('ungueltig', text);
  return wert;
}

async function nurNachgespielt(): Promise<null> {
  await vorschauOffen(true);
  return null;
}

export const antworten: TeilAntworten<PlanBefehle> = {
  // ── P1 Planen: Die Vorschau zeigt die im Kern gerechneten Beispiele. Neu gerechnet wird hier nichts. ──
  async plan_ruecklagen() {
    return (await planen()).ruecklagen;
  },

  async plan_topf(args) {
    return gefundenIn((await planen()).toepfe[String(args.id)], 'Diese Rücklage gibt es nicht mehr.');
  },

  async plan_topf_speichern(args) {
    await vorschauOffen(true);
    if (args.topf.name.trim() === '') {
      throw fehler('ungueltig', 'Die Rücklage braucht einen Namen.');
    }
    return args.topf.id ?? 0;
  },

  plan_topf_loeschen: nurNachgespielt,
  plan_topf_von_hand: nurNachgespielt,
  plan_topf_zahlung_zuordnen: nurNachgespielt,
  plan_topf_zahlung_loesen: nurNachgespielt,

  async plan_szenarien() {
    const daten = await planen();
    // „Leisten wir uns das?“ ist in der Vorschau mit dem gerechneten Beispiel vorbelegt.
    return { ...daten.szenarien, leisten: daten.leisten_eingabe, frage: (await szenarioFragen()).hilfe };
  },

  async plan_szenario_rechnen(args) {
    const daten = await planen();
    // Ein gespeichertes Szenario zeigt seine gerechnete Wirkung; alles andere rechnet nur das Programm.
    const gespeichert = daten.szenarien.gespeichert.find(
      (s) =>
        s.eingabe.id === args.szenario.id &&
        JSON.stringify(s.eingabe.aenderungen) === JSON.stringify(args.szenario.aenderungen),
    );
    if (gespeichert) return gespeichert.ergebnis;
    if (args.szenario.aenderungen.length === 0) return daten.szenario_entwurf;
    // Aus einer Beispielfrage: das im Kern gerechnete Ergebnis.
    const aus_frage = Object.values((await szenarioFragen()).antworten).find(
      (a) => JSON.stringify(a.eingabe?.aenderungen) === JSON.stringify(args.szenario.aenderungen),
    );
    if (aus_frage?.ergebnis) return aus_frage.ergebnis;
    throw fehler(
      'sonstiges',
      'Vorschau: Neu gerechnet wird nur im Programm. Hier sehen Sie das gespeicherte Beispiel-Szenario.',
    );
  },

  async plan_szenario_speichern(args) {
    await vorschauOffen(true);
    if (args.szenario.name.trim() === '') {
      throw fehler('ungueltig', 'Das Szenario braucht einen Namen.');
    }
    return args.szenario.id ?? 0;
  },

  plan_szenario_loeschen: nurNachgespielt,
  plan_szenario_uebernehmen: nurNachgespielt,

  async plan_szenario_fragen(args) {
    const fragen = await szenarioFragen();
    const text = args.frage.trim();
    if (text === '') {
      throw fehler('ungueltig', 'Bitte eine Frage eingeben, z. B. „Was, wenn die Miete ab März 80 € steigt?“');
    }
    const antwort = fragen.antworten[text];
    if (antwort) return antwort;
    return {
      moeglich: false,
      text: 'Vorschau: Hier sind nur die Beispielfragen vorbereitet. Im Programm übersetzt die KI (oder die Stichwort-Erkennung) jede Frage.',
      ton: 'info',
      quelle: fragen.hilfe.ki_bereit ? 'ki' : 'stichworte',
      eingabe: null,
      ergebnis: null,
      verworfen: [],
    };
  },

  async plan_leisten(args) {
    const daten = await planen();
    if (args.eingabe.betrag.trim() === '') {
      throw fehler('ungueltig', 'Bitte den Preis eingeben.');
    }
    // Die Vorschau kennt nur das im Kern gerechnete Beispiel.
    return daten.leisten_ergebnis;
  },

  plan_leisten_uebernehmen: nurNachgespielt,

  async plan_ziele() {
    return (await planen()).ziele;
  },

  // ── Schritt 1 · AP5 ──
  async plan_monatsblatt(args) {
    const daten = await plan();
    return gefunden(daten.blaetter[args.monat ?? daten.aktuell], 'das Monatsblatt');
  },

  async plan_posten(args) {
    const daten = await plan();
    return gefunden(daten.posten[`${args.id}:${args.monat}`], 'diesen Planposten');
  },

  async plan_posten_speichern(args) {
    await vorschauOffen(true);
    if (args.posten.name.trim() === '') {
      throw fehler('ungueltig', 'Der Planposten braucht einen Namen.');
    }
    return args.posten.id ?? 0;
  },

  plan_posten_loeschen: nurNachgespielt,

  async plan_betrag_frage(args) {
    const daten = await plan(true);
    const blatt = gefunden(daten.blaetter[args.monat], 'das Monatsblatt');
    const zeile = blatt.gruppen.flatMap((g) => g.zeilen).find((z) => z.posten_id === args.id);
    if (!/^\s*\d[\d.]*(,\d{1,2})?\s*€?\s*$/.test(args.betrag)) {
      throw fehler('ungueltig', `„${args.betrag}“ ist kein gültiger Betrag. Erwartet wird zum Beispiel 1.234,56`);
    }
    return {
      text: `${zeile?.name ?? 'Planposten'}: Planbetrag von ${zeile?.plan.text ?? ''} auf „${args.betrag.trim()}“ ändern:`,
      nur_monat: `Nur im ${blatt.monat_name}`,
      dauerhaft: `Ab ${blatt.monat_name} dauerhaft`,
      unveraendert: zeile?.plan_eingabe === args.betrag.trim(),
    };
  },

  plan_betrag_aendern: nurNachgespielt,
  plan_ausnahme_setzen: nurNachgespielt,
  plan_ausnahme_entfernen: nurNachgespielt,
  plan_ausnahme_uebernehmen: nurNachgespielt,

  async plan_buchungen(args) {
    const daten = await plan();
    return gefunden(daten.buchungen[`${args.id}:${args.monat}`], 'die Buchungen dieser Zeile');
  },

  plan_zuordnen: nurNachgespielt,
  plan_loesen: nurNachgespielt,

  async vorschau_ansicht() {
    const { daten } = await vorschauOffen();
    return daten['vorschau_ansicht'] as LiquiditaetAnsicht;
  },

  plan_engpass_beantworten: nurNachgespielt,
};
