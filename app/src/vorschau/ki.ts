// Vorschau-Antworten von P5 für den Browser (ohne Programmkern).
// Daten: vorschauDaten()['<schlüssel>'] – erzeugt in crates/kern/src/vorschau_daten/ki.rs.
// Änderungen werden nur für die Dauer der Vorschau nachgespielt; gesendet wird nie etwas.

import type { KiAnsicht, KiBefehle, KiProbe, KiSchaetzung, KiVorbereitet } from '../vertrag/ki';
import { fehler, vorschauOffen, type TeilAntworten } from '../vorschau';

let stand: KiAnsicht | null = null;

async function ansicht(aendern = false): Promise<KiAnsicht> {
  const { daten, zustand } = await vorschauOffen(aendern);
  stand ??= structuredClone(daten['ki_ansicht'] as KiAnsicht);
  stand.nur_lesen = zustand.nur_lesen;
  return stand;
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
    } else if (schluessel === 'ki.adresse') {
      if (!/^https:\/\/.+|^http:\/\/(localhost|127\.0\.0\.1)([:/]|$)/.test(wert.trim())) {
        throw fehler('ungueltig', 'Die Adresse muss mit https:// beginnen (oder ein Dienst auf diesem PC sein, z. B. http://localhost:11434/v1).');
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
    an.bereit = an.aktiv && an.modell !== '' && an.schluessel_eingetragen;
    an.zustand = !an.aktiv ? 'aus' : an.modell === '' ? 'Modell fehlt' : !an.schluessel_eingetragen ? 'Schlüssel fehlt' : 'bereit';
    an.ton = !an.aktiv ? 'neutral' : an.bereit ? 'gut' : 'achtung';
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
      const prozent =
        heikel.includes(x.kennung)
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
    if (a.anbindung.aktiv && a.anbindung.schluessel_eingetragen && a.anbindung.modell !== '') {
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
    return structuredClone(daten['ki_zeitraum_bereit'] as KiSchaetzung);
  },

  async ki_zeitraum_kategorisieren() {
    const a = await ansicht(true);
    return {
      ergebnis: { gefunden: 0, gesendet: 0, automatisch: 0, vorgeschlagen: 0, offen: 0, auftraege: 0, text: NUR_VORSCHAU, ton: 'info' },
      ansicht: structuredClone(a),
    };
  },
};
