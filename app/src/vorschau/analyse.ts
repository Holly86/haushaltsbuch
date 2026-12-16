// Vorschau-Antworten von Schritt 10 · I: Kachel „Aufgefallen“ (ohne Programmkern).
// Daten: crates/kern/src/vorschau_daten/analyse.rs. Die Vorschau rechnet nichts: Sie zeigt die
// fertigen Ansichten des Kerns – vor dem Lauf, nach dem Lauf ohne KI und (im Szenario) mit den
// Texten einer nachgespielten KI.
//
//   (ohne Angabe)                 Beispielhaushalt: der Lauf ist schon gewesen, feste Texte
//   &szenario=aufgefallen         mehrere Arten von Funden; die Analyse läuft kurz, dann stehen
//                                 die Texte der KI da
//   &szenario=aufgefallen&aufgefallen=laeuft   bleibt im Lauf stehen (Fortschritt)
//   &szenario=aufgefallen&aufgefallen=ohne     ohne KI: feste Texte, Reihenfolge nach Gewicht
import type { AnalyseBefehle, AufgefallenAnsicht, FundZeile } from '../vertrag/analyse';
import type { AuswertungErgebnis } from '../vertrag/auswertung';
import { fehler, vorschauOffen, type TeilAntworten, type VorschauDaten } from '../vorschau';

interface AufgefallenDaten {
  vorher: AufgefallenAnsicht;
  ohne_ki: AufgefallenAnsicht;
  mit_ki: AufgefallenAnsicht | null;
  /** Auswertungen hinter „Ansehen →“ und den Themen, je unter dem Namen ihrer Abfrage. */
  ergebnisse: Record<string, AuswertungErgebnis>;
}

/** Was die Kachel in dieser Sitzung gerade zeigt (nach Lauf und Rückmeldungen). */
let stand: AufgefallenAnsicht | null = null;
/** Ausgeblendete Funde, für „Rückgängig“. */
const ausgeblendet = new Map<string, { fund: FundZeile; stelle: number }>();
let eingehaengt = false;

const wahl = () => new URLSearchParams(window.location.search).get('aufgefallen');

function aus(alle: VorschauDaten): AufgefallenDaten {
  const d = alle['aufgefallen'] as AufgefallenDaten | undefined;
  if (!d) throw fehler('sonstiges', 'Die Beispieldaten für „Aufgefallen“ fehlen.');
  if (!eingehaengt) {
    // Die Auswertungen hinter den Sprüngen stehen der Vorschau der Auswertungen zur Verfügung.
    const auswertung = alle['auswertung'] as { ergebnisse?: Record<string, AuswertungErgebnis> } | undefined;
    if (auswertung?.ergebnisse) {
      for (const [name, ergebnis] of Object.entries(d.ergebnisse)) auswertung.ergebnisse[name] ??= ergebnis;
    }
    eingehaengt = true;
  }
  return d;
}

/** Nach dem Lauf: mit den Texten der KI, wenn es sie in diesen Daten gibt und nicht „ohne“ gewählt ist. */
function nachLauf(d: AufgefallenDaten): AufgefallenAnsicht {
  return structuredClone(d.mit_ki && wahl() !== 'ohne' ? d.mit_ki : d.ohne_ki);
}

function funde(n: number): string {
  return n === 0 ? 'nichts aufgefallen' : n === 1 ? '1 Fund' : `${n} Funde`;
}

/** Die Zeile „… · n Funde“ nach einer Rückmeldung (der Text davor bleibt der des Kerns). */
function zeileAnpassen(a: AufgefallenAnsicht): void {
  const anzahl = a.funde.reduce((summe, f) => summe + 1 + f.zusammen.length, 0);
  a.zeile = a.zeile.replace(/· [^·]*$/, `· ${funde(anzahl)}`);
  a.sichtbar = Math.min(4, a.funde.length);
}

export const antworten: TeilAntworten<AnalyseBefehle> = {
  async analyse_ansicht() {
    const { daten } = await vorschauOffen();
    const d = aus(daten);
    if (stand) return structuredClone(stand);
    // Andere Szenarien spielen einen anderen Tag oder Haushalt: Die Funde des Beispielhaushalts
    // passten dort nicht – ehrlich leer statt falscher Zahlen.
    const szenario = new URLSearchParams(window.location.search).get('szenario');
    if (szenario && szenario !== 'aufgefallen') {
      stand = {
        ...structuredClone(d.vorher),
        lauf_faellig: false,
        leer: 'Vorschau: Für dieses Szenario liegen keine Funde vor (siehe „&szenario=aufgefallen“).',
      };
      return structuredClone(stand);
    }
    // Mit nachgespielter KI beginnt die Vorschau vor dem Lauf – die Kachel stößt ihn an.
    if (d.mit_ki && wahl() !== 'ohne') return structuredClone(d.vorher);
    stand = structuredClone(d.ohne_ki);
    return structuredClone(stand);
  },

  async analyse_laufen() {
    const { daten } = await vorschauOffen(true);
    const d = aus(daten);
    if (wahl() === 'laeuft') {
      // Bleibt im Lauf stehen, um den Fortschritt zu zeigen.
      await new Promise(() => undefined);
    }
    // Wie ein lokales Modell: Es dauert einen Moment.
    await new Promise((fertig) => window.setTimeout(fertig, 600));
    stand = nachLauf(d);
    ausgeblendet.clear();
    return structuredClone(stand);
  },

  async analyse_rueckmelden({ schluessel, was }) {
    const { daten } = await vorschauOffen(true);
    const d = aus(daten);
    stand ??= nachLauf(d);
    let meldung = '';
    if (was === 'zurueck') {
      const alt = ausgeblendet.get(schluessel);
      if (!alt) throw fehler('ungueltig', 'Diesen Fund gibt es nicht mehr.');
      stand.funde.splice(Math.min(alt.stelle, stand.funde.length), 0, alt.fund);
      ausgeblendet.delete(schluessel);
      meldung = 'Der Fund steht wieder da.';
    } else {
      const stelle = stand.funde.findIndex((f) => f.schluessel === schluessel);
      const fund = stand.funde[stelle];
      if (!fund) throw fehler('ungueltig', 'Diesen Fund gibt es nicht mehr.');
      if (was === 'gesehen') {
        fund.status = 'gesehen';
      } else {
        stand.funde.splice(stelle, 1);
        ausgeblendet.set(schluessel, { fund, stelle });
        meldung =
          was === 'spaeter'
            ? 'Ausgeblendet bis 07.12.2026.'
            : `Ausgeblendet. Funde der Art „${fund.art_titel}“ stehen künftig weiter unten.`;
      }
    }
    zeileAnpassen(stand);
    if (stand.funde.length === 0) stand.leer = 'Zurzeit fällt nichts auf – keine Ausreißer, keine nahende Frist, keine ungewöhnliche Prognose.';
    else stand.leer = null;
    return { meldung, ansicht: structuredClone(stand) };
  },
};
