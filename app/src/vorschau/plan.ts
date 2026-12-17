// Vorschau-Antworten von AP5 für den Browser (ohne Programmkern).
// Daten: vorschauDaten()['<schlüssel>'] – erzeugt in crates/kern/src/vorschau_daten/plan.rs.
// Die Vorschau zeigt den Beispielhaushalt. Ändern wird nur nachgespielt: Gespeichert und neu
// gerechnet wird nichts, weil nur der Kern rechnet.

import type {
  BudgetVorschau,
  BudgetZiel,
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

// ── Schritt 10 · B2a: Budget ändern (Daten: crates/kern/src/vorschau_daten/drill.rs) ──

interface BudgetEintrag {
  /** Verweis auf ein anderes Ziel (Kategorie mit vorhandenem Budget). */
  wie?: string;
  stand: BudgetVorschau;
  /** Wirkung je Betrag in Cent. */
  betraege: Record<string, BudgetVorschau>;
  /** In der Vorschau „übernommen“ (bis zum Neuladen). */
  gesetzt?: number;
}

interface BudgetDaten {
  ziele: Record<string, BudgetEintrag>;
}

const budgetVorgaenge: { schluessel: string; vorher: number | null; zurueck: boolean }[] = [];

const zielSchluessel = (z: BudgetZiel) => (z.posten_id !== null ? `posten:${z.posten_id}` : `kategorie:${z.kategorie_id}`);

function zielAus(schluessel: string): BudgetZiel {
  const [art, nr] = schluessel.split(':');
  return art === 'posten' ? { posten_id: Number(nr), kategorie_id: null } : { posten_id: null, kategorie_id: Number(nr) };
}

/**
 * Die vorbereitete Wirkung für einen Betrag. Ist genau dieser Betrag nicht vorbereitet, kommt der
 * nächstliegende – die Vorschau rechnet nichts.
 */
function budgetFinden(d: BudgetDaten | undefined, ziel: BudgetZiel, betrag: number | null): { vorschau: BudgetVorschau; schluessel: string; eintrag: BudgetEintrag } {
  let schluessel = zielSchluessel(ziel);
  let eintrag = d?.ziele[schluessel];
  if (eintrag?.wie) {
    schluessel = eintrag.wie;
    eintrag = d?.ziele[schluessel];
  }
  if (!eintrag) throw fehler('ungueltig', 'Vorschau: Für dieses Budget liegen keine Beispieldaten vor.');
  const gespeichert = eintrag.gesetzt ?? (eintrag.stand.neu ? null : eintrag.stand.betrag.cent);
  const gefragt = betrag ?? eintrag.gesetzt ?? eintrag.stand.betrag.cent;
  const vorbereitet = Object.keys(eintrag.betraege).map(Number);
  const naechster = vorbereitet.reduce((a, b) => (Math.abs(b - gefragt) < Math.abs(a - gefragt) ? b : a), vorbereitet[0] ?? gefragt);
  const vorschau = structuredClone(eintrag.betraege[String(naechster)] ?? eintrag.stand);
  // Was in der Vorschau schon „übernommen“ wurde, gilt als gespeichert.
  if (eintrag.gesetzt !== undefined) {
    const stand = eintrag.betraege[String(eintrag.gesetzt)];
    vorschau.neu = false;
    vorschau.bisher = stand ? stand.betrag : vorschau.bisher;
    vorschau.titel = vorschau.titel.replace(/^Neues Budget/, 'Budget');
    if (stand) vorschau.uebrig_bisher = stand.uebrig.betrag;
  }
  vorschau.unveraendert = gespeichert !== null && gespeichert === vorschau.betrag.cent;
  if (naechster !== gefragt) vorschau.wirkung = [...vorschau.wirkung, 'Vorschau: Für diesen Betrag ist nur der Vorschlag vorbereitet. Im Programm geht jeder Betrag.'];
  return { vorschau, schluessel, eintrag };
}

/** Zeigt ein in der Vorschau übernommenes Budget im Monatsblatt und auf dem Start (fertige Texte des Kerns). */
function budgetAnzeigen(daten: Record<string, unknown>, v: BudgetVorschau): void {
  const id = v.ziel.posten_id;
  if (id === null) return;
  const plan = daten['plan'] as PlanDaten | undefined;
  const zeile = plan?.blaetter[plan.aktuell]?.gruppen.flatMap((g) => g.zeilen).find((z) => z.posten_id === id);
  if (zeile) {
    zeile.plan = v.betrag_im_blatt;
    zeile.stand = v.stand;
    zeile.zustand = v.zustand as typeof zeile.zustand;
    zeile.balken = v.balken;
    if (zeile.hochrechnung && v.hochrechnung) zeile.hochrechnung = { ...zeile.hochrechnung, text: v.hochrechnung, hinweis: v.hochrechnung_hinweis, ueber_schwelle: v.hochrechnung_hinweis !== null };
  }
  const start = daten['start'] as import('../vertrag').StartAnsicht | undefined;
  const kachel = start?.berichte?.budgets?.zeilen.find((z) => z.posten_id === id);
  if (kachel) {
    kachel.plan = v.betrag_im_blatt;
    kachel.stand = v.stand;
    kachel.zustand = v.zustand as typeof kachel.zustand;
    kachel.balken = v.balken;
    if (kachel.hochrechnung && v.hochrechnung) kachel.hochrechnung = { ...kachel.hochrechnung, text: v.hochrechnung, hinweis: v.hochrechnung_hinweis, ueber_schwelle: v.hochrechnung_hinweis !== null };
  }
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

  // Schritt 10 · B2a: Budget ändern. Die Wirkung je Betrag hat der Kern vorbereitet; „Übernehmen“
  // und „Rückgängig“ gelten in der Vorschau bis zum Neuladen.
  async plan_budget_vorschau({ ziel, betrag }) {
    const { daten } = await vorschauOffen();
    return budgetFinden(daten['budget'] as BudgetDaten | undefined, ziel, betrag).vorschau;
  },

  async plan_budget_setzen({ ziel, betrag }) {
    const { daten } = await vorschauOffen(true);
    const { vorschau, schluessel, eintrag } = budgetFinden(daten['budget'] as BudgetDaten | undefined, ziel, betrag);
    if (vorschau.unveraendert) throw fehler('ungueltig', `Das Budget steht schon auf ${vorschau.betrag.text}.`);
    const vorgang = budgetVorgaenge.length + 1;
    budgetVorgaenge.push({ schluessel, vorher: eintrag.gesetzt ?? null, zurueck: false });
    eintrag.gesetzt = vorschau.betrag.cent;
    budgetAnzeigen(daten, vorschau);
    return {
      meldung: vorschau.bisher
        ? `Budget ${vorschau.name}: ${vorschau.betrag.text} statt ${vorschau.bisher.text} – ab ${vorschau.monat}. (Vorschau: bis zum Neuladen.)`
        : `Budget ${vorschau.name} angelegt: ${vorschau.betrag.text} im Monat, ab ${vorschau.monat}. (Vorschau: bis zum Neuladen.)`,
      vorgang,
      posten_id: vorschau.ziel.posten_id ?? 0,
    };
  },

  async plan_budget_zuruecknehmen({ vorgang }) {
    const { daten } = await vorschauOffen(true);
    const v = budgetVorgaenge[vorgang - 1];
    if (!v || v.zurueck) throw fehler('ungueltig', 'Diese Änderung ist schon zurückgenommen.');
    const budget = daten['budget'] as BudgetDaten;
    const eintrag = budget.ziele[v.schluessel]!;
    v.zurueck = true;
    eintrag.gesetzt = v.vorher ?? undefined;
    const jetzt = budgetFinden(budget, zielAus(v.schluessel), null).vorschau;
    budgetAnzeigen(daten, jetzt);
    return jetzt.neu ? `Zurückgenommen: Das Budget ${jetzt.name} gibt es nicht mehr.` : `Zurückgenommen: Budget ${jetzt.name} steht wieder auf ${jetzt.betrag.text}.`;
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
