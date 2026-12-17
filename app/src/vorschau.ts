// Vorschau-Modus: Die Oberfläche läuft ohne Programmkern im Browser.
// Antworten kommen aus /vorschau-daten.json (vom Kern erzeugte Beispieldaten).
// Der Zustand (gesperrt, offen, woanders geöffnet …) wird hier nur nachgespielt.
//
// Steuerung über die Adresse:
//   ?zustand=gesperrt | fremd | neu | offen      (Standard: gesperrt)
//   &seite=start | konten | sicherung | eingang | …
//   &nurlesen=1    nur zum Ansehen geöffnet (zusammen mit zustand=offen)
//   &veraltet=1    die fremde Sperre ist vermutlich übrig geblieben (zusammen mit zustand=fremd)
//   &ort=onedrive  R2: Haushaltsdatei liegt im dienstlichen OneDrive (mit zustand=neu: Vorschlag lokal)
//   &alte=1        R2: nach einem Umzug – die alte Datei liegt noch da (Rückfrage entfernen/behalten)
//   &update=neu    Schritt 8 · R: die Suche nach Updates findet Version 0.8.1 (auch: aktuell, fehler,
//                  nicht-eingerichtet, sicherung-fehlt – Sichern vor dem Update scheitert)
//   &ki=1         Schritt 7 · A / 8 · A: KI eingeschaltet (Auswertungen, Assistent „Suchen oder fragen“)
//   &szenario=vorschlaege  Schritt 7 · V: Teile der Beispieldaten durch `szenario_<name>` ersetzen
//                  (Kopie des Beispielhaushalts mit vielen Vertragsvorschlägen und lokaler KI)
//   &szenario=vorjahr  Auswertungen mit einer Kopie des Beispielhaushalts, die ein erfundenes Jahr
//                  davor hat (ab 30.09.2025) – für „mit Vorjahr“ mit Werten und Differenzen
//   &szenario=spaet  Engpass nach den 90 Tagen (Geld › Vorschau: Karte „Später“, Diagramm)
//   &szenario=abgleich  Schritt 10 · C: zwei Konten nur mit Exporten (kein Kontoauszug) – Stand abgleichen
//   &szenario=ki_lokal  Schritt 10 · C: KI und Automatik mit einem lokalen Modell (ohne Kosten)
//   &szenario=aufgefallen  Schritt 10 · I: Start-Kachel „Aufgefallen“ mit mehreren Funden und KI-Text
//                          (&aufgefallen=laeuft: im Lauf, &aufgefallen=ohne: ohne KI)

import { antworten as aufgabenAntworten } from './vorschau/aufgaben';
import { antworten as buchungenAntworten } from './vorschau/buchungen';
import { antworten as eingangAntworten } from './vorschau/eingang';
import { antworten as importAntworten } from './vorschau/import';
import { antworten as planAntworten } from './vorschau/plan';
import { antworten as abschlussAntworten } from './vorschau/abschluss';
import { antworten as besitzAntworten } from './vorschau/besitz';
import { antworten as kiAntworten } from './vorschau/ki';
import { antworten as schreibenAntworten } from './vorschau/schreiben';
import { antworten as vertraegeAntworten } from './vorschau/vertraege';
import { antworten as betriebAntworten } from './vorschau/betrieb';
import { antworten as nebenkostenAntworten } from './vorschau/nebenkosten';
import { antworten as paperlessAntworten } from './vorschau/paperless';
import { antworten as steuermappeAntworten } from './vorschau/steuermappe';
import { antworten as einstellungenAntworten } from './vorschau/einstellungen';
import { antworten as kurseAntworten } from './vorschau/kurse';
import { antworten as notfallAntworten } from './vorschau/notfall';
import { antworten as ordnerAntworten } from './vorschau/ordner';
import { antworten as speicherortAntworten, ortAusAdresse } from './vorschau/speicherort';

import { antworten as vorschlaegeAntworten } from './vorschau/vorschlaege';
import { antworten as auswertungAntworten } from './vorschau/auswertung';
import { antworten as berichteAntworten } from './vorschau/berichte'; // Schritt 10 · R
import { antworten as analyseAntworten } from './vorschau/analyse'; // Schritt 10 · I
import { antworten as updateAntworten } from './vorschau/update';
import { antworten as jahresabschlussAntworten } from './vorschau/jahresabschluss';
import { antworten as assistentAntworten, kiErgaenzung as assistentKi } from './vorschau/assistent';
import { antworten as befehlsleisteAntworten } from './vorschau/befehlsleiste';
import { antworten as vergleichAntworten } from './vorschau/vergleich'; // Schritt 10 · V

import { antworten as kontenAntworten } from './vorschau/konten';
import type {
  BasisBefehle,
  Befehle,
  Fehlermeldung,
  KontenAnsicht,
  SicherungsAnsicht,
  SperrAnzeige,
  StartAnsicht,
  Zustand,
} from './vertrag';

export interface VorschauDaten {
  start: StartAnsicht;
  konten: KontenAnsicht;
  sicherung: SicherungsAnsicht;
  /** Weitere Ansichten der Arbeitspakete (Schlüssel aus crates/kern/src/vorschau_daten/). */
  [schluessel: string]: unknown;
}

/** Diese Passphrase öffnet den Haushalt in der Vorschau. */
const VORSCHAU_PASSPHRASE = 'beispielhaushalt';
const SCHLUESSEL_SPERREN = 'sicherheit.sperren_nach_minuten';

let geladen: Promise<VorschauDaten> | null = null;

function datenLaden(): Promise<VorschauDaten> {
  geladen ??= fetch(`${import.meta.env.BASE_URL}vorschau-daten.json`).then((antwort) => {
    if (!antwort.ok) {
      throw fehler('sonstiges', 'Die Beispieldaten für die Vorschau fehlen.');
    }
    return (antwort.json() as Promise<VorschauDaten>).then(szenarioAnwenden);
  });
  return geladen;
}

/**
 * `&szenario=<name>`: Einträge aus `szenario_<name>` ersetzen die gleichnamigen Beispieldaten.
 * Große Szenarien liegen als eigene Datei daneben (`vorschau-daten/szenario-<name>.json`, Liste in
 * `szenarien_ausgelagert`) und werden nur geladen, wenn die Adresse sie verlangt.
 */
async function szenarioAnwenden(daten: VorschauDaten): Promise<VorschauDaten> {
  const name = new URLSearchParams(window.location.search).get('szenario');
  if (!name) return daten;
  let teile = daten[`szenario_${name}`];
  const ausgelagert = daten['szenarien_ausgelagert'];
  if (teile === undefined && Array.isArray(ausgelagert) && ausgelagert.includes(name)) {
    const antwort = await fetch(`${import.meta.env.BASE_URL}vorschau-daten/szenario-${name}.json`);
    if (!antwort.ok) {
      throw fehler('sonstiges', `Die Beispieldaten für das Szenario „${name}“ fehlen.`);
    }
    teile = await antwort.json();
  }
  if (teile && typeof teile === 'object') Object.assign(daten, teile);
  return daten;
}

export function fehler(art: Fehlermeldung['art'], text: string, sperre: SperrAnzeige | null = null): Fehlermeldung {
  return { art, text, sperre };
}

let zustand: Zustand | null = null;
let sicherung: SicherungsAnsicht | null = null;

async function vorbereiten(): Promise<{
  daten: VorschauDaten;
  z: Zustand;
  s: SicherungsAnsicht;
}> {
  const daten = await datenLaden();
  if (!zustand || !sicherung) {
    const adresse = new URLSearchParams(window.location.search);
    const gewuenscht = adresse.get('zustand') ?? 'gesperrt';
    const minuten = Number(
      daten.sicherung.einstellungen.find((e) => e.schluessel === SCHLUESSEL_SPERREN)?.wert ?? '15',
    );
    const nurLesen = gewuenscht === 'offen' && adresse.get('nurlesen') === '1';
    zustand = {
      offen: gewuenscht === 'offen',
      beispiel: gewuenscht === 'offen',
      nur_lesen: nurLesen,
      haushalt: gewuenscht === 'neu' ? null : daten.start.haushalt,
      speicherort: daten.sicherung.speicherort,
      datei_vorhanden: gewuenscht !== 'neu',
      sperre:
        gewuenscht === 'fremd'
          ? {
              pc: 'PC-ARBEITSZIMMER',
              benutzer: 'Lena',
              seit: '08:12',
              vermutlich_veraltet: adresse.get('veraltet') === '1',
            }
          : null,
      sperren_nach_minuten: Number.isFinite(minuten) && minuten > 0 ? minuten : 15,
      ordner: daten.sicherung.ordner,
      ort_hinweis: null,
      ort_vorschlag: null,
      alte_datei: null,
    };
    sicherung = { ...daten.sicherung, nur_lesen: nurLesen };
    ortAusAdresse(daten, zustand, sicherung, gewuenscht === 'neu');
  }
  return { daten, z: zustand, s: sicherung };
}

function passphrasePruefen(passphrase: string): void {
  if (passphrase !== VORSCHAU_PASSPHRASE) {
    throw fehler('falsche_passphrase', 'Die Passphrase stimmt nicht.');
  }
}

export function mussOffenSein(z: Zustand): void {
  if (!z.offen) {
    throw fehler('sonstiges', 'Der Haushalt ist gesperrt. Bitte zuerst öffnen.');
  }
}

export function mussAendernDuerfen(z: Zustand): void {
  mussOffenSein(z);
  if (z.nur_lesen) {
    throw fehler('nur_lesen', 'Der Haushalt ist nur zum Ansehen geöffnet. Ändern geht hier nicht.');
  }
}

/** R2: Der nachgespielte Zustand, ob offen oder nicht (für die Befehle am Speicherort). */
export async function vorschauZustand(): Promise<{
  daten: VorschauDaten;
  zustand: Zustand;
}> {
  const { daten, z } = await vorbereiten();
  return { daten, zustand: z };
}

/** Antworten für eine Gruppe von Befehlen (z. B. die eines Arbeitspakets). */
export type TeilAntworten<B extends { [K in keyof B]: { args: unknown; antwort: unknown } }> = {
  [K in keyof B]: (args: B[K]['args']) => Promise<B[K]['antwort']>;
};

/**
 * Für die Vorschau-Antworten der Arbeitspakete: geladene Beispieldaten und der nachgespielte Zustand.
 * Wirft wie der Kern, wenn der Haushalt gesperrt ist.
 */
export async function vorschauOffen(aendern = false): Promise<{ daten: VorschauDaten; zustand: Zustand }> {
  const { daten, z } = await vorbereiten();
  if (aendern) mussAendernDuerfen(z);
  else mussOffenSein(z);
  return { daten, zustand: z };
}

const basisAntworten: TeilAntworten<BasisBefehle> = {
  async zustand() {
    const { z } = await vorbereiten();
    return { ...z };
  },

  async entsperren(args) {
    const { z, s } = await vorbereiten();
    passphrasePruefen(args.passphrase);
    if (z.sperre && !args.nurLesen) {
      throw fehler('gesperrt', 'Die Datei ist gerade woanders geöffnet.', z.sperre);
    }
    z.offen = true;
    z.beispiel = true;
    z.nur_lesen = args.nurLesen;
    s.nur_lesen = args.nurLesen;
    return { ...z };
  },

  async sperre_uebernehmen(args) {
    const { z, s } = await vorbereiten();
    passphrasePruefen(args.passphrase);
    z.sperre = null;
    z.offen = true;
    z.beispiel = true;
    z.nur_lesen = false;
    s.nur_lesen = false;
    return { ...z };
  },

  async haushalt_anlegen(args) {
    const { z, s } = await vorbereiten();
    if (args.name.trim() === '') {
      throw fehler('ungueltig', 'Bitte einen Namen für den Haushalt eingeben.');
    }
    if (args.passphrase.length < 8) {
      throw fehler('ungueltig', 'Die Passphrase braucht mindestens 8 Zeichen.');
    }
    z.offen = true;
    z.beispiel = true;
    z.nur_lesen = false;
    z.datei_vorhanden = true;
    z.haushalt = args.name.trim();
    z.sperre = null;
    s.nur_lesen = false;
    return { ...z };
  },

  async beispiel_oeffnen() {
    const { daten, z, s } = await vorbereiten();
    z.offen = true;
    z.beispiel = true;
    z.nur_lesen = false;
    z.haushalt = daten.start.haushalt;
    s.nur_lesen = false;
    return { ...z };
  },

  async sperren() {
    const { z } = await vorbereiten();
    z.offen = false;
    z.nur_lesen = false;
    return { ...z };
  },

  async start_ansicht() {
    const { daten, z } = await vorbereiten();
    mussOffenSein(z);
    return daten.start;
  },

  async konten_ansicht() {
    const { daten, z } = await vorbereiten();
    mussOffenSein(z);
    return daten.konten;
  },

  async sicherung_ansicht() {
    const { z, s } = await vorbereiten();
    mussOffenSein(z);
    return { ...s };
  },

  async sicherungsziel_waehlen() {
    // Die Vorschau kann keinen Ordnerdialog öffnen: Das Ziel bleibt, wie es ist.
    const { z, s } = await vorbereiten();
    mussAendernDuerfen(z);
    return { ...s };
  },

  async sicherung_erstellen() {
    const { z } = await vorbereiten();
    mussAendernDuerfen(z);
    return 'Vorschau: Hier würde jetzt gesichert. Es wurde nichts geschrieben.';
  },

  async sicherung_pruefen() {
    const { daten, z } = await vorbereiten();
    mussOffenSein(z);
    return {
      in_ordnung: true,
      text: 'Vorschau: Hier würde die neueste Sicherung geöffnet und geprüft.',
      konten: daten.konten.konten.length,
      umsaetze: 0,
    };
  },

  async einstellung_setzen(args) {
    const { z, s } = await vorbereiten();
    mussAendernDuerfen(z);
    s.einstellungen = s.einstellungen.map((e) =>
      e.schluessel === args.schluessel ? { ...e, wert: args.wert, geaendert: args.wert !== e.standard } : e,
    );
    if (args.schluessel === SCHLUESSEL_SPERREN) {
      const minuten = Number(args.wert);
      if (Number.isFinite(minuten) && minuten > 0) {
        z.sperren_nach_minuten = minuten;
      }
    }
    return { ...s };
  },

  async ordner_oeffnen() {
    // Im Browser gibt es keinen Windows-Explorer – es passiert nichts.
    return null;
  },
};

const antworten = {
  ...basisAntworten,
  ...importAntworten,
  ...eingangAntworten,
  ...buchungenAntworten,
  ...aufgabenAntworten,
  ...planAntworten,
  ...schreibenAntworten,
  ...abschlussAntworten,
  ...vertraegeAntworten,
  ...besitzAntworten,
  ...kiAntworten,
  ...steuermappeAntworten,
  ...betriebAntworten,
  ...paperlessAntworten,
  ...nebenkostenAntworten,
  ...einstellungenAntworten,
  ...kurseAntworten,
  ...notfallAntworten,
  ...ordnerAntworten,
  ...speicherortAntworten,

  ...vorschlaegeAntworten,
  ...auswertungAntworten,
  ...berichteAntworten,
  ...analyseAntworten,
  ...updateAntworten,
  ...jahresabschlussAntworten,
  // Schritt 8 · A (nach den KI-Antworten: „Abbrechen“ wirkt auch auf das Warten des Assistenten)
  ...assistentAntworten,
  // Schritt 10 · B2b
  ...befehlsleisteAntworten,
  ...vergleichAntworten,
  ...assistentKi,
  // Schritt 10 · C
  ...kontenAntworten,
} satisfies TeilAntworten<Befehle>;

export async function vorschauAufrufen<K extends keyof Befehle>(
  befehl: K,
  args?: Befehle[K]['args'],
): Promise<Befehle[K]['antwort']> {
  const antwort = antworten[befehl] as (a: Befehle[K]['args']) => Promise<Befehle[K]['antwort']>;
  return antwort(args as Befehle[K]['args']);
}
