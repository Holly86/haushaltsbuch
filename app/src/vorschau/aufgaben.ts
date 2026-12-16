// Vorschau-Antworten von AP4 für den Browser (ohne Programmkern).
// Daten: vorschauDaten()['zu_erledigen' | 'neu' | 'konten_verwaltung'] – erzeugt in
// crates/kern/src/vorschau_daten/aufgaben.rs. Antworten und Konten werden nur im Speicher
// nachgespielt; Beträge rechnet die Vorschau nicht (das kann nur der Kern).

import type {
  AufgabeAnzeige,
  AufgabenBefehle,
  BankzeichenAnsicht,
  KontenVerwaltung,
  KontoEingabe,
  KontoEintrag,
  NeuAnsicht,
  ZuErledigenAnsicht,
} from '../vertrag/aufgaben';
import { fehler, vorschauOffen, type TeilAntworten } from '../vorschau';
import { nachEinlesenStarten } from './ki';

interface Speicher {
  aufgaben: ZuErledigenAnsicht;
  neu: NeuAnsicht;
  konten: KontenVerwaltung;
  /** Schritt 7 · B */
  bankzeichen: BankzeichenAnsicht;
  naechsteId: number;
}

let speicher: Speicher | null = null;

async function holen(aendern = false): Promise<Speicher> {
  const { daten } = await vorschauOffen(aendern);
  if (!speicher) {
    const kopie = <T,>(wert: unknown): T => structuredClone(wert) as T;
    const konten = kopie<KontenVerwaltung>(daten['konten_verwaltung']);
    speicher = {
      aufgaben: kopie<ZuErledigenAnsicht>(daten['zu_erledigen']),
      neu: kopie<NeuAnsicht>(daten['neu']),
      konten,
      bankzeichen: kopie<BankzeichenAnsicht>(daten['bankzeichen'] ?? { konten: [] }),
      naechsteId: Math.max(0, ...konten.konten.map((k) => k.id)) + 1,
    };
  }
  return speicher;
}

/**
 * Schritt 8 · E: eine Aufgabe nachgespielt hinzufügen („Die KI kann … einordnen – starten?“ nach dem
 * Einlesen). Wie im Kern hinten angestellt (nicht wichtig, ohne Frist); eine gleichartige ersetzt sie.
 */
export async function aufgabeHinzufuegen(a: AufgabeAnzeige): Promise<void> {
  const s = await holen();
  const neu = { ...a, id: 90_000 + s.aufgaben.aufgaben.length };
  s.aufgaben.aufgaben = [...s.aufgaben.aufgaben.filter((x) => x.art !== a.art), neu];
  zaehlen(s.aufgaben);
}

/**
 * Schritt 10 · C: „Zu erledigen“ durch einen im Kern vorbereiteten Stand ersetzen (nach einem
 * nachgespielten Abgleich: Aufgaben kommen dazu oder erledigen sich von selbst).
 */
export async function aufgabenErsetzen(a: ZuErledigenAnsicht): Promise<void> {
  const s = await holen();
  s.aufgaben = structuredClone(a);
}

/**
 * Spielt die Kopfzeile nach, die der Kern nach einer Antwort liefern würde. Schritt 10 · A: Die
 * Punkte (Bündel) des Kerns bleiben; erledigte Aufgaben fallen heraus, leere Punkte verschwinden,
 * neue Aufgaben stehen einzeln am Ende. Neu gebündelt wird hier nicht – das kann nur der Kern.
 */
function zaehlen(a: ZuErledigenAnsicht): ZuErledigenAnsicht {
  const da = new Set(a.aufgaben.map((x) => x.id));
  const inPunkt = new Set<number>();
  a.punkte = (a.punkte ?? [])
    .map((p) => ({ ...p, aufgaben: p.aufgaben.filter((id) => da.has(id)) }))
    .filter((p) => p.aufgaben.length > 0);
  a.punkte.forEach((p) => p.aufgaben.forEach((id) => inPunkt.add(id)));
  for (const x of a.aufgaben) {
    if (inPunkt.has(x.id)) continue;
    a.punkte.push({
      kennung: `a:${x.id}`,
      buendel: false,
      etikett: x.etikett,
      ton: x.ton,
      titel: x.titel,
      faellig: x.faellig,
      ueberfaellig: x.ueberfaellig,
      aufgaben: [x.id],
      sprung: null,
    });
  }
  const n = a.punkte.length;
  a.anzahl = n;
  a.einzeln = a.aufgaben.length;
  a.wichtige = a.aufgaben.filter((x) => x.wichtig).length;
  a.titel = n === 0 ? 'Zu erledigen' : n === 1 ? '1 Entscheidung' : `${n} Entscheidungen`;
  a.alle_zeigen = n > a.sofort_sichtbar ? `Alle ${n} zeigen` : null;
  return structuredClone(a);
}

/** Schritt 10 · A: Aufgaben ausgeblendeter Module fehlen in der Liste (Ids aus dem Kern). */
let verborgen = new Set<number>();
export function aufgabenVerbergen(ids: number[]): void {
  verborgen = new Set(ids);
}

/** Läuft vor der ersten Antwort (die Einstellungen der Vorschau lesen `&module=…` aus der Adresse). */
let vorher: (() => Promise<unknown>) | null = null;
export function vorAufgaben(f: () => Promise<unknown>): void {
  vorher = f;
}

function sichtbar(a: ZuErledigenAnsicht): ZuErledigenAnsicht {
  if (verborgen.size === 0) return structuredClone(a);
  const kopie = structuredClone(a);
  kopie.aufgaben = kopie.aufgaben.filter((x) => !verborgen.has(x.id));
  return zaehlen(kopie);
}

function reihenfolge(k: KontenVerwaltung): KontenVerwaltung {
  const aktive = k.konten.filter((x) => x.aktiv);
  k.konten = [...aktive, ...k.konten.filter((x) => !x.aktiv)];
  k.konten.forEach((x, i) => {
    x.nach_oben = x.aktiv && i > 0;
    x.nach_unten = x.aktiv && i + 1 < aktive.length;
  });
  return structuredClone(k);
}

function eintragAus(k: KontenVerwaltung, alt: KontoEintrag | null, id: number, e: KontoEingabe): KontoEintrag {
  return {
    id,
    name: e.name.trim(),
    bank: e.bank.trim(),
    iban: e.art === 'kreditkarte' ? '' : e.iban.trim().toUpperCase(),
    // Vorschau: Prüfen und Maskieren kann nur der Kern – hier bleibt die Eingabe stehen.
    kartennummer: e.art === 'kreditkarte' ? e.kartennummer.trim() : '',
    nummer:
      e.art === 'kreditkarte' && e.kartennummer.trim() !== ''
        ? `Karte ${e.kartennummer.trim()}`
        : e.iban.trim().toUpperCase(),
    art_text: k.arten.find((a) => a.wert === e.art)?.text ?? e.art,
    besitzer_text: e.besitzer,
    zugang_text: k.zugaenge.find((z) => z.wert === e.zugang)?.text.replace(' (Abruf folgt)', '') ?? e.zugang,
    waehrung: e.waehrung.trim().toUpperCase(),
    anfangssaldo_text: `${e.anfangssaldo.trim() || '0,00'} €`,
    anfangsdatum_text: `ab ${e.anfangsdatum.trim()}`,
    haushaltskonto: e.haushaltskonto,
    aktiv: alt?.aktiv ?? true,
    zustand_text: alt?.zustand_text ?? '',
    buchungen_text: alt?.buchungen_text ?? 'noch keine Buchungen',
    loeschbar: alt?.loeschbar ?? true,
    nach_oben: false,
    nach_unten: false,
    eingabe: { ...e, name: e.name.trim() },
  };
}

/** Schritt 7 · B: Bild und Name im Bankzeichen nachziehen (Kürzel eines neuen Kontos rechnet nur der Kern). */
function bankzeichenNachziehen(s: Speicher, id: number, e: KontoEingabe): void {
  const z = s.bankzeichen.konten.find((x) => x.konto_id === id);
  if (z) {
    z.konto = e.name.trim();
    z.bild = e.bild || null;
    return;
  }
  const grundlage = e.bank.trim() || e.name.trim();
  s.bankzeichen.konten.push({
    konto_id: id,
    konto: e.name.trim(),
    kuerzel: grundlage.slice(0, 2).toUpperCase() || '?',
    farbe: id % 8,
    titel: grundlage,
    bild: e.bild || null,
  });
}

function kontoFinden(s: Speicher, id: number): KontoEintrag {
  const k = s.konten.konten.find((x) => x.id === id);
  if (!k) throw fehler('ungueltig', 'Dieses Konto gibt es nicht mehr.');
  return k;
}

export const antworten: TeilAntworten<AufgabenBefehle> = {
  async zu_erledigen_ansicht() {
    await vorher?.();
    return sichtbar((await holen()).aufgaben);
  },

  async aufgabe_beantworten({ id, antwort }) {
    const s = await holen(true);
    const aufgabe = s.aufgaben.aufgaben.find((a) => a.id === id);
    if (!aufgabe) throw fehler('ungueltig', 'Diese Aufgabe ist schon erledigt.');
    if (antwort !== null && !aufgabe.antworten.some((a) => a.kennung === antwort)) {
      throw fehler('ungueltig', 'Diese Antwort passt nicht zur Frage.');
    }
    s.aufgaben.aufgaben = s.aufgaben.aufgaben.filter((a) => a.id !== id);
    // Schritt 8 · E: „Jetzt einordnen“ startet den (aufgezeichneten) Lauf nach dem Einlesen.
    if (aufgabe.art === 'ki.nach_einlesen' && antwort === 'starten') void nachEinlesenStarten();
    zaehlen(s.aufgaben);
    return sichtbar(s.aufgaben);
  },

  async neu_ansicht() {
    return structuredClone((await holen()).neu);
  },

  async buchung_erfassen({ buchung }) {
    const s = await holen(true);
    const konto = s.neu.konten.find((k) => k.id === buchung.konto_id);
    if (!konto) throw fehler('ungueltig', 'Bitte ein Konto wählen.');
    if (buchung.betrag.trim() === '') throw fehler('ungueltig', 'Bitte einen Betrag eingeben.');
    if (buchung.gegenpartei.trim() === '' && buchung.zweck.trim() === '') {
      throw fehler('ungueltig', 'Bitte Gegenpartei oder Zweck angeben, damit die Buchung wiederzufinden ist.');
    }
    return {
      umsatz_ids: [],
      text: 'Vorschau: Die Buchung wurde geprüft, aber nicht gespeichert. Im Programm ändert sie sofort den Kontostand.',
    };
  },

  async umbuchung_erfassen({ umbuchung }) {
    await holen(true);
    if (umbuchung.von_konto_id === umbuchung.nach_konto_id) {
      throw fehler('ungueltig', 'Quelle und Ziel sind dasselbe Konto. Bitte zwei verschiedene Konten wählen.');
    }
    if (umbuchung.betrag.trim() === '') throw fehler('ungueltig', 'Bitte einen Betrag eingeben.');
    return {
      umsatz_ids: [],
      text: 'Vorschau: Die Umbuchung wurde geprüft, aber nicht gespeichert. Im Programm entstehen zwei Buchungen, die zusammen null ergeben.',
    };
  },

  async konten_verwaltung() {
    return reihenfolge((await holen()).konten);
  },

  async konto_speichern({ id, konto, bestaetigt }) {
    const s = await holen(true);
    const name = konto.name.trim();
    if (name === '') throw fehler('ungueltig', 'Das Konto braucht einen Namen.');
    if (s.konten.konten.some((k) => k.id !== id && k.name.toLowerCase() === name.toLowerCase())) {
      throw fehler('ungueltig', 'Es gibt schon ein Konto mit diesem Namen. Bitte einen anderen wählen.');
    }
    if (id === null) {
      const neu = eintragAus(s.konten, null, s.naechsteId++, konto);
      s.konten.konten.push(neu);
      bankzeichenNachziehen(s, neu.id, konto);
      s.neu.konten.push({ id: neu.id, text: neu.bank ? `${neu.name} · ${neu.bank}` : neu.name, bargeld: konto.art === 'bargeld' });
      reihenfolge(s.konten);
      return { gespeichert: true, id: neu.id, rueckfrage: null, text: `Konto „${name}“ angelegt.` };
    }
    const alt = kontoFinden(s, id);
    if (konto.anfangssaldo.trim() !== alt.eingabe.anfangssaldo && !bestaetigt) {
      return {
        gespeichert: false,
        id,
        rueckfrage: `Der Anfangssaldo ändert sich von ${alt.eingabe.anfangssaldo} € auf ${konto.anfangssaldo.trim()} €. Dadurch ändert sich jeder Stand von „${name}“. (Vorschau: Die neuen Stände rechnet nur das Programm.)`,
        text: '',
      };
    }
    Object.assign(alt, eintragAus(s.konten, alt, id, konto));
    bankzeichenNachziehen(s, id, konto);
    reihenfolge(s.konten);
    return { gespeichert: true, id, rueckfrage: null, text: `Konto „${name}“ geändert.` };
  },

  async konto_aufloesen({ id }) {
    const s = await holen(true);
    const k = kontoFinden(s, id);
    if (k.buchungen_text !== 'noch keine Buchungen') {
      throw fehler('ungueltig', `Auf „${k.name}“ steht noch Geld. Erst den Rest umbuchen, dann auflösen.`);
    }
    k.aktiv = false;
    k.zustand_text = 'aufgelöst';
    s.neu.konten = s.neu.konten.filter((x) => x.id !== id);
    reihenfolge(s.konten);
    return `Konto „${k.name}“ aufgelöst. Die alten Buchungen bleiben erhalten.`;
  },

  async konto_wieder_oeffnen({ id }) {
    const s = await holen(true);
    const k = kontoFinden(s, id);
    k.aktiv = true;
    k.zustand_text = '';
    s.konten.konten = [...s.konten.konten.filter((x) => x.id !== id), k];
    reihenfolge(s.konten);
    return `Konto „${k.name}“ wieder in Gebrauch.`;
  },

  async konto_loeschen({ id }) {
    const s = await holen(true);
    const k = kontoFinden(s, id);
    if (!k.loeschbar) {
      throw fehler('ungueltig', `„${k.name}“ hat schon Buchungen oder Nachweise und lässt sich nur auflösen, nicht löschen.`);
    }
    s.konten.konten = s.konten.konten.filter((x) => x.id !== id);
    s.neu.konten = s.neu.konten.filter((x) => x.id !== id);
    reihenfolge(s.konten);
    return `Konto „${k.name}“ gelöscht.`;
  },

  async bankzeichen_ansicht() {
    return structuredClone((await holen()).bankzeichen);
  },

  async konto_verschieben({ id, richtung }) {
    const s = await holen(true);
    const liste = s.konten.konten;
    const i = liste.findIndex((x) => x.id === id);
    const j = richtung === 'oben' ? i - 1 : i + 1;
    const a = liste[i];
    const b = liste[j];
    if (a && b && a.aktiv && b.aktiv) {
      liste[i] = b;
      liste[j] = a;
    }
    return reihenfolge(s.konten);
  },
};

/** Schritt 10 · R: Aufgaben einer Art nachgespielt entfernen (Monatsbericht gelesen). */
export async function aufgabenEntfernen(art: string): Promise<void> {
  const s = await holen();
  s.aufgaben.aufgaben = s.aufgaben.aufgaben.filter((x) => x.art !== art);
  zaehlen(s.aufgaben);
}
