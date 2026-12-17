// Vorschau-Antworten von Schritt 7 · A Auswertungen (ohne Programmkern).
// Daten: crates/kern/src/vorschau_daten/auswertung.rs. Die Vorschau rechnet nichts: Sie sucht das
// fertige Ergebnis des Kerns zur Abfrage. Für Kombinationen, die dort nicht vorbereitet sind, zeigt
// sie die nächstliegende vorbereitete Auswertung mit einem ehrlichen Hinweis.
//
// ?ki=1 in der Adresse spielt „KI eingeschaltet“ nach (nur der Hinweis unter der Eingabezeile).

import type {
  Abfrage,
  AuswertungBefehle,
  AuswertungBuchungen,
  AuswertungErgebnis,
  AuswertungSeite,
  DrillAnfrage,
  DrillErgebnis,
  ErklaerBelege,
  Erklaert,
  FrageAntwort,
  KachelEingabe,
  StartKachel,
} from '../vertrag/auswertung';
import type { StartAnsicht } from '../vertrag';
import { fehler, vorschauOffen, type TeilAntworten } from '../vorschau';
import { berichteTitel } from './berichte'; // Schritt 10 · R
import { herunterladen, type CsvDatei } from './buchungen';

interface AuswertungDaten {
  seite: AuswertungSeite;
  vorbereitete_fragen: string[];
  ki_hinweis_an: string;
  /** Schritt 8 · S: Jedes Ergebnis bringt seine CSV-Datei aus dem Kern mit (`vorschau_csv`). */
  ergebnisse: Record<string, AuswertungErgebnis & { vorschau_csv?: CsvDatei }>;
  buchungen: Record<string, AuswertungBuchungen>;
  fragen: Record<string, FrageAntwort>;
}

const NUR_VORSCHAU = 'Vorschau: Hier würde jetzt gespeichert. In der Vorschau gilt es nur bis zum Neuladen.';

async function daten(aendern = false): Promise<{ a: AuswertungDaten; start: StartAnsicht }> {
  const { daten: alle } = await vorschauOffen(aendern);
  const a = alle['auswertung'] as AuswertungDaten | undefined;
  if (!a) throw fehler('sonstiges', 'Die Beispieldaten für die Auswertungen fehlen.');
  return { a, start: alle.start };
}

/** Wie `kern::auswertung::Abfrage::schluessel`. */
export function abfrageSchluessel(a: Abfrage): string {
  let s = [a.kennzahl, a.gruppe, a.aufteilung ?? '', a.zeitraum, a.konto ?? '', a.person, a.kategorien.join(','), a.text.trim()].join('|');
  // Schritt 8 · S: nur wenn gesetzt (frühere Namen bleiben gleich).
  if (a.schlagwoerter && a.schlagwoerter.length > 0) s += `|sw=${a.schlagwoerter.join(',')}`;
  if (a.vorjahr) s += '|vorjahr';
  return s;
}

/** Wie `frage_schluessel` in vorschau_daten/auswertung.rs. */
function frageSchluessel(frage: string): string {
  return frage.trim().split(/\s+/).join(' ').toLowerCase().replace(/[?!.]+$/, '').trim();
}

function mitDarstellung(e: AuswertungErgebnis, a: Abfrage): AuswertungErgebnis {
  const kopie = structuredClone(e) as AuswertungErgebnis & { vorschau_csv?: CsvDatei };
  delete kopie.vorschau_csv;
  if (a.darstellung && kopie.darstellungen.some((d) => d.wert === a.darstellung)) {
    kopie.darstellung = a.darstellung;
    kopie.abfrage.darstellung = a.darstellung;
  }
  return kopie;
}

function finden(d: AuswertungDaten, a: Abfrage): AuswertungErgebnis {
  const genau = d.ergebnisse[abfrageSchluessel(a)];
  if (genau) return mitDarstellung(genau, a);
  const werte = Object.values(d.ergebnisse);
  const gleich = (e: AuswertungErgebnis, zeitraum: string) =>
    e.abfrage.kennzahl === a.kennzahl &&
    e.abfrage.gruppe === a.gruppe &&
    (e.abfrage.aufteilung ?? null) === (a.aufteilung ?? null) &&
    e.abfrage.zeitraum === zeitraum &&
    e.abfrage.konto === null &&
    e.abfrage.person === '' &&
    e.abfrage.text === '' &&
    (e.abfrage.schlagwoerter ?? []).length === 0 &&
    Boolean(e.abfrage.vorjahr) === Boolean(a.vorjahr);
  const naechste =
    werte.find((e) => gleich(e, a.zeitraum) && e.abfrage.kategorien.join() === a.kategorien.join()) ??
    werte.find((e) => gleich(e, a.zeitraum) && e.abfrage.kategorien.length === 0) ??
    werte.find((e) => gleich(e, 'dieses_jahr') && e.abfrage.kategorien.length === 0) ??
    werte.find((e) => e.abfrage.kennzahl === a.kennzahl && e.abfrage.zeitraum === 'dieses_jahr');
  if (!naechste) throw fehler('ungueltig', 'Vorschau: Für diese Auswahl liegen keine Beispieldaten vor.');
  const kopie = mitDarstellung(naechste, a);
  kopie.hinweise = [
    {
      ton: 'achtung',
      text: 'Vorschau: Für genau diese Auswahl liegen keine Beispieldaten vor – gezeigt wird die nächstliegende vorbereitete Auswertung. Im Programm rechnet der Kern jede Kombination.',
    },
    ...kopie.hinweise,
  ];
  return kopie;
}

let naechsteId = 900;

// ── Schritt 10 · B2a: Drill-down und „Erklären lassen“ ──────────────────────
// Daten: crates/kern/src/vorschau_daten/drill.rs.

interface DrillDaten {
  ergebnisse: Record<string, DrillErgebnis>;
  belege: Record<string, ErklaerBelege>;
  erklaert: Record<string, Erklaert>;
  erklaert_ki: Record<string, Erklaert>;
}

/** Wie `kern::auswertung::drill::DrillAnfrage::schluessel`. */
export function drillSchluessel(a: DrillAnfrage): string {
  return [a.kennzahl, a.zeitraum, a.konto ?? '', a.person, a.pfad.join('/'), a.von, a.bis, a.vergleich, a.alle ? 'alle' : ''].join('|');
}

const kiNachgespielt = () => new URLSearchParams(window.location.search).get('ki') === '1';
/** Laufende nachgespielte Erklärungen (Kennung → abbrechen). */
const erklaerungen = new Map<number, () => void>();

async function drillDaten(): Promise<DrillDaten> {
  const { daten: alle } = await vorschauOffen();
  const d = alle['drill'] as DrillDaten | undefined;
  if (!d) throw fehler('sonstiges', 'Die Beispieldaten für das Durchsehen fehlen.');
  return d;
}

/**
 * Sucht das vorbereitete Ergebnis. Fehlt genau diese Auswahl, kommt die nächstliegende mit einem
 * ehrlichen Hinweis: erst ohne Konto und Person, dann ohne Vergleich, dann ohne Abschnitt.
 */
function drillFinden(d: DrillDaten, anfrage: DrillAnfrage): DrillErgebnis {
  const a: DrillAnfrage = { ...anfrage, kennzahl: anfrage.kennzahl || 'ausgaben' };
  const genau = d.ergebnisse[drillSchluessel(a)];
  if (genau) return structuredClone(genau);
  const versuche: [DrillAnfrage, string][] = [
    [{ ...a, konto: null, person: '' }, 'ohne Konto und Person'],
    [{ ...a, konto: null, person: '', vergleich: '' }, 'ohne Vergleich'],
    [{ ...a, konto: null, person: '', vergleich: '', von: '', bis: '' }, 'für den ganzen Zeitraum'],
    [{ ...a, konto: null, person: '', vergleich: '', von: '', bis: '', zeitraum: 'dieses_jahr' }, 'für „Dieses Jahr“'],
  ];
  for (const [versuch, was] of versuche) {
    const e = d.ergebnisse[drillSchluessel(versuch)];
    if (!e) continue;
    const kopie = structuredClone(e);
    kopie.hinweise = [
      {
        ton: 'achtung',
        text: `Vorschau: Für genau diese Auswahl liegen keine Beispieldaten vor – gezeigt wird sie ${was}. Im Programm rechnet der Kern jede Kombination.`,
      },
      ...kopie.hinweise,
    ];
    return kopie;
  }
  throw fehler('ungueltig', 'Vorschau: Für diese Auswahl liegen keine Beispieldaten vor.');
}

function belegSchluessel(d: DrillDaten, anfrage: DrillAnfrage): string {
  // Wie der Kern: der Knoten ohne „buchungen“, ohne Vergleich, ohne „alle“ – und so, wie die Anfrage verstanden wurde.
  const pfad = anfrage.pfad.filter((g) => g !== 'buchungen');
  const verstanden = d.ergebnisse[drillSchluessel({ ...anfrage, kennzahl: anfrage.kennzahl || 'ausgaben', pfad, vergleich: '', alle: false })];
  return drillSchluessel({ ...(verstanden?.anfrage ?? anfrage), pfad, vergleich: '', alle: false, konto: null, person: '' });
}

export const antworten: TeilAntworten<AuswertungBefehle> = {
  async auswertung_seite() {
    const { a } = await daten();
    const seite = structuredClone(a.seite);
    // Schritt 10 · R: Titel der Berichte passend zum Szenario (z. B. „Monatsbericht November 2026“).
    seite.ansichten = berichteTitel((await vorschauOffen()).daten, seite.ansichten);
    if (new URLSearchParams(window.location.search).get('ki') === '1') {
      seite.ki_bereit = true;
      seite.ki_hinweis = a.ki_hinweis_an;
    }
    // Die vorbereiteten Fragen zuerst – sie zeigen, wie die KI antwortet.
    seite.beispiele = [...a.vorbereitete_fragen.slice(0, 3), ...seite.beispiele.slice(0, 2)];
    return seite;
  },

  async auswertung_rechnen({ abfrage }) {
    const { a } = await daten();
    return finden(a, abfrage);
  },

  async auswertung_buchungen({ abfrage, spalte, reihe }) {
    const { a } = await daten();
    const b = a.buchungen[`${abfrageSchluessel(abfrage)}#${spalte}#${reihe}`];
    if (!b) {
      throw fehler(
        'ungueltig',
        'Vorschau: Die Buchungen hinter diesem Wert liegen nur für „Dieses Jahr“ und „Dieser Monat“ ohne Filter vor. Im Programm gibt es sie überall.',
      );
    }
    return structuredClone(b);
  },

  async auswertung_drill({ anfrage }) {
    return drillFinden(await drillDaten(), anfrage);
  },

  async auswertung_erklaer_belege({ anfrage }) {
    const d = await drillDaten();
    const b = d.belege[belegSchluessel(d, anfrage)];
    if (!b) {
      throw fehler('ungueltig', 'Vorschau: Die Belege liegen nur für den ganzen Zeitraum und einzelne Monate von „Dieses Jahr“ vor. Im Programm gibt es sie überall.');
    }
    const kopie = structuredClone(b);
    kopie.ki_bereit = kiNachgespielt();
    return kopie;
  },

  async auswertung_erklaeren({ anfrage, kennung }) {
    const d = await drillDaten();
    const k = belegSchluessel(d, anfrage);
    const fest = d.erklaert[k];
    if (!fest) throw fehler('ungueltig', 'Vorschau: Für diesen Wert liegt keine Erklärung vor.');
    if (!kiNachgespielt()) return structuredClone(fest);
    // `?ki=1`: Die KI braucht einen Moment (wie ein lokales Modell) und lässt sich abbrechen.
    const abgebrochen = await new Promise<boolean>((weiter) => {
      const uhr = window.setTimeout(() => weiter(false), Number(new URLSearchParams(window.location.search).get('ki_ms') ?? 900));
      erklaerungen.set(kennung, () => {
        window.clearTimeout(uhr);
        weiter(true);
      });
    });
    erklaerungen.delete(kennung);
    if (abgebrochen) throw fehler('ungueltig', 'Abgebrochen.');
    const mitKi = d.erklaert_ki[k];
    if (mitKi) return structuredClone(mitKi);
    return {
      ...structuredClone(fest),
      grund: 'Vorschau: Für diesen Wert ist keine Antwort der KI vorbereitet – im Programm formuliert sie aus den Belegen.',
    };
  },

  async auswertung_erklaeren_abbrechen({ kennung }) {
    const abbrechen = erklaerungen.get(kennung);
    abbrechen?.();
    return abbrechen !== undefined;
  },

  async auswertung_fragen({ frage }) {
    const { a } = await daten();
    if (frage.trim() === '') throw fehler('ungueltig', 'Bitte eine Frage eingeben, z. B. „Tanken 2026 je Monat“.');
    const antwort = a.fragen[frageSchluessel(frage)];
    if (antwort) return structuredClone(antwort);
    return {
      ergebnis: null,
      quelle: 'stichworte',
      text: 'Vorschau: Für diese Frage liegt keine vorbereitete Antwort vor – im Programm erkennt der Kern Stichworte oder fragt die KI. Probieren Sie eine der Beispielfragen.',
      ton: 'info',
      verstanden: [],
      verworfen: [],
      titel: '',
    };
  },

  async auswertung_speichern({ titel, abfrage }) {
    const { a, start } = await daten(true);
    if (titel.trim() === '') throw fehler('ungueltig', 'Bitte einen Titel für die Kachel eingeben.');
    const id = naechsteId++;
    a.seite.gespeichert.push({ id, titel: titel.trim(), abfrage, auf_start: true });
    const kachel: StartKachel = {
      kennung: `auswertung:${id}`,
      titel: titel.trim(),
      bereich: 'haupt',
      sichtbar: true,
      schluessel: null,
      abfrage,
      zweit_schluessel: null,
      zweit_titel: null,
    };
    start.kacheln.push(kachel);
    return { id, meldung: `„${titel.trim()}“ liegt jetzt auf dem Start. (Vorschau: bis zum Neuladen.)` };
  },

  async auswertung_loeschen({ id }) {
    const { a, start } = await daten(true);
    const g = a.seite.gespeichert.find((x) => x.id === id);
    if (!g) throw fehler('ungueltig', 'Diese Auswertung gibt es nicht.');
    a.seite.gespeichert = a.seite.gespeichert.filter((x) => x.id !== id);
    start.kacheln = start.kacheln.filter((k) => k.kennung !== `auswertung:${id}`);
    return `„${g.titel}“ ist gelöscht und nicht mehr auf dem Start.`;
  },

  async start_anordnung_speichern({ kacheln }: { kacheln: KachelEingabe[] }) {
    const { start, a } = await daten(true);
    const alt = new Map(start.kacheln.map((k) => [k.kennung, k]));
    start.kacheln = kacheln.flatMap((k) => {
      const vorher = alt.get(k.kennung);
      return vorher ? [{ ...vorher, sichtbar: k.sichtbar, bereich: k.bereich }] : [];
    });
    for (const g of a.seite.gespeichert) {
      g.auf_start = start.kacheln.some((k) => k.kennung === `auswertung:${g.id}` && k.sichtbar);
    }
    return `Der Start ist neu angeordnet. ${NUR_VORSCHAU}`;
  },

  async auswertung_csv_speichern({ abfrage }) {
    const { a } = await daten();
    const datei = a.ergebnisse[abfrageSchluessel(abfrage)]?.vorschau_csv;
    if (!datei) {
      throw fehler(
        'ungueltig',
        'Vorschau: Für genau diese Auswahl liegt keine Tabelle vor – nur für die vorbereiteten Auswertungen. Im Programm geht es immer.',
      );
    }
    return herunterladen(datei.dateiname, datei.inhalt, 'text/csv;charset=utf-8');
  },

  async bild_speichern({ titel, art, inhalt }) {
    await daten();
    const name = `${titel.replace(/[\\/:*?"<>|„“]/g, ' ').replace(/\s+/g, ' ').trim() || 'Diagramm'}.${art}`;
    return herunterladen(name, new Uint8Array(inhalt), art === 'svg' ? 'image/svg+xml' : 'image/png');
  },

  async start_anordnung_zuruecksetzen() {
    const { start } = await daten(true);
    const reihenfolge = ['auf_allen_konten', 'frei_bis_eingang', 'monat_uebrig', 'fristen', 'zu_erledigen', 'konten', 'monatsbericht', 'budgets_im_blick', 'aufgefallen'];
    const bereich: Record<string, StartKachel['bereich']> = { zu_erledigen: 'haupt', konten: 'seite', monatsbericht: 'seite', budgets_im_blick: 'seite', aufgefallen: 'haupt' };
    start.kacheln = [...start.kacheln]
      .map((k) => ({ ...k, sichtbar: true, bereich: bereich[k.kennung] ?? (k.kennung.startsWith('auswertung:') ? 'haupt' : 'oben') }))
      .sort((x, y) => {
        const rx = reihenfolge.indexOf(x.kennung);
        const ry = reihenfolge.indexOf(y.kennung);
        return (rx < 0 ? 99 : rx) - (ry < 0 ? 99 : ry);
      });
    return 'Der Start zeigt wieder alle Kacheln an ihrem gewohnten Platz.';
  },
};
