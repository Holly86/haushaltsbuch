// Vorschau-Antworten von T1 für den Browser (ohne Programmkern).
// Daten: vorschauDaten()['einstellungen_berechnung' | 'einstellungen_haushalt'] – erzeugt in
// crates/kern/src/vorschau_daten/einstellungen.rs.
// Ändern wird hier nur nachgespielt (solange die Seite offen ist). Die echte Prüfung und alle
// Klartexte macht der Kern; die Vorschau ahmt das für die gängigen Eingaben nach.

import type {
  BerechnungAnsicht,
  EinstellungAmOrt,
  EinstellungenBefehle,
  EinstellungZeile,
  HaushaltAnsicht,
  OberflaecheAnsicht,
} from '../vertrag/einstellungen';
import { fehler, vorschauOffen, type TeilAntworten } from '../vorschau';
import { aufgabenVerbergen, vorAufgaben } from './aufgaben';

let berechnung: BerechnungAnsicht | null = null;
let haushalt: HaushaltAnsicht | null = null;
/** U4: Einstellungen an ihrem eigenen Ort, Schlüssel „ort|schluessel“. */
let amOrt: Record<string, EinstellungAmOrt> | null = null;

async function ortStand(ort: string, schluessel: string, aendern = false) {
  const { daten, zustand } = await vorschauOffen(aendern);
  if (!amOrt) {
    amOrt = structuredClone((daten['einstellungen_am_ort'] ?? {}) as Record<string, EinstellungAmOrt>);
    // „Gegenparteien je Auftrag“ wie im nachgespielten Lauf der KI-Seite
    // (vorschau_daten/ki.rs), damit Schätzung und Einstellung dieselbe Zahl nennen.
    const lauf = daten['ki_lauf'] as { stapel_am_ort?: EinstellungAmOrt } | undefined;
    if (lauf?.stapel_am_ort) amOrt['ki|ki.stapel_gruppen'] = structuredClone(lauf.stapel_am_ort);
    // Schritt 10 · C: `&szenario=ki_lokal` – die Einstellungen, wie sie bei einem lokalen Modell stehen.
    Object.assign(amOrt, structuredClone((daten['ki_lokal_am_ort'] ?? {}) as Record<string, EinstellungAmOrt>));
  }
  const e = amOrt[`${ort}|${schluessel}`];
  if (!e) throw fehler('ungueltig', 'Diese Einstellung wird an einem anderen Ort eingestellt.');
  e.nur_lesen = zustand.nur_lesen;
  return e;
}

/** Nachgespielt: die eigenen Prüfungen der Orte (im Kern z. B. ki::einstellung_setzen). */
const GRENZEN: Record<string, [number, number, string]> = {
  'ki.zeitlimit_sekunden': [5, 1800, 'Wartezeit in Sekunden: bitte eine ganze Zahl von 5 bis 1800 eingeben.'],
  'ki.stapel_gruppen': [1, 200, 'Gegenparteien je Auftrag: bitte eine ganze Zahl von 1 bis 200 eingeben.'],
  'ki.stapel_gruppen_lokal': [1, 200, 'Gegenparteien je Auftrag: bitte eine ganze Zahl von 1 bis 200 eingeben.'],
};

async function stand(aendern = false) {
  const { daten, zustand } = await vorschauOffen(aendern);
  berechnung ??= structuredClone(daten['einstellungen_berechnung'] as BerechnungAnsicht);
  haushalt ??= structuredClone(daten['einstellungen_haushalt'] as HaushaltAnsicht);
  berechnung.nur_lesen = zustand.nur_lesen;
  haushalt.nur_lesen = zustand.nur_lesen;
  // Schritt 10 · A: `&hinweise=immer|nie` stellt den Modus der Erklärungen für die Vorschau ein.
  if (!modusGelesen) {
    modusGelesen = true;
    const wunsch = new URLSearchParams(window.location.search).get('hinweise');
    if (wunsch === 'immer' || wunsch === 'nie') {
      haushalt.hinweise.modus = wunsch;
      const z = haushalt.erklaerungen;
      z.eingabe.wert = wunsch;
      z.wert_text = z.eingabe.wahl.find((p) => p.wert === wunsch)?.text ?? wunsch;
      z.geaendert = true;
    }
    // `&module=energie,steuern`: diese Module sind in der Vorschau ausgeblendet.
    const aus = (new URLSearchParams(window.location.search).get('module') ?? '').split(',').filter((k) => k !== '');
    modulAufgaben = (daten['module_vorschau'] ?? {}) as Record<string, ModulVorschau>;
    for (const k of aus) modulSchalten(haushalt, k, false);
  }
  return { b: berechnung, hh: haushalt, zustand };
}

// ── Schritt 10 · A: Hinweise und Module (nachgespielt; die Listen je Modul kommen aus dem Kern) ──

/** Was ein Modul ausblendet (aus `kern::module`) und welche Aufgaben des Beispielhaushalts dazu gehören. */
interface ModulVorschau {
  unterseiten: string[];
  neu: string[];
  abschnitte: string[];
  aufgaben: number[];
}

let modusGelesen = false;
let modulAufgaben: Record<string, ModulVorschau> = {};

function modulSchalten(hh: HaushaltAnsicht, kennung: string, an: boolean): string {
  const m = hh.module;
  const zeile = m.zeilen.find((z) => z.kennung === kennung);
  if (!zeile) throw fehler('ungueltig', 'Dieses Modul gibt es nicht.');
  if (zeile.an === an) return `„${zeile.titel}“ ist schon ${an ? 'eingeblendet' : 'ausgeblendet'}.`;
  zeile.an = an;
  zeile.zustand = an ? 'eingeblendet' : 'ausgeblendet seit 30.11.2026';
  m.aus = m.zeilen.filter((z) => !z.an).map((z) => z.kennung);
  const von = (feld: 'unterseiten' | 'neu' | 'abschnitte') => m.aus.flatMap((k) => modulAufgaben[k]?.[feld] ?? []);
  m.unterseiten_aus = von('unterseiten');
  m.neu_aus = von('neu');
  m.abschnitte_aus = von('abschnitte');
  m.kurz = m.aus.length === 0 ? 'Alle Module eingeblendet' : m.aus.length === 1 ? '1 Modul ausgeblendet' : `${m.aus.length} Module ausgeblendet`;
  aufgabenVerbergen(m.aus.flatMap((k) => modulAufgaben[k]?.aufgaben ?? []));
  return an
    ? `„${zeile.titel}“ ist wieder eingeblendet – mit allen Daten und offenen Punkten.`
    : `„${zeile.titel}“ ist ausgeblendet. Die Daten bleiben erhalten.`;
}

function hinweiseZaehlen(hh: HaushaltAnsicht): void {
  const n = hh.hinweise.ausgeblendet.length;
  hh.hinweise.verstanden = hh.hinweise.ausgeblendet.map((a) => a.schluessel);
  hh.hinweise.ausgeblendet_text = n === 0 ? 'Kein Hinweis ausgeblendet' : n === 1 ? '1 Hinweis ausgeblendet' : `${n} Hinweise ausgeblendet`;
}

function oberflaeche(hh: HaushaltAnsicht): OberflaecheAnsicht {
  return structuredClone({ hinweise: hh.hinweise, module: hh.module });
}

function zeileSuchen(b: BerechnungAnsicht, hh: HaushaltAnsicht, schluessel: string): EinstellungZeile {
  if (hh.bundesland.schluessel === schluessel) return hh.bundesland;
  if (hh.haushaltsgroesse.schluessel === schluessel) return hh.haushaltsgroesse;
  if (hh.erklaerungen.schluessel === schluessel) return hh.erklaerungen;
  for (const g of b.gruppen) {
    const z = g.eintraege.find((e) => e.schluessel === schluessel);
    if (z) return z;
  }
  throw fehler('ungueltig', 'Diese Einstellung wird an ihrem eigenen Ort eingestellt.');
}

const EINZAHL: Record<string, string> = {
  Tage: 'Tag',
  Minuten: 'Minute',
  Sekunden: 'Sekunde',
  Monate: 'Monat',
  Korrekturen: 'Korrektur',
};

function mitPunkten(ziffern: string): string {
  return ziffern.replace(/\B(?=(\d{3})+(?!\d))/g, '.');
}

/** Nachgespielt wie einstellungen::wert::eingabe_lesen: Rückgabe [Feldwert, Klartext]. */
function lesen(z: EinstellungZeile, eingabe: string): [string, string] {
  const falsch = (satz: string) => fehler('ungueltig', `${z.titel}: ${satz}`);
  const t = eingabe.trim();
  const e = z.eingabe;
  switch (e.art) {
    case 'wahl':
    case 'janein': {
      const punkt = e.wahl.find((p) => p.wert.toLowerCase() === t.toLowerCase() || p.text.toLowerCase() === t.toLowerCase());
      if (!punkt) throw falsch(`Bitte eine der Möglichkeiten wählen: ${e.wahl.map((p) => p.text).join(', ')}.`);
      return [punkt.wert, punkt.text];
    }
    case 'zahl': {
      const ohne = t.replace(new RegExp(`\\s*(${e.einheit}|${EINZAHL[e.einheit] ?? e.einheit})$`), '');
      if (/^[-−]/.test(ohne)) throw falsch('Bitte keine negative Zahl eingeben.');
      if (!/^(\d{1,3}(\.\d{3})+|\d+)$/.test(ohne)) throw falsch(`„${t}“ ist keine ganze Zahl. Bitte z. B. 15 eingeben.`);
      const ziffern = ohne.replaceAll('.', '').replace(/^0+(?=\d)/, '');
      const einheit = ziffern === '1' ? (EINZAHL[e.einheit] ?? e.einheit) : e.einheit;
      return [ziffern, `${mitPunkten(ziffern)} ${einheit}`];
    }
    case 'prozent': {
      const ohne = t.replace(/\s*(%|Prozent)$/, '');
      if (!/^\d{1,3}$/.test(ohne) || Number(ohne) > 100) throw falsch('Bitte eine ganze Zahl von 0 bis 100 eingeben.');
      const ziffern = String(Number(ohne));
      return [ziffern, `${ziffern} %`];
    }
    case 'betrag': {
      const ohne = t.replace(/\s*€$/, '');
      if (/^[-−]/.test(ohne)) throw falsch('Der Betrag darf nicht negativ sein.');
      const treffer = /^(\d{1,3}(?:\.\d{3})+|\d+)(?:,(\d{1,2}))?$/.exec(ohne);
      if (!treffer) throw falsch(`„${t}“ ist kein Betrag. Bitte z. B. ${z.eingabe.wert} eingeben.`);
      const euro = (treffer[1] ?? '0').replaceAll('.', '').replace(/^0+(?=\d)/, '');
      const cent = (treffer[2] ?? '').padEnd(2, '0');
      const feld = `${mitPunkten(euro)},${cent}`;
      return [feld, `${feld} €`];
    }
    case 'kategorien': {
      const kennungen = [...new Set(t.split(',').map((k) => k.trim().toLowerCase()).filter((k) => k !== ''))];
      const texte = kennungen.map((k) => {
        const punkt = e.wahl.find((p) => p.wert === k);
        if (!punkt) throw falsch(`Eine Kategorie „${k}“ gibt es nicht.`);
        return punkt.text;
      });
      return [kennungen.join(','), texte.length === 0 ? 'keine – nur feste Ausgaben' : texte.join(', ')];
    }
    default:
      if (/[\n\r]/.test(t) && e.art === 'text') throw falsch('Bitte nur eine Zeile eingeben.');
      return [t, t === '' ? 'nicht festgelegt' : t];
  }
}

/** Nachgespielt wie seite::eingeben: Wert übernehmen, Meldungstext zurück. */
function eingeben(z: EinstellungZeile, eingabe: string): string {
  const [feld, text] = lesen(z, eingabe);
  z.eingabe.wert = feld;
  z.wert_text = text;
  z.geaendert = text !== z.standard_text;
  return `Gespeichert: ${z.titel} – ${text}.`;
}

/** Nachgespielt wie seite::standard_wiederherstellen. */
function standard(z: EinstellungZeile): string {
  z.wert_text = z.standard_text;
  z.geaendert = false;
  const e = z.eingabe;
  if (e.art === 'wahl' || e.art === 'janein') {
    e.wert = e.wahl.find((p) => p.text === z.standard_text)?.wert ?? e.wert;
  } else if (e.art === 'kategorien') {
    const namen = z.standard_text.split(', ');
    e.wert = e.wahl
      .filter((p) => namen.includes(p.text))
      .map((p) => p.wert)
      .join(',');
  } else {
    e.wert = z.standard_text.replace(/\s*(€|%|[A-Za-zäöü]+)$/, '');
  }
  return `${z.titel}: wieder der Standard – ${z.standard_text}.`;
}

function gruppenZaehlen(b: BerechnungAnsicht) {
  for (const g of b.gruppen) {
    const n = g.eintraege.filter((e) => e.geaendert).length;
    g.geaendert_text = n === 0 ? '' : `${n} von ${g.eintraege.length} geändert`;
  }
}

function namePruefen(hh: HaushaltAnsicht, name: string, ausser: number | null): string {
  const n = name.trim().replace(/\s+/g, ' ');
  if (n === '') throw fehler('ungueltig', 'Bitte einen Namen eingeben.');
  if (n.toLowerCase() === 'gemeinsam') {
    throw fehler('ungueltig', '„gemeinsam“ steht schon für Konten aller Personen. Bitte einen anderen Namen wählen.');
  }
  if (hh.personen.some((p) => p.id !== ausser && p.name.toLowerCase() === n.toLowerCase())) {
    throw fehler('ungueltig', `Eine Person „${n}“ gibt es schon.`);
  }
  return n;
}

export const antworten: TeilAntworten<EinstellungenBefehle> = {
  async einstellungen_berechnung() {
    const { b } = await stand();
    return structuredClone(b);
  },

  async einstellung_eingeben({ schluessel, eingabe }) {
    const { b, hh } = await stand(true);
    const text = eingeben(zeileSuchen(b, hh, schluessel), eingabe);
    gruppenZaehlen(b);
    hh.hinweise.modus = hh.erklaerungen.eingabe.wert as typeof hh.hinweise.modus;
    return text;
  },

  async einstellung_standard({ schluessel }) {
    const { b, hh } = await stand(true);
    const text = standard(zeileSuchen(b, hh, schluessel));
    gruppenZaehlen(b);
    hh.hinweise.modus = hh.erklaerungen.eingabe.wert as typeof hh.hinweise.modus;
    return text;
  },

  async einstellung_am_ort({ ort, schluessel }) {
    return structuredClone(await ortStand(ort, schluessel));
  },

  async einstellung_am_ort_eingeben({ ort, schluessel, eingabe }) {
    const e = await ortStand(ort, schluessel, true);
    const grenze = GRENZEN[schluessel];
    if (grenze) {
      const zahl = Number(eingabe.trim().replace(/\s*[A-Za-zäöü]+$/, ''));
      if (!Number.isInteger(zahl) || zahl < grenze[0] || zahl > grenze[1]) throw fehler('ungueltig', grenze[2]);
    }
    return eingeben(e.zeile, eingabe);
  },

  async einstellung_am_ort_standard({ ort, schluessel }) {
    return standard((await ortStand(ort, schluessel, true)).zeile);
  },

  async haushalt_ansicht() {
    const { hh } = await stand();
    return structuredClone(hh);
  },

  async haushalt_name_setzen({ name }) {
    const { hh, zustand } = await stand(true);
    const n = name.trim().replace(/\s+/g, ' ');
    if (n === '') throw fehler('ungueltig', 'Bitte einen Namen für den Haushalt eingeben.');
    hh.name = n;
    zustand.haushalt = n;
    return `Der Haushalt heißt jetzt „${n}“.`;
  },

  async haushalt_person_anlegen({ name }) {
    const { hh } = await stand(true);
    const n = namePruefen(hh, name, null);
    const id = Math.max(0, ...hh.personen.map((p) => p.id)) + 1;
    hh.personen.push({
      id,
      name: n,
      bezuege_text: 'noch nichts zugeordnet',
      entfernbar: true,
      entfernen_hinweis: `An ${n} hängt nichts. Die Person lässt sich entfernen.`,
    });
    return `${n} gehört jetzt zum Haushalt.`;
  },

  async haushalt_person_umbenennen({ id, name }) {
    const { hh } = await stand(true);
    const p = hh.personen.find((x) => x.id === id);
    if (!p) throw fehler('ungueltig', 'Diese Person gibt es nicht mehr.');
    const n = namePruefen(hh, name, id);
    if (n === p.name) return `${n} heißt schon so.`;
    const alt = p.name;
    p.name = n;
    p.entfernen_hinweis = p.entfernen_hinweis.replaceAll(alt, n);
    return `„${alt}“ heißt jetzt „${n}“.`;
  },

  async haushalt_person_entfernen({ id }) {
    const { hh } = await stand(true);
    const p = hh.personen.find((x) => x.id === id);
    if (!p) throw fehler('ungueltig', 'Diese Person gibt es nicht mehr.');
    if (!p.entfernbar) throw fehler('ungueltig', p.entfernen_hinweis);
    hh.personen = hh.personen.filter((x) => x.id !== id);
    return `${p.name} wurde entfernt.`;
  },

  // ── Schritt 10 · A ──
  async oberflaeche_ansicht() {
    const { hh } = await stand();
    return oberflaeche(hh);
  },

  async hinweis_verstanden({ kennung }) {
    const { hh, daten } = await standMitDaten(true);
    const verzeichnis = (daten['hinweise_verzeichnis'] ?? {}) as Record<string, string>;
    const text = verzeichnis[kennung];
    if (text === undefined) throw fehler('ungueltig', 'Diesen Hinweis gibt es nicht (mehr). Er lässt sich nicht ausblenden.');
    if (!hh.hinweise.ausgeblendet.some((a) => a.schluessel === kennung)) {
      hh.hinweise.ausgeblendet.push({ schluessel: kennung, text, seit: 'ausgeblendet am 30.11.2026' });
    }
    hinweiseZaehlen(hh);
    return oberflaeche(hh);
  },

  async hinweis_wieder_zeigen({ kennung }) {
    const { hh } = await stand(true);
    const vorher = hh.hinweise.ausgeblendet.length;
    hh.hinweise.ausgeblendet = hh.hinweise.ausgeblendet.filter((a) => a.schluessel !== kennung);
    hinweiseZaehlen(hh);
    return vorher === hh.hinweise.ausgeblendet.length ? 'Dieser Hinweis war nicht ausgeblendet.' : 'Der Hinweis wird wieder gezeigt.';
  },

  async hinweise_zuruecksetzen() {
    const { hh } = await stand(true);
    const n = hh.hinweise.ausgeblendet.length;
    hh.hinweise.ausgeblendet = [];
    hinweiseZaehlen(hh);
    return n === 0 ? 'Es war kein Hinweis ausgeblendet.' : n === 1 ? '1 Hinweis wird wieder gezeigt.' : `${n} Hinweise werden wieder gezeigt.`;
  },

  async modul_setzen({ kennung, an }) {
    const { hh } = await stand(true);
    return modulSchalten(hh, kennung, an);
  },
};

vorAufgaben(() => stand());

async function standMitDaten(aendern = false) {
  const { daten } = await vorschauOffen(aendern);
  return { ...(await stand(aendern)), daten };
}
