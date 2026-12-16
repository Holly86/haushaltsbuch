// Vorschau-Antworten von Schritt 10 · R Berichte (ohne Programmkern).
// Daten: crates/kern/src/vorschau_daten/berichte.rs. Die Vorschau rechnet nichts: Sie zeigt die
// fertigen Berichte des Kerns. `&szenario=dezember` zeigt den 16.12.2026 (Monatsbericht ungelesen,
// Budget wird überschritten, Jahresrückblick mit Vorjahr).
//
// ?ki=1 spielt die KI nach: Der Begleittext wird nach kurzer Wartezeit „geschrieben“ – beim
// Jahresrückblick ein geprüfter Text der KI, beim Monatsbericht eine verworfene Antwort (fester
// Textbaustein mit Grund). Beides stammt aus dem Kern mit einer Attrappe.

import type { Begleittext, BerichteBefehle, Jahresrueckblick, Monatsbericht } from '../vertrag/berichte';
import type { FertigeAnsicht } from '../vertrag/auswertung';
import { fehler, vorschauOffen, type TeilAntworten, type VorschauDaten } from '../vorschau';
import { aufgabenEntfernen } from './aufgaben';
import { herunterladen, type CsvDatei } from './buchungen';

interface BerichteDaten {
  standard_jahr: string;
  jahre: Record<string, Jahresrueckblick>;
  standard_monat: string | null;
  monate: Record<string, Monatsbericht>;
  csv: Record<string, CsvDatei>;
  ansichten: { kennung: string; titel: string }[];
  /** Nachgespielte Begleittexte je „art:zeitraum“. */
  ki: Record<string, Begleittext>;
}

function aus(alle: VorschauDaten): BerichteDaten {
  const b = alle['berichte'] as BerichteDaten | undefined;
  if (!b) throw fehler('sonstiges', 'Die Beispieldaten für die Berichte fehlen.');
  return b;
}

async function daten(aendern = false): Promise<{ b: BerichteDaten; alle: VorschauDaten }> {
  const { daten: alle } = await vorschauOffen(aendern);
  return { b: aus(alle), alle };
}

const kiAn = () => new URLSearchParams(window.location.search).get('ki') === '1';

/** In dieser Sitzung „geschriebene“ Texte. */
const geschrieben = new Map<string, Begleittext>();

function mitText<T extends { text: Begleittext; leer: string | null }>(bericht: T, schluessel: string): T {
  const kopie = structuredClone(bericht);
  const fertig = geschrieben.get(schluessel);
  if (fertig) kopie.text = structuredClone(fertig);
  else if (kiAn() && !kopie.leer) {
    kopie.text.ki_bereit = true;
    kopie.text.schreiben_faellig = true;
    kopie.text.hinweis = 'Fester Text – die KI hat noch nichts dazu geschrieben.';
  }
  return kopie;
}

/** Titel der Berichte in der Liste „Fertige Ansichten“ passend zum Szenario. */
export function berichteTitel(alle: VorschauDaten, ansichten: FertigeAnsicht[]): FertigeAnsicht[] {
  const b = alle['berichte'] as BerichteDaten | undefined;
  if (!b) return ansichten;
  return ansichten.map((a) => {
    const titel = a.bericht ? b.ansichten.find((x) => x.kennung === a.kennung)?.titel : undefined;
    return titel ? { ...a, titel } : a;
  });
}

export const antworten: TeilAntworten<BerichteBefehle> = {
  async bericht_jahr({ jahr }) {
    const { b } = await daten();
    const wahl = jahr === null ? b.standard_jahr : String(jahr);
    const r = b.jahre[wahl];
    if (!r) throw fehler('ungueltig', 'Vorschau: Für dieses Jahr liegt kein Rückblick vor.');
    return mitText(r, `jahr:${wahl}`);
  },

  async bericht_monat({ monat }) {
    const { b } = await daten();
    const wahl = monat ?? b.standard_monat;
    const m = wahl ? b.monate[wahl] : undefined;
    if (!m || !wahl) throw fehler('ungueltig', 'Vorschau: Für diesen Monat liegt kein Bericht vor.');
    return mitText(m, `monat:${wahl}`);
  },

  async bericht_monat_gelesen({ monat }) {
    const { b, alle } = await daten(true);
    const m = b.monate[monat];
    if (m) m.ungelesen = false;
    if (alle.start.berichte?.monatsbericht?.monat === monat) alle.start.berichte.monatsbericht.ungelesen = false;
    // Der Punkt in „Zu erledigen“ verschwindet (nachgespielt, wie im Kern).
    await aufgabenEntfernen('berichte.monat');
    return null;
  },

  async bericht_text_schreiben({ art, zeitraum, neu }) {
    const { b } = await daten(true);
    const schluessel = `${art}:${zeitraum}`;
    const bisher = geschrieben.get(schluessel);
    if (bisher && !neu) return structuredClone(bisher);
    const vorbereitet = b.ki[schluessel];
    if (!kiAn() || !vorbereitet) {
      throw fehler('ungueltig', 'Vorschau: Die KI ist hier aus. Mit „&ki=1“ zeigt die Vorschau einen nachgespielten Begleittext.');
    }
    // Wie ein lokales Modell: Es dauert einen Moment.
    await new Promise((fertig) => window.setTimeout(fertig, 400));
    geschrieben.set(schluessel, vorbereitet);
    return structuredClone(vorbereitet);
  },

  async bericht_csv_speichern({ art, zeitraum }) {
    const { b } = await daten();
    const datei = b.csv[`${art}:${zeitraum}`];
    if (!datei) throw fehler('ungueltig', 'Vorschau: Für diesen Bericht liegt keine Tabelle vor.');
    return herunterladen(datei.dateiname, datei.inhalt, 'text/csv;charset=utf-8');
  },
};
