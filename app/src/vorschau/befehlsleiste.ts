// Vorschau-Antworten von Schritt 10 · B2b: Befehlsleiste (ohne Programmkern).
// Daten: crates/kern/src/vorschau_daten/befehlsleiste.rs – fertige Ergebnisse des Kerns für
// erfundene Eingaben (Liste, Erkennen an Stichworten, Antworten „mit KI“, Vorschauen, Meldungen).
// Die Vorschau sucht nur nach und merkt sich für diese Sitzung, was „übernommen“ wurde; sie
// rechnet und prüft nichts. Für Eingaben ohne vorbereitetes Ergebnis geht es – wie im Programm bei
// einer Frage – weiter an den Assistenten.
//
// ?ki=1 spielt „KI eingeschaltet“ (mit kurzem Warten wie beim Assistenten, &tempo=schnell kürzt).

import type {
  BefehlAntwort,
  BefehlAusgefuehrt,
  BefehlsleisteBefehle,
  BefehlsListe,
  BefehlVorschau,
  BefehlVorschlag,
} from '../vertrag/befehlsleiste';
import { fehler, vorschauOffen, type TeilAntworten } from '../vorschau';
import { wartenAufKi } from './assistent';

interface Daten {
  liste: BefehlsListe;
  vorschlaege: Record<string, BefehlVorschlag[]>;
  ohne: Record<string, BefehlAntwort>;
  ki: Record<string, BefehlAntwort>;
  vorschauen: Record<string, BefehlVorschau>;
  ausgefuehrt: Record<string, BefehlAusgefuehrt>;
}

async function daten(): Promise<Daten> {
  const { daten: alle } = await vorschauOffen();
  const d = alle['befehlsleiste'] as Daten | undefined;
  if (!d) throw fehler('sonstiges', 'Die Beispieldaten für die Befehlsleiste fehlen.');
  return d;
}

function kiAn(): boolean {
  return new URLSearchParams(window.location.search).get('ki') === '1';
}

/** Wie `schluessel` in vorschau_daten/befehlsleiste.rs. */
function schluessel(text: string): string {
  return text.trim().split(/\s+/).join(' ').toLowerCase().replace(/[?!.]+$/, '').trim();
}

/** Wie `befehl_schluessel` dort: Namen sortiert. */
function befehlSchluessel(befehl: string, parameter: Record<string, string>): string {
  return [befehl, ...Object.keys(parameter).sort().map((k) => `${k}=${parameter[k] ?? ''}`)].join('|');
}

/** In dieser Sitzung „übernommene“ Läufe (für „Rückgängig“ und „So ist es schon“). */
const laeufe = new Map<number, { schluessel: string; text: string; zurueck: boolean }>();
let laufNummer = 0;

function schonUebernommen(s: string): boolean {
  return [...laeufe.values()].some((l) => l.schluessel === s && !l.zurueck);
}

const KEINE: BefehlAntwort = { vorschlag: null, vorschau: null, schritte: [], quelle: 'stichworte' };

export const antworten: TeilAntworten<BefehlsleisteBefehle> = {
  async befehl_liste() {
    return structuredClone((await daten()).liste);
  },

  async befehl_vorschlagen({ text }) {
    const d = await daten();
    const vorbereitet = d.vorschlaege[schluessel(text)];
    if (vorbereitet) return structuredClone(vorbereitet);
    // Sonst nur, was die Liste ohne Rechnen hergibt: ein genauer Seitentitel („Monatsabschluss“).
    const s = schluessel(text);
    if (s === '') return [];
    return structuredClone(d.liste.fertig.filter((v) => v.befehl === 'gehe_zu' && v.titel.toLowerCase().endsWith(`› ${s}`)).slice(0, 6));
  },

  async befehl_fragen({ text, kennung }) {
    const d = await daten();
    const s = schluessel(text);
    if (!kiAn()) return structuredClone(d.ohne[s] ?? KEINE);
    const vorbereitet = d.ki[s];
    if (!vorbereitet) return structuredClone(KEINE);
    const ok = await wartenAufKi(kennung);
    if (!ok) return structuredClone(d.ohne[s] ?? KEINE);
    return structuredClone(vorbereitet);
  },

  async befehl_pruefen({ befehl, parameter }) {
    const d = await daten();
    const s = befehlSchluessel(befehl, parameter);
    const alle = [...d.liste.fertig, ...Object.values(d.vorschlaege).flat()];
    const v = alle.find((x) => x.befehl === befehl && befehlSchluessel(x.befehl, x.parameter) === s);
    if (!v) {
      throw fehler(
        'ungueltig',
        'Vorschau ohne Programmkern: Für diese Angaben liegt kein vorbereitetes Ergebnis vor. Im Programm prüft der Kern jede Eingabe.',
      );
    }
    return structuredClone(v);
  },

  async befehl_vorschau({ befehl, parameter }) {
    const d = await daten();
    const s = befehlSchluessel(befehl, parameter);
    const v = d.vorschauen[s];
    if (!v) {
      throw fehler(
        'ungueltig',
        'Vorschau ohne Programmkern: Für diese Angaben liegt kein vorbereitetes Ergebnis vor. Im Programm rechnet der Kern die Vorschau für jede Eingabe.',
      );
    }
    const kopie = structuredClone(v);
    if (schonUebernommen(s) && kopie.uebernehmbar) {
      kopie.uebernehmbar = false;
      kopie.achtung = 'Das ist in dieser Vorschau schon übernommen.';
    }
    return kopie;
  },

  async befehl_ausfuehren({ befehl, parameter }) {
    const d = await daten();
    const s = befehlSchluessel(befehl, parameter);
    const a = d.ausgefuehrt[s];
    if (!a || schonUebernommen(s)) throw fehler('ungueltig', 'Dieser Befehl lässt sich so nicht ausführen.');
    laufNummer += 1;
    laeufe.set(laufNummer, { schluessel: s, text: a.text, zurueck: false });
    return { ...structuredClone(a), lauf_id: laufNummer };
  },

  async befehl_zuruecknehmen({ lauf }) {
    const l = laeufe.get(lauf);
    if (!l) throw fehler('ungueltig', 'Diesen Lauf gibt es nicht.');
    if (l.zurueck) throw fehler('ungueltig', 'Das ist schon zurückgenommen.');
    l.zurueck = true;
    return `Zurückgenommen: ${l.text}`;
  },
};
