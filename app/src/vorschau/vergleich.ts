// Vorschau-Antworten von Schritt 10 · V (ohne Programmkern): Vergleich mit Durchschnittshaushalten,
// Kalender-Datei und „Bons vom Handy“. Daten: crates/kern/src/vorschau_daten/vergleich.rs.
// Die Vorschau rechnet nichts: Sie wählt die fertige Ansicht des Kerns aus.
//
// Steuerung über die Adresse:
//   &vergleich=kurz    der Beispielhaushalt, wie er ist (zu wenige Monate für einen Vergleich)
//   &vergleich=frage   Haushaltsgröße noch nicht angegeben (Rückfrage)
//   &handy=ohne        kein Cloud-Ordner gefunden

import type { KategorienAnsicht } from '../vertrag/buchungen';
import type { HandyBonsAnsicht, HandyBonsBefehle } from '../vertrag/handy_bons';
import type { KalenderAnsicht, KalenderBefehle, KalenderVorschau, KalenderWunsch } from '../vertrag/kalender';
import type { DurchschnittAnsicht, VergleichBefehle } from '../vertrag/vergleich';
import { fehler, vorschauOffen, type TeilAntworten } from '../vorschau';
import { herunterladen } from './buchungen';

interface VergleichDaten {
  ansichten: Record<string, DurchschnittAnsicht>;
  kurz: DurchschnittAnsicht;
}

interface KalenderDaten {
  ansicht: KalenderAnsicht;
  datei: { dateiname: string; inhalt: string; anzahl: string };
  datei_ohne: { dateiname: string; inhalt: string; anzahl: string };
  termine: { art: string; iso: string; tag: string; titel: string; titel_ohne: string }[];
}

interface HandyDaten {
  ansicht: HandyBonsAnsicht;
  ohne: HandyBonsAnsicht;
  danach: Record<string, { meldung: string; ansicht: HandyBonsAnsicht; pfad: string }>;
}

const adresse = () => new URLSearchParams(window.location.search);

/** Gewählte Haushaltsgröße (gilt bis zum Neuladen). */
let groesse: string | null = null;
/** Nach dem Einrichten: Kennung des Cloud-Ordners. */
let handyEingerichtet: string | null = null;

async function vergleich(aendern = false): Promise<DurchschnittAnsicht> {
  const { daten, zustand } = await vorschauOffen(aendern);
  const v = daten['vergleich'] as VergleichDaten | undefined;
  if (!v) throw fehler('sonstiges', 'Die Beispieldaten für den Vergleich fehlen.');
  const wahl = adresse().get('vergleich');
  if (wahl === 'kurz' && groesse === null) return { ...v.kurz, nur_lesen: zustand.nur_lesen };
  const g = groesse ?? (wahl === 'frage' ? '0' : '3');
  const a = v.ansichten[g];
  if (!a) throw fehler('ungueltig', 'Bitte 1 bis 4 Personen oder „5 oder mehr“ wählen.');
  return { ...structuredClone(a), nur_lesen: zustand.nur_lesen };
}

/** „30.11.2026“ oder ISO → ISO; null, wenn es kein Datum ist. */
function iso(text: string): string | null {
  const t = text.trim();
  if (/^\d{4}-\d{2}-\d{2}$/.test(t)) return t;
  const m = /^(\d{1,2})\.(\d{1,2})\.(\d{4})$/.exec(t);
  return m ? `${m[3]}-${m[2]!.padStart(2, '0')}-${m[1]!.padStart(2, '0')}` : null;
}

const deutsch = (i: string) => `${i.slice(8, 10)}.${i.slice(5, 7)}.${i.slice(0, 4)}`;
const anzahl = (n: number) => (n === 0 ? 'keine Termine' : n === 1 ? '1 Termin' : `${n} Termine`);

/** Wählt aus den vorbereiteten Terminen des Kerns nach Zeitraum und Art aus (wie `kern::kalender_export::vorschau`). */
function auswaehlen(k: KalenderDaten, w: KalenderWunsch): KalenderVorschau {
  if (w.arten.length === 0) throw fehler('ungueltig', 'Bitte mindestens eine Art von Terminen wählen.');
  const von = iso(w.von);
  const bis = iso(w.bis);
  if (!von) throw fehler('ungueltig', 'Bitte bei „Von“ ein Datum eingeben, z. B. 30.11.2026.');
  if (!bis) throw fehler('ungueltig', 'Bitte bei „Bis“ ein Datum eingeben, z. B. 30.11.2027.');
  if (bis < von) throw fehler('ungueltig', '„Bis“ liegt vor „Von“.');
  const imZeitraum = k.termine.filter((t) => t.iso >= von && t.iso <= bis);
  const gewaehlt = imZeitraum.filter((t) => w.arten.includes(t.art));
  return {
    zusammenfassung: `${anzahl(gewaehlt.length)} vom ${deutsch(von)} bis ${deutsch(bis)}`,
    leer: gewaehlt.length === 0,
    arten: k.ansicht.vorschau.arten.map((a) => ({ ...a, anzahl: anzahl(imZeitraum.filter((t) => t.art === a.kennung).length) })),
    zeilen: gewaehlt.map((t) => ({ art: t.art, tag: t.tag, titel: w.ohne_betraege ? t.titel_ohne : t.titel })),
  };
}

async function kalender(): Promise<KalenderDaten> {
  const { daten } = await vorschauOffen();
  const k = daten['kalender'] as KalenderDaten | undefined;
  if (!k) throw fehler('sonstiges', 'Die Beispieldaten für die Kalender-Datei fehlen.');
  return k;
}

async function handy(aendern = false): Promise<{ h: HandyDaten; a: HandyBonsAnsicht }> {
  const { daten, zustand } = await vorschauOffen(aendern);
  const h = daten['handy_bons'] as HandyDaten | undefined;
  if (!h) throw fehler('sonstiges', 'Die Beispieldaten für „Bons vom Handy“ fehlen.');
  const basis = adresse().get('handy') === 'ohne' ? h.ohne : handyEingerichtet ? h.danach[handyEingerichtet]!.ansicht : h.ansicht;
  return { h, a: { ...structuredClone(basis), nur_lesen: zustand.nur_lesen } };
}

export const antworten: TeilAntworten<VergleichBefehle & KalenderBefehle & HandyBonsBefehle> = {
  async durchschnitt_ansicht() {
    return vergleich();
  },
  async durchschnitt_groesse_setzen(args) {
    await vergleich(true);
    const vorher = groesse;
    groesse = args.wert;
    try {
      const a = await vergleich();
      const text = a.groessen.find((g) => g.wert === args.wert)?.text ?? '';
      return {
        meldung:
          args.wert === '0'
            ? 'Die Haushaltsgröße ist nicht mehr angegeben.'
            : args.wert === '1'
              ? 'Verglichen wird jetzt mit Haushalten mit einer Person.'
              : `Verglichen wird jetzt mit Haushalten mit ${text}.`,
        daten: a,
      };
    } catch (grund) {
      groesse = vorher;
      throw grund;
    }
  },
  async kategorie_vergleich_setzen(args) {
    const { daten } = await vorschauOffen(true);
    const b = daten['buchungen'] as { verwaltung: KategorienAnsicht };
    // Nur für die Vorschau: Die Wahl steht bis zum Neuladen im Dialog; der Vergleich selbst bleibt.
    for (const k of b.verwaltung.kategorien) {
      if (k.id === args.id) k.vergleich = args.bereich;
      for (const u of k.unter) if (u.id === args.id) u.vergleich = args.bereich;
    }
    return {
      meldung: 'Vorschau: Die Zuordnung gilt hier nur bis zum Neuladen; der Vergleich rechnet in der Vorschau nicht neu.',
      daten: structuredClone(b.verwaltung),
    };
  },

  async kalender_ansicht() {
    return structuredClone((await kalender()).ansicht);
  },
  async kalender_vorschau(args) {
    return auswaehlen(await kalender(), args.wunsch);
  },
  async kalender_speichern(args) {
    const k = await kalender();
    const v = auswaehlen(k, args.wunsch);
    if (v.leer) {
      throw fehler('ungueltig', 'Im gewählten Zeitraum gibt es keine Termine dieser Arten – es wurde keine Datei geschrieben.');
    }
    // Die Vorschau hat die fertige Datei des Kerns nur für die Vorbelegung (mit und ohne Beträge).
    const datei = args.wunsch.ohne_betraege ? k.datei_ohne : k.datei;
    return herunterladen(datei.dateiname, datei.inhalt, 'text/calendar;charset=utf-8');
  },

  async handy_bons_ansicht() {
    return (await handy()).a;
  },
  async handy_bons_einrichten(args) {
    const { h } = await handy(true);
    const ziel = h.danach[args.kennung];
    if (!ziel) throw fehler('ungueltig', 'Diesen Cloud-Ordner gibt es auf dem PC nicht (mehr). Bitte den Dialog neu öffnen.');
    handyEingerichtet = args.kennung;
    return { meldung: `${ziel.meldung} (Vorschau: Auf dem Rechner wurde nichts angelegt.)`, ansicht: (await handy()).a };
  },
};
