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
}

const NICHTS_GEAENDERT = 'Vorschau: Hier würde jetzt gespeichert. In der Vorschau bleibt alles, wie es ist.';

async function daten(aendern = false): Promise<BuchungenDaten> {
  const { daten } = await vorschauOffen(aendern);
  const b = daten['buchungen'] as BuchungenDaten | undefined;
  if (!b) throw fehler('sonstiges', 'Die Beispieldaten für die Buchungen fehlen.');
  return b;
}

/** „Monat|Konto|Kategorie|Person“, mit Herkunftsfilter dahinter „|h=ki“ (Review 3). */
function schluessel(monat: string, konto: number | null, kategorie: string, person: string, herkunft = ''): string {
  const grund = `${monat}|${konto ?? ''}|${kategorie}|${person}`;
  return herkunft === '' ? grund : `${grund}|h=${herkunft}`;
}

function ansicht(b: BuchungenDaten, a: BuchungsAnfrage): BuchungenAnsicht {
  const monat = a.monat ?? b.standard;
  const herkunft = a.herkunft ?? '';
  const genau = b.ansichten[schluessel(monat, a.konto, a.kategorie, a.person, herkunft)];
  const filterZahl = [a.konto !== null, a.kategorie !== '', a.person !== '', herkunft !== ''].filter(Boolean).length;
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
  umbuchung_verbinden: (args) => unveraendert(args.id),
  umbuchung_loesen: (args) => unveraendert(args.id),
  async kategorien_ansicht() {
    return (await daten()).verwaltung;
  },
  kategorie_anlegen: () => verwaltungUnveraendert(),
  kategorie_umbenennen: () => verwaltungUnveraendert(),
  kategorie_ausblenden: () => verwaltungUnveraendert(),
  regel_speichern: () => verwaltungUnveraendert(),
  regel_loeschen: () => verwaltungUnveraendert(),
};
