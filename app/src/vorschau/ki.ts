// Vorschau-Antworten von P5 für den Browser (ohne Programmkern).
// Daten: vorschauDaten()['<schlüssel>'] – erzeugt in crates/kern/src/vorschau_daten/ki.rs.
// Änderungen werden nur für die Dauer der Vorschau nachgespielt; gesendet wird nie etwas.

import type {
  KiAnsicht,
  KiArbeitAnzeige,
  KiArbeitEnde,
  KiArbeitMeldung,
  KiBefehle,
  KiNeueKategorie,
  KiProbe,
  KiRueckfragen,
  KiNachEinlesen,
  KiSchaetzung,
  KiSprung,
  KiVorbereitet,
} from '../vertrag/ki';
import type { AufgabeAnzeige } from '../vertrag/aufgaben';
import { aufgabeHinzufuegen } from './aufgaben';
import { fehler, vorschauOffen, type TeilAntworten } from '../vorschau';

let stand: KiAnsicht | null = null;

// ── Schritt 7 · K: nachgespielter Lauf „Kategorien vergeben“ ──
// Der Kern hat den Lauf an einer Kopie des Beispielhaushalts schon einmal mit einer Attrappe
// durchgespielt (vorschau_daten/ki.rs → `ki_lauf`). Hier werden seine Stände nacheinander als
// dasselbe Ereignis gemeldet, das im Programm aus dem Hintergrund-Faden kommt.
// Adresse: `&tempo=schnell` (Tests) oder `&tempo=halt` (bleibt beim Warten auf das Modell stehen).

/** Ereignis im Browser; im Programm heißt es `ki-arbeit` und kommt vom Programmfenster. */
export const KI_ARBEIT_EREIGNIS = 'hhb-ki-arbeit';

interface Lauf {
  staende: KiArbeitAnzeige[];
  ende: KiArbeitEnde;
  rueckfragen: KiRueckfragen;
  neue_kategorien: KiNeueKategorie[];
  hinweis: string;
  /** Zählzeile und „Offenes vorbereiten“ der Kopie mit eingeschalteter KI (aus dem Kern). */
  ohne_kategorie_text: string;
  vorbereiten: KiAnsicht['vorbereiten'];
}

let laufend: { anzeige: KiArbeitAnzeige; uhr: number | null; abbrechen: boolean } | null = null;
let rueckfragen: KiRueckfragen | null = null;

function senden(meldung: KiArbeitMeldung) {
  window.dispatchEvent(new CustomEvent<KiArbeitMeldung>(KI_ARBEIT_EREIGNIS, { detail: meldung }));
}

function tempo(): 'normal' | 'schnell' | 'halt' {
  const t = new URLSearchParams(window.location.search).get('tempo');
  return t === 'schnell' || t === 'halt' ? t : 'normal';
}

async function rueckfragenStand(): Promise<KiRueckfragen> {
  const { daten } = await vorschauOffen();
  rueckfragen ??= structuredClone(daten['ki_rueckfragen'] as KiRueckfragen);
  return rueckfragen;
}

function beenden(ende: KiArbeitEnde, sprung: KiSprung | null = null) {
  if (laufend?.uhr) window.clearTimeout(laufend.uhr);
  laufend = null;
  senden({ laeuft: false, anzeige: null, ende, sprung });
}

function abspielen(lauf: Lauf, a: KiAnsicht) {
  laufAbspielen(lauf.staende, lauf.ende, () => {
    // Fertig: Rückfragen und neue Kategorien wie nach dem Lauf im Kern.
    rueckfragen = structuredClone(lauf.rueckfragen);
    a.rueckfragen = lauf.rueckfragen.fragen.length;
    a.rueckfragen_text = lauf.rueckfragen.titel + '.';
    a.neue_kategorien = structuredClone(lauf.neue_kategorien);
  });
}

/**
 * Spielt einen vom Kern aufgezeichneten Lauf ab (Stände nacheinander, am Ende das Ergebnis).
 * Schritt 7 · V: auch für „Vorschläge einordnen“ – `amEnde` übernimmt dessen Ergebnis, bevor
 * die Meldung kommt. Läuft schon etwas, gibt es denselben Fehler wie im Programm.
 */
export function laufAbspielen(
  staende: KiArbeitAnzeige[],
  ende: KiArbeitEnde,
  amEnde: () => void,
  sprung: KiSprung | null = null,
): KiArbeitAnzeige {
  if (laufend) {
    throw fehler('ungueltig', 'Die KI arbeitet schon an etwas. Bitte warten, bis es fertig ist, oder unten rechts „Abbrechen“ wählen.');
  }
  const modus = tempo();
  const takt = modus === 'schnell' ? 40 : 700;
  let i = 0;
  const weiter = () => {
    if (!laufend) return;
    if (laufend.abbrechen) {
      beenden({
        titel: ende.titel,
        text: 'Abgebrochen – was bis dahin zugeordnet war, bleibt. (Vorschau: nachgespielt, es wurde nichts gespeichert.)',
        ton: 'achtung',
        rueckfragen: 0,
      });
      return;
    }
    if (i >= staende.length) {
      amEnde();
      beenden(structuredClone(ende), sprung);
      return;
    }
    const jetzt = staende[i] as KiArbeitAnzeige;
    laufend.anzeige = jetzt;
    senden({ laeuft: true, anzeige: jetzt, ende: null });
    // „halt“: beim Warten auf das Modell (nach zwei Sekunden) stehen bleiben.
    if (modus === 'halt' && jetzt.wartezeit.endsWith('seit 2 s')) {
      laufend.uhr = null;
      return;
    }
    i += 1;
    laufend.uhr = window.setTimeout(weiter, takt);
  };
  const neu = { anzeige: staende[0] as KiArbeitAnzeige, uhr: null as number | null, abbrechen: false };
  laufend = neu;
  neu.uhr = window.setTimeout(weiter, 0);
  return structuredClone(neu.anzeige);
}

async function ansicht(aendern = false): Promise<KiAnsicht> {
  const { daten, zustand } = await vorschauOffen(aendern);
  if (!stand) {
    stand = structuredClone(daten['ki_ansicht'] as KiAnsicht);
    angleichen(stand, daten);
  }
  stand.nur_lesen = zustand.nur_lesen;
  return stand;
}

/**
 * Ist die (nachgespielte) KI bereit, gelten Zählzeile und „Offenes vorbereiten“ der
 * Kopie, an der der Kern Schätzung und Lauf aufgezeichnet hat – sonst die des Beispielhaushalts. So
 * widersprechen sich die Sätze im selben Kasten nicht („1 Buchung“ neben „12 Buchungen“, „Die KI ist aus“).
 */
function angleichen(a: KiAnsicht, daten: Record<string, unknown>) {
  const lauf = daten['ki_lauf'] as Lauf;
  const beispiel = daten['ki_ansicht'] as KiAnsicht;
  const quelle = a.anbindung.bereit ? lauf : beispiel;
  a.ohne_kategorie_text = quelle.ohne_kategorie_text;
  a.vorbereiten = structuredClone(quelle.vorbereiten);
}

// ── Schritt 8 · E: nachgespielter Lauf nach dem Einlesen ──
// Der Kern hat an einer Kopie des Beispielhaushalts einen erfundenen Auszug eingelesen und den Lauf
// mit einer Attrappe aufgezeichnet (vorschau_daten/nach_einlesen.rs). Ist die KI hier bereit
// (`&szenario=einlesen` bzw. `&szenario=einlesen_fragen`), spielt „Auszug einlesen“ im Eingang ihn ab:
// automatisch → Statusanzeige und Meldung mit Sprung; nur fragen → Aufgabe in „Zu erledigen“.

interface NachEinlesenLauf {
  staende: KiArbeitAnzeige[];
  ende: KiArbeitEnde;
  sprung: KiSprung | null;
  nach_einlesen: KiNachEinlesen;
  rueckfragen: KiRueckfragen;
  aufgabe: AufgabeAnzeige | null;
  fragen_wartend: KiNachEinlesen;
}

async function nachEinlesenLauf(): Promise<NachEinlesenLauf> {
  const { daten } = await vorschauOffen();
  return daten['ki_nach_einlesen_lauf'] as NachEinlesenLauf;
}

/**
 * Wie `kern::ki::nach_einlesen::modus`/`ansicht`: Modus aus Wahl und Preisen, Status und Satz. Die
 * Sätze stammen aus dem Kern (Beispielhaushalt bzw. die Szenarien `einlesen` und `einlesen_fragen`).
 */
function nachEinlesenAngleichen(a: KiAnsicht, daten: Record<string, unknown>) {
  const n = a.nach_einlesen;
  const wert = n.wahl.find((w) => w.gewaehlt)?.kennung ?? 'standard';
  const kostenlos = a.anbindung.kostenlos;
  n.modus = wert === 'standard' ? (kostenlos ? 'automatisch' : 'fragen') : (wert as KiNachEinlesen['modus']);
  const kurz = n.modus === 'fragen' ? 'nur fragen' : n.modus;
  n.status = !a.anbindung.bereit
    ? 'KI aus'
    : wert === 'standard'
      ? `${kurz} (${kostenlos ? 'kostenloses Modell' : 'Anbieter mit Kosten'})`
      : kurz;
  const quelle = (name: string) =>
    ((daten[name] as { ki_ansicht?: KiAnsicht } | undefined)?.ki_ansicht ?? (daten['ki_ansicht'] as KiAnsicht)).nach_einlesen;
  const von = !a.anbindung.bereit
    ? (daten['ki_ansicht'] as KiAnsicht).nach_einlesen
    : n.modus === 'automatisch'
      ? quelle('szenario_einlesen')
      : n.modus === 'fragen'
        ? quelle('szenario_einlesen_fragen')
        : null;
  const aus = n.wahl.find((w) => w.kennung === 'aus')?.text ?? n.text;
  n.text = von ? von.text : aus;
  n.kurz = von ? von.kurz : aus;
}

/** Den aufgezeichneten Lauf abspielen (auch nach „Jetzt einordnen“ in „Zu erledigen“). */
export async function nachEinlesenStarten(): Promise<void> {
  const a = await ansicht();
  const lauf = await nachEinlesenLauf();
  if (laufend) return;
  laufAbspielen(
    lauf.staende,
    lauf.ende,
    () => {
      rueckfragen = structuredClone(lauf.rueckfragen);
      a.rueckfragen = lauf.rueckfragen.fragen.length;
      a.rueckfragen_text = lauf.rueckfragen.titel + '.';
      a.nach_einlesen = { ...structuredClone(lauf.nach_einlesen), wahl: a.nach_einlesen.wahl, status: a.nach_einlesen.status, modus: a.nach_einlesen.modus, text: a.nach_einlesen.text };
    },
    lauf.sprung,
  );
}

/** Nach einem (nachgespielten) Einlesen: wie `kern::ki::nach_einlesen::pruefen`. */
export async function nachEinlesen(): Promise<void> {
  const a = await ansicht();
  if (!a.anbindung.bereit || a.nach_einlesen.modus === 'aus') return;
  if (a.nach_einlesen.modus === 'automatisch') {
    await nachEinlesenStarten();
    return;
  }
  const lauf = await nachEinlesenLauf();
  if (lauf.aufgabe) {
    await aufgabeHinzufuegen(structuredClone(lauf.aufgabe));
    a.nach_einlesen.wartend = lauf.fragen_wartend.wartend;
  }
}

const NUR_VORSCHAU = 'Vorschau: Im Browser gibt es keine Verbindung zu einem KI-Anbieter. Es wurde nichts gesendet.';

export const antworten: TeilAntworten<KiBefehle> = {
  async ki_ansicht() {
    return structuredClone(await ansicht());
  },

  async ki_einstellung_setzen(args) {
    const a = await ansicht(true);
    const { schluessel, wert } = args;
    if (schluessel === 'ki.aktiv') {
      a.anbindung.aktiv = wert === 'ja';
    } else if (schluessel === 'ki.vorlage') {
      // Nachgespielt wie ki::vorlage_anwenden im Kern.
      if (wert === 'lokal') {
        if (!a.anbindung.adresse.startsWith('http://')) a.anbindung.adresse = 'http://localhost:11434/v1';
        if (Number(a.anbindung.zeitlimit_sekunden) < 300) a.anbindung.zeitlimit_sekunden = '300';
        a.anbindung.preis_eingabe = '0';
        a.anbindung.preis_ausgabe = '0';
      } else {
        if (a.anbindung.adresse.startsWith('http://')) a.anbindung.adresse = 'https://api.openai.com/v1';
        if (a.anbindung.zeitlimit_sekunden === '300') a.anbindung.zeitlimit_sekunden = '60';
        if (a.anbindung.preis_eingabe === '0' && a.anbindung.preis_ausgabe === '0') {
          a.anbindung.preis_eingabe = '50';
          a.anbindung.preis_ausgabe = '200';
        }
      }
    } else if (schluessel === 'ki.nach_einlesen') {
      // Schritt 8 · E: Die Wahl merken; Modus und Sätze gleicht `nachEinlesenAngleichen` an.
      if (!a.nach_einlesen.wahl.some((w) => w.kennung === wert)) {
        throw fehler('ungueltig', 'Bitte eine der Möglichkeiten wählen.');
      }
      a.nach_einlesen.wahl = a.nach_einlesen.wahl.map((w) => ({ ...w, gewaehlt: w.kennung === wert }));
    } else if (schluessel === 'ki.analyse') {
      // Schritt 10 · I
      a.analyse.aktiv = wert === 'an';
    } else if (schluessel === 'ki.analyse_bei_kosten') {
      a.analyse.bei_kosten = wert === 'ja';
    } else if (
      schluessel === 'ki.stapel_gruppen' ||
      schluessel === 'ki.stapel_gruppen_lokal' ||
      schluessel === 'ki.neue_kategorien'
    ) {
      // Die Werte zeigt die Einstellung selbst (an ihrem Ort); hier ändert sich nichts.
    } else if (schluessel === 'ki.adresse') {
      const privat =
        /^http:\/\/(localhost|127\.\d+\.\d+\.\d+|10\.\d+\.\d+\.\d+|192\.168\.\d+\.\d+|172\.(1[6-9]|2\d|3[01])\.\d+\.\d+|[a-z0-9-]+|[a-z0-9.-]+\.(local|lan|home\.arpa|fritz\.box|internal))([:/]|$)/i;
      if (!/^https:\/\/.+/.test(wert.trim()) && !privat.test(wert.trim())) {
        throw fehler(
          'ungueltig',
          'Die Adresse muss mit https:// beginnen – oder ein Dienst auf diesem PC bzw. im eigenen Netz sein, z. B. http://localhost:11434/v1 oder http://192.168.178.20:11434/v1.',
        );
      }
      a.anbindung.adresse = wert.trim();
    } else if (schluessel === 'ki.modell') {
      a.anbindung.modell = wert.trim();
    } else if (schluessel === 'ki.schluessel') {
      a.anbindung.schluessel_eingetragen = wert.trim() !== '';
    } else if (schluessel === 'ki.schwaerzen_fallback') {
      a.schwaerzen.fallbacks = a.schwaerzen.fallbacks.map((f) => ({ ...f, gewaehlt: f.kennung === wert }));
    } else if (schluessel === 'ki.anschrift') {
      a.schwaerzen.anschrift = wert;
    } else if (schluessel === 'ki.schwaerzen_begriffe') {
      a.schwaerzen.begriffe = wert;
    } else if (schluessel === 'ki.monatsbudget') {
      // Der fertige Betragstext kommt nur aus dem Kern; die Vorschau lässt das Budget stehen.
    } else if (!/^\d+$/.test(wert.trim())) {
      throw fehler('ungueltig', 'Bitte eine ganze Zahl eingeben.');
    } else if (schluessel === 'ki.preis_eingabe_cent_je_million') {
      a.anbindung.preis_eingabe = wert.trim();
    } else if (schluessel === 'ki.preis_ausgabe_cent_je_million') {
      a.anbindung.preis_ausgabe = wert.trim();
    } else if (schluessel === 'ki.zeitlimit_sekunden') {
      a.anbindung.zeitlimit_sekunden = wert.trim();
    } else if (schluessel === 'ki.schritte_tage') {
      // Die Liste selbst stellt nur der Kern zusammen; die Vorschau merkt sich die Wahl.
      a.schritte.tage = wert.trim();
    }
    const an = a.anbindung;
    an.lokal = an.adresse.startsWith('http://');
    an.kostenlos = an.preis_eingabe === '0' && an.preis_ausgabe === '0';
    an.art_text = an.lokal ? 'Lokales Modell (auf diesem PC oder im eigenen Netz)' : 'Anbieter im Internet';
    an.bereit = an.aktiv && an.modell !== '' && (an.schluessel_eingetragen || an.lokal);
    an.zustand = !an.aktiv ? 'aus' : an.modell === '' ? 'Modell fehlt' : !an.bereit ? 'Schlüssel fehlt' : 'bereit';
    // Satz wie im Kern (ki::ansicht), ohne Budget-Fall (die Vorschau sendet nie etwas).
    a.hinweis = !an.aktiv
      ? 'Die KI ist aus. Alles Rechnen läuft weiter; was das Programm nicht selbst erkennt, kommt als Rückfrage.'
      : !an.bereit
        ? 'Die KI ist eingeschaltet, aber noch nicht bereit. Bis dahin kommt Unklares als Rückfrage.'
        : 'Die KI ist bereit. Vor jedem Senden wird auf diesem PC geschwärzt.';
    an.ton = !an.aktiv ? 'neutral' : an.bereit ? 'gut' : 'achtung';
    angleichen(a, (await vorschauOffen()).daten);
    nachEinlesenAngleichen(a, (await vorschauOffen()).daten);
    return structuredClone(a);
  },

  async ki_voreinstellung_waehlen(args) {
    const a = await ansicht(true);
    const steuerlich = ['betriebsausgabe', 'forderung'];
    const heikel = ['nebenkosten', 'kontoauszug'];
    a.voreinstellungen = a.voreinstellungen.map((v) => ({ ...v, gewaehlt: v.kennung === args.kennung }));
    a.aktionen = a.aktionen.map((x) => {
      const fragen =
        heikel.includes(x.kennung) ? args.kennung !== 'mutig' : args.kennung === 'vorsichtig' && steuerlich.includes(x.kennung);
      // Schritt 7: Kategorien ab 50 % (vorsichtig 75 %), wie im Kern.
      const prozent =
        x.kennung === 'kategorie'
          ? args.kennung === 'vorsichtig'
            ? 75
            : 50
          : heikel.includes(x.kennung)
            ? 90
            : args.kennung === 'vorsichtig'
              ? 97
              : args.kennung === 'mutig'
                ? steuerlich.includes(x.kennung)
                  ? 90
                  : 80
                : steuerlich.includes(x.kennung)
                  ? 95
                  : 90;
      return {
        ...x,
        modus: fragen ? 'fragen' : 'automatisch',
        prozent,
        einstellung: fragen ? 'immer fragen' : `automatisch ab ${prozent} %`,
        abweichend: false,
      };
    });
    return structuredClone(a);
  },

  async ki_schwelle_setzen(args) {
    const a = await ansicht(true);
    a.voreinstellungen = a.voreinstellungen.map((v) => ({ ...v, gewaehlt: false }));
    a.aktionen = a.aktionen.map((x) =>
      x.kennung === args.aktion
        ? {
            ...x,
            modus: args.modus,
            prozent: args.modus === 'automatisch' ? args.prozent : x.prozent,
            einstellung:
              args.modus === 'automatisch' ? `automatisch ab ${args.prozent} %` : args.modus === 'fragen' ? 'immer fragen' : 'aus',
            abweichend: true,
          }
        : x,
    );
    return structuredClone(a);
  },

  async ki_verbindung_testen() {
    const a = await ansicht(true);
    return { ergebnis: { in_ordnung: false, text: NUR_VORSCHAU }, ansicht: structuredClone(a) };
  },

  async ki_kategorien_vorschlagen() {
    const a = await ansicht(true);
    return { ergebnis: { text: NUR_VORSCHAU, ton: 'info' as const }, ansicht: structuredClone(a) };
  },

  async ki_schwaerzen_probe(args) {
    const { daten } = await vorschauOffen();
    const a = await ansicht();
    // Geschwärzt wird nur im Kern. Die Vorschau kennt zwei fertige Proben: den Beispieltext
    // und einen Text, bei dem die Nachprüfung anschlägt (IBAN mit Punkten).
    if (/\d\.\d{4}\./.test(args.text)) {
      return structuredClone(daten['ki_probe_unsicher'] as KiProbe);
    }
    return structuredClone(a.schwaerzen.probe);
  },

  async ki_offenes_vorbereiten() {
    const a = await ansicht(true);
    const { daten } = await vorschauOffen(true);
    const ergebnis = structuredClone(daten['ki_vorbereitet'] as KiVorbereitet);
    if (a.anbindung.bereit) {
      return { ergebnis: { saetze: [], text: NUR_VORSCHAU, ton: 'info' }, ansicht: structuredClone(a) };
    }
    return { ergebnis, ansicht: structuredClone(a) };
  },

  // ── T3 · KI erklärt, Rückgängig ──
  async ki_erklaeren_bereit() {
    return (await ansicht()).anbindung.bereit;
  },

  async ki_erklaeren(args) {
    const a = await ansicht();
    if (!a.anbindung.bereit) {
      return { text: 'Die KI ist aus. Der Rechenweg oben zeigt, wie gerechnet wurde.', verlaesslich: false, ton: 'info', hinweis: '' };
    }
    // Nachgespielte Antwort: nur Texte, die so im Rechenweg stehen – gerechnet wird nichts.
    const e = args.eingabe;
    const erste = e.zeilen[0];
    const letzte = e.zeilen.length > 1 ? e.zeilen[e.zeilen.length - 1] : null;
    const saetze = [
      `„${e.titel}“ ergibt sich Zeile für Zeile aus dem Rechenweg.`,
      erste ? `Am Anfang steht „${erste.text}“ mit ${erste.betrag}.` : '',
      letzte ? `Zuletzt kommt „${letzte.text}“ mit ${letzte.betrag} dazu.` : '',
      `Zusammen ergibt das ${e.ergebnis_titel === e.titel ? 'die Zahl' : `„${e.ergebnis_titel}“`} von ${e.ergebnis}.`,
    ].filter((t) => t !== '');
    return {
      text: saetze.join(' '),
      verlaesslich: true,
      ton: 'info',
      hinweis: 'Vorschau: nachgespielte Antwort – im Programm formuliert die KI, jede Zahl wird gegengeprüft.',
    };
  },

  async ki_szenario_vorschlagen() {
    return { moeglich: false, text: NUR_VORSCHAU, ton: 'info', eingabe: null, ergebnis: null, verworfen: [] };
  },

  async ki_szenario_uebernehmen() {
    throw fehler('ungueltig', NUR_VORSCHAU);
  },

  async ki_zuruecknehmen(args) {
    const a = await ansicht(true);
    const z = a.schritte.zeilen.find((x) => x.schluessel === args.schluessel);
    if (!z || z.knopf === '') {
      throw fehler('ungueltig', 'Dieser Schritt lässt sich nicht zurücknehmen.');
    }
    z.zustand = 'zurückgenommen';
    z.ton = 'neutral';
    z.knopf = '';
    z.grund = '';
    z.korrektur = null;
    a.schritte.offen = a.schritte.zeilen.filter((x) => x.knopf !== '').length;
    return {
      ergebnis: { text: `Vorschau: „${z.was}“ – zurückgenommen (nur nachgespielt).`, ton: 'gut' },
      ansicht: structuredClone(a),
    };
  },

  async ki_korrigieren() {
    const a = await ansicht(true);
    return { ergebnis: { text: `Vorschau: Die Korrektur wird im Programm gespeichert; dann laufen die abhängigen Schritte neu.`, ton: 'info' }, ansicht: structuredClone(a) };
  },

  async ki_zeitraum_schaetzen() {
    const a = await ansicht();
    const { daten } = await vorschauOffen();
    if (!a.anbindung.bereit) {
      return structuredClone(a.zeitraum);
    }
    const s = structuredClone(
      daten[a.anbindung.kostenlos ? 'ki_zeitraum_bereit_lokal' : 'ki_zeitraum_bereit'] as KiSchaetzung,
    );
    s.text = `${s.text} ${(daten['ki_lauf'] as Lauf).hinweis}`;
    return s;
  },

  async ki_zeitraum_kategorisieren() {
    const a = await ansicht(true);
    if (laufend) throw fehler('ungueltig', 'Die KI arbeitet schon an etwas. Bitte warten, bis es fertig ist, oder unten rechts „Abbrechen“ wählen.');
    const { daten } = await vorschauOffen();
    const lauf = daten['ki_lauf'] as Lauf;
    if (!a.anbindung.bereit) {
      // Ohne KI: Im Beispielhaushalt gibt es nichts, was das Händlerwissen noch erkennen könnte.
      const ende: KiArbeitEnde = { titel: lauf.ende.titel, text: a.zeitraum.text, ton: 'info', rueckfragen: 0 };
      window.setTimeout(() => senden({ laeuft: false, anzeige: null, ende }), 0);
      return structuredClone(lauf.staende[0] as KiArbeitAnzeige);
    }
    abspielen(lauf, a);
    return structuredClone(lauf.staende[0] as KiArbeitAnzeige);
  },

  async ki_arbeit_stand() {
    return laufend ? structuredClone(laufend.anzeige) : null;
  },

  async ki_arbeit_abbrechen() {
    if (!laufend) return false;
    laufend.abbrechen = true;
    const anzeige = { ...laufend.anzeige, schritt: 'Wird nach dem laufenden Schritt beendet …', abbrechen_angefragt: true };
    laufend.anzeige = anzeige;
    senden({ laeuft: true, anzeige, ende: null });
    if (laufend.uhr === null) laufend.uhr = window.setTimeout(() => beenden({
      titel: anzeige.titel,
      text: 'Abgebrochen – was bis dahin zugeordnet war, bleibt. (Vorschau: nachgespielt, es wurde nichts gespeichert.)',
      ton: 'achtung',
      rueckfragen: 0,
    }), tempo() === 'schnell' ? 40 : 600);
    return true;
  },

  async ki_rueckfragen() {
    return structuredClone(await rueckfragenStand());
  },

  async ki_rueckfrage_beantworten(args) {
    const r = await rueckfragenStand();
    const a = await ansicht(true);
    const f = r.fragen.find((x) => x.id === args.id);
    if (!f) throw fehler('ungueltig', 'Diese Rückfrage ist schon beantwortet.');
    const k = [...f.antworten, ...f.andere].find((x) => x.kennung === String(args.kategorieId));
    if (!k) throw fehler('ungueltig', 'Diese Kategorie passt nicht zur Richtung dieser Buchungen.');
    r.fragen = r.fragen.filter((x) => x.id !== args.id);
    a.rueckfragen = r.fragen.length;
    return {
      text: `„${f.gegenpartei}“ → ${k.titel}${args.regel ? ', künftig immer so' : ''}. (Vorschau: nichts gespeichert.)`,
      ansicht: structuredClone(r),
    };
  },

  async ki_rueckfrage_verwerfen(args) {
    const r = await rueckfragenStand();
    const a = await ansicht(true);
    const f = r.fragen.find((x) => x.id === args.id);
    if (!f) throw fehler('ungueltig', 'Diese Rückfrage ist schon beantwortet.');
    r.fragen = r.fragen.filter((x) => x.id !== args.id);
    a.rueckfragen = r.fragen.length;
    return { text: `„${f.gegenpartei}“ bleibt ohne Kategorie. (Vorschau: nichts gespeichert.)`, ansicht: structuredClone(r) };
  },

  async ki_neue_kategorie_zuruecknehmen(args) {
    const a = await ansicht(true);
    const k = a.neue_kategorien.find((x) => x.id === args.id);
    if (!k) throw fehler('ungueltig', 'Diese Kategorie hat nicht die KI angelegt.');
    a.neue_kategorien = a.neue_kategorien.filter((x) => x.id !== args.id);
    return {
      ergebnis: { text: `„${k.pfad}“ ist entfernt; die Buchungen sind wieder ohne Kategorie. (Vorschau: nichts gespeichert.)`, ton: 'gut' },
      ansicht: structuredClone(a),
    };
  },
};
