// Vorschau-Antworten von AP3 für den Browser (ohne Programmkern).
// Daten: vorschau-daten.json › „buchungen“ – erzeugt in crates/kern/src/vorschau_daten/kategorien.rs.
// Die Vorschau rechnet nichts: Sie zeigt nur fertige Ansichten des Kerns. Für Filter-Kombinationen,
// die dort nicht vorbereitet sind, kommt die Monatsansicht mit einem ehrlichen Hinweis.

import type {
  Aenderung,
  Auswahlpunkt,
  BuchungDetail,
  BuchungenAnsicht,
  BuchungenBefehle,
  BuchungsAnfrage,
  KategorienAnsicht,
  SchlagwortVorschlag,
} from '../vertrag/buchungen';
import { fehler, vorschauOffen, type TeilAntworten } from '../vorschau';

interface BuchungenDaten {
  standard: string;
  ansichten: Record<string, Omit<BuchungenAnsicht, 'kategorien'>>;
  details: Record<string, Omit<BuchungDetail, 'kategorien' | 'personen'>>;
  kategorie_filter: Auswahlpunkt[];
  kategorie_auswahl: Auswahlpunkt[];
  personen_auswahl: Auswahlpunkt[];
  verwaltung: KategorienAnsicht;
  /** Schritt 8 · S: CSV je vorbereiteter Ansicht (aus dem Kern). */
  csv?: Record<string, CsvDatei>;
  /** „Vorschlag der KI“ mit ?ki=1 je Buchung; sonst „nichts gefunden“ bzw. „KI aus“. */
  ki_schlagwort?: Record<string, SchlagwortVorschlag>;
  ki_schlagwort_aus?: SchlagwortVorschlag;
  ki_schlagwort_nichts?: SchlagwortVorschlag;
}

/** Eine Datei aus dem Kern (Name und Inhalt). */
export interface CsvDatei {
  dateiname: string;
  inhalt: string;
}

/**
 * Schritt 8 · S: In der Vorschau gibt es keinen Datei-Dialog des Programms – die Datei kommt als
 * Download des Browsers. Der Inhalt ist fertig (aus dem Kern bzw. das gezeichnete Bild).
 */
export function herunterladen(dateiname: string, inhalt: BlobPart, typ: string): string {
  const url = URL.createObjectURL(new Blob([inhalt], { type: typ }));
  const a = document.createElement('a');
  a.href = url;
  a.download = dateiname;
  a.style.display = 'none';
  document.body.appendChild(a);
  a.click();
  a.remove();
  window.setTimeout(() => URL.revokeObjectURL(url), 1000);
  return `Vorschau: „${dateiname}“ als Download im Browser gespeichert. Im Programm fragt der Speichern-Dialog nach dem Ort.`;
}

const NICHTS_GEAENDERT = 'Vorschau: Hier würde jetzt gespeichert. In der Vorschau bleibt alles, wie es ist.';

async function daten(aendern = false): Promise<BuchungenDaten> {
  const { daten } = await vorschauOffen(aendern);
  const b = daten['buchungen'] as BuchungenDaten | undefined;
  if (!b) throw fehler('sonstiges', 'Die Beispieldaten für die Buchungen fehlen.');
  return b;
}

/**
 * „Monat|Konto|Kategorie|Person“, dahinter „|h=ki“ (Herkunft), „|s=3“ (Schlagwort), „|p=ohne“ (Plan),
 * „|e=erstattet“ (Erstattung, Schritt 9 · G).
 */
function schluessel(
  monat: string,
  konto: number | null,
  kategorie: string,
  person: string,
  herkunft = '',
  schlagwort = '',
  plan = '',
  erstattung = '',
): string {
  let s = `${monat}|${konto ?? ''}|${kategorie}|${person}`;
  if (herkunft !== '') s += `|h=${herkunft}`;
  if (schlagwort !== '') s += `|s=${schlagwort}`;
  if (plan !== '') s += `|p=${plan}`;
  if (erstattung !== '') s += `|e=${erstattung}`;
  return s;
}

function anfrageSchluessel(b: BuchungenDaten, a: BuchungsAnfrage): string {
  return schluessel(
    a.monat ?? b.standard,
    a.konto,
    a.kategorie,
    a.person,
    a.herkunft ?? '',
    a.schlagwort ?? '',
    a.plan ?? '',
    a.erstattung ?? '',
  ) + ((a.seite ?? 1) > 1 ? `|seite=${a.seite}` : '');
}

function ansicht(b: BuchungenDaten, a: BuchungsAnfrage): BuchungenAnsicht {
  const monat = a.monat ?? b.standard;
  const herkunft = a.herkunft ?? '';
  const genau = b.ansichten[anfrageSchluessel(b, a)];
  const filterZahl = [
    a.konto !== null,
    a.kategorie !== '',
    a.person !== '',
    herkunft !== '',
    (a.schlagwort ?? '') !== '',
    (a.plan ?? '') !== '',
    (a.erstattung ?? '') !== '',
  ].filter(Boolean).length;
  let gefunden = a.text.trim() === '' ? genau : undefined;
  let hinweis: string | null = null;
  if (!gefunden) {
    gefunden = b.ansichten[schluessel(monat, null, '', '')] ?? b.ansichten[schluessel(b.standard, null, '', '')];
    hinweis =
      a.text.trim() !== ''
        ? 'Vorschau: Die Textsuche funktioniert nur im Programm. Gezeigt wird der ganze Monat.'
        : filterZahl > 1
          ? 'Vorschau: Hier wirkt nur ein Filter gleichzeitig. Im Programm lassen sich alle kombinieren.'
          : 'Vorschau: Für diesen Filter liegen keine Beispieldaten vor. Gezeigt wird der ganze Monat.';
  }
  if (!gefunden) throw fehler('sonstiges', 'Für diesen Monat gibt es in der Vorschau keine Daten.');
  return { ...gefunden, kategorien: b.kategorie_filter, hinweis };
}

function detail(b: BuchungenDaten, id: number): BuchungDetail {
  const d = b.details[String(id)];
  if (!d) throw fehler('ungueltig', 'Diese Buchung gibt es in der Vorschau nicht.');
  return { ...d, kategorien: b.kategorie_auswahl, personen: b.personen_auswahl };
}

/** Schlagwörter je Zeile in allen vorbereiteten Ansichten ändern (nur Vorschau). */
function markenSetzen(b: BuchungenDaten, ids: number[], neu: (alt: string[]) => string[]) {
  for (const v of Object.values(b.ansichten)) {
    for (const id of ids) {
      if (!v.zeilen.some((z) => z.id === id)) continue;
      const marken = (v.schlagwort_marken ??= {});
      const liste = neu(marken[String(id)] ?? []);
      if (liste.length === 0) delete marken[String(id)];
      else marken[String(id)] = liste;
      const alle = (v.alle_schlagwoerter ??= []);
      for (const n of liste) if (!alle.some((x) => x.toLowerCase() === n.toLowerCase())) alle.push(n);
    }
  }
}

async function unveraendert(id: number): Promise<Aenderung<BuchungDetail>> {
  const b = await daten(true);
  return { meldung: NICHTS_GEAENDERT, daten: detail(b, id) };
}

async function verwaltungUnveraendert(): Promise<Aenderung<KategorienAnsicht>> {
  const b = await daten(true);
  return { meldung: NICHTS_GEAENDERT, daten: b.verwaltung };
}

export const antworten: TeilAntworten<BuchungenBefehle> = {
  async buchungen_ansicht(args) {
    return ansicht(await daten(), args.anfrage);
  },
  async buchung_detail(args) {
    return detail(await daten(), args.id);
  },
  async buchung_kategorie_setzen(args) {
    // Wie im Programm: ohne „künftig immer so“ gibt es einen Rückweg für „Rückgängig“.
    const antwort = await unveraendert(args.id);
    return { ...antwort, rueckweg: args.kuenftig ? null : { kategorie_id: null, herkunft: null, regel_id: null } };
  },
  buchung_kategorie_zuruecknehmen: (args) => unveraendert(args.id),
  buchung_vorschlag_bestaetigen: (args) => unveraendert(args.id),
  buchung_notiz_setzen: (args) => unveraendert(args.id),
  buchung_aufteilen: (args) => unveraendert(args.id),
  buchung_aufteilung_aufheben: (args) => unveraendert(args.id),
  // Schritt 8 · S: Schlagwörter bleiben in der Vorschau bis zum Neuladen (in allen Ansichten).
  async buchung_schlagwoerter_setzen({ id, ganz, teile }) {
    const b = await daten(true);
    const d = b.details[String(id)];
    if (!d) throw fehler('ungueltig', 'Diese Buchung gibt es in der Vorschau nicht.');
    const sauber = (l: string[]) => [...new Set(l.map((x) => x.trim().replace(/\s+/g, ' ')).filter((x) => x !== ''))];
    d.schlagwoerter = sauber(ganz);
    d.teile = d.teile.map((t, i) => ({ ...t, schlagwoerter: sauber(teile[i] ?? []) }));
    const alle = [...new Set([...d.schlagwoerter, ...d.teile.flatMap((t) => t.schlagwoerter ?? [])])];
    markenSetzen(b, [id], () => alle);
    const text = alle.length === 0 ? 'Schlagwörter entfernt.' : `Schlagwörter gespeichert: ${alle.join(', ')}.`;
    return { meldung: `${text} (Vorschau: bis zum Neuladen.)`, daten: detail(b, id) };
  },
  async buchungen_schlagwort({ ids, name, entfernen }) {
    const b = await daten(true);
    const n = name.trim().replace(/\s+/g, ' ');
    if (n === '') throw fehler('ungueltig', 'Ein Schlagwort braucht mindestens einen Buchstaben oder eine Ziffer.');
    if (ids.length === 0) throw fehler('ungueltig', 'Bitte zuerst Buchungen auswählen.');
    markenSetzen(b, ids, (alt) => (entfernen ? alt.filter((x) => x.toLowerCase() !== n.toLowerCase()) : [...new Set([...alt, n])]));
    for (const id of ids) {
      const d = b.details[String(id)];
      if (!d) continue;
      const alt = d.schlagwoerter ?? [];
      d.schlagwoerter = entfernen ? alt.filter((x) => x.toLowerCase() !== n.toLowerCase()) : [...new Set([...alt, n])];
    }
    const wie = ids.length === 1 ? '1 Buchung' : `${ids.length} Buchungen`;
    return `„${n}“ ${entfernen ? 'von' : 'an'} ${wie} ${entfernen ? 'entfernt' : 'vergeben'}. (Vorschau: bis zum Neuladen.)`;
  },
  async buchung_schlagwort_vorschlag({ id }) {
    const b = await daten();
    const ki = new URLSearchParams(window.location.search).get('ki') === '1';
    const v = ki ? (b.ki_schlagwort?.[String(id)] ?? b.ki_schlagwort_nichts) : b.ki_schlagwort_aus;
    if (!v) throw fehler('sonstiges', 'Die Beispieldaten für Vorschläge fehlen.');
    return structuredClone(v);
  },
  async buchungen_csv_speichern({ anfrage }) {
    const b = await daten();
    const datei = (anfrage.text ?? '').trim() === '' ? b.csv?.[anfrageSchluessel(b, anfrage)] : undefined;
    if (!datei) {
      throw fehler(
        'ungueltig',
        'Vorschau: Für diese Filter liegt keine Tabelle vor (nur für die vorbereiteten Ansichten ohne Textsuche). Im Programm geht es immer.',
      );
    }
    return herunterladen(datei.dateiname, datei.inhalt, 'text/csv;charset=utf-8');
  },
  umbuchung_verbinden: (args) => unveraendert(args.id),
  umbuchung_loesen: (args) => unveraendert(args.id),
  // Schritt 9 · G: In der Vorschau bleibt alles, wie es ist (Meldung sagt es).
  erstattung_verbinden: (args) => unveraendert(args.id),
  async erstattung_loesen(args) {
    const antwort = await unveraendert(args.id);
    return { ...antwort, rueckweg: { ausgabe_id: 0, teil_id: null, herkunft: 'von_hand' } };
  },
  erstattung_zuruecknehmen: (args) => unveraendert(args.id),
  async kategorien_ansicht() {
    return (await daten()).verwaltung;
  },
  kategorie_anlegen: () => verwaltungUnveraendert(),
  kategorie_umbenennen: () => verwaltungUnveraendert(),
  kategorie_ausblenden: () => verwaltungUnveraendert(),
  regel_speichern: () => verwaltungUnveraendert(),
  regel_loeschen: () => verwaltungUnveraendert(),
};
