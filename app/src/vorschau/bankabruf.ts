// Vorschau-Antworten von S3 für den Browser (ohne Programmkern).
// Daten: vorschauDaten()['bankabruf'] – erzeugt in crates/kern/src/vorschau_daten/bankabruf.rs.
// Der Abruf wird nur nachgespielt: Es gibt keine Verbindung zu einer Bank, gesendet wird nichts.
// Die Ergebnissätze kommen aus dem Kern (dort einmal mit `bankabruf::eintragen` erzeugt).
// Zum Ausprobieren: PIN „00000“ gilt als falsch, TAN „000000“ als falsch.

import type {
  AbrufAnsicht,
  AbrufBericht,
  AbrufSchritt,
  BankabrufBefehle,
  BankzugangAnsicht,
  BankzugangEingabe,
} from '../vertrag/bankabruf';
import { fehler, vorschauOffen, type TeilAntworten } from '../vorschau';

interface BankabrufDaten {
  ansicht: AbrufAnsicht;
  zugaenge: Record<string, BankzugangAnsicht>;
  abruf: { konto_id: number; bericht: AbrufBericht; ansicht: AbrufAnsicht };
  pruefung: Record<string, { bericht: AbrufBericht; zugang: BankzugangAnsicht }>;
  produktnummer_erklaerung: string;
}

interface Stand {
  daten: BankabrufDaten;
  ansicht: AbrufAnsicht;
  zugaenge: Record<string, BankzugangAnsicht>;
  produktnummer: boolean;
  laufend: { kontoId: number; entkoppelt: boolean; abfragen: number } | null;
}

let stand: Stand | null = null;

async function holen(aendern = false): Promise<Stand> {
  const { daten } = await vorschauOffen(aendern);
  if (!stand) {
    const d = structuredClone(daten['bankabruf'] as BankabrufDaten);
    stand = {
      daten: d,
      ansicht: structuredClone(d.ansicht),
      zugaenge: structuredClone(d.zugaenge),
      produktnummer: !d.ansicht.produktnummer_fehlt,
      laufend: null,
    };
  }
  return stand;
}

function zugang(s: Stand, kontoId: number): BankzugangAnsicht {
  let z = s.zugaenge[String(kontoId)];
  if (!z) {
    // Ein in der Vorschau neu angelegtes Konto hat noch keinen Bankzugang: wie ein anderes ohne.
    const vorlage = Object.values(s.zugaenge).find((x) => !x.eingerichtet);
    if (!vorlage) throw fehler('ungueltig', 'Dieses Konto gibt es nicht (mehr).');
    z = structuredClone(vorlage);
    s.zugaenge[String(kontoId)] = z;
  }
  z.produktnummer_eingetragen = s.produktnummer;
  return z;
}

function ansicht(s: Stand): AbrufAnsicht {
  const a = structuredClone(s.ansicht);
  a.produktnummer_fehlt = !s.produktnummer;
  if (s.produktnummer && a.hinweis.startsWith('Für den Abruf fehlt')) a.hinweis = '';
  return a;
}

function kontoName(s: Stand, kontoId: number): string {
  return s.ansicht.konten.find((k) => k.konto_id === kontoId)?.name ?? 'dieses Konto';
}

function bankName(s: Stand, kontoId: number): string {
  return s.ansicht.gruppen.find((g) => g.konto_id === kontoId)?.titel.replace('PIN für ', '') ?? 'die Bank';
}

const PIN_FALSCH =
  'Die Bank hat die Anmeldung abgelehnt: PIN oder Benutzerkennung stimmt nicht. Bitte prüfen – nach mehreren Fehlversuchen sperrt die Bank den Zugang.';

function pruefen(e: BankzugangEingabe): void {
  if (!/^\d{8}$/.test(e.blz.replace(/\s/g, ''))) throw fehler('ungueltig', 'Die Bankleitzahl hat 8 Ziffern.');
  if (!/^https:\/\/[^/\s]+\.[^\s]+$|^http:\/\/(127\.0\.0\.1|localhost)([:/]|$)/.test(e.adresse.trim())) {
    throw fehler(
      'ungueltig',
      'Die FinTS-Adresse muss mit https:// beginnen, z. B. https://fints.example.invalid/fints. Die Bank nennt sie auf ihren Seiten zum Online-Banking mit Finanzsoftware.',
    );
  }
  if (e.benutzerkennung.trim() === '') {
    throw fehler('ungueltig', 'Bitte die Benutzerkennung (Anmeldename oder Legitimations-ID) fürs Online-Banking eingeben.');
  }
}

function fertig(s: Stand, kontoId: number): AbrufSchritt {
  s.laufend = null;
  if (kontoId === s.daten.abruf.konto_id) {
    s.ansicht = structuredClone(s.daten.abruf.ansicht);
    return { art: 'fertig', bericht: structuredClone(s.daten.abruf.bericht) };
  }
  return {
    art: 'fertig',
    bericht: {
      erfolg: true,
      text: `Vorschau: Für ${kontoName(s, kontoId)} gibt es keine Beispielumsätze. Es wurde nichts gebucht.`,
      konten: [],
    },
  };
}

// T4 · TAN-Grafik. Mit `&tan=bild` in der Adresse spielt die Vorschau eine Bank nach, die zur TAN
// eine Grafik schickt (photoTAN), mit `&tan=flicker` eine mit Flickercode (chipTAN).
// Das Bild ist ein erfundenes Muster – kein echter Code, es lässt sich mit keiner App lesen.
const MUSTER_PNG =
  'iVBORw0KGgoAAAANSUhEUgAAACEAAAAhAQAAAAB/n//CAAAAsklEQVR42mP4DwIMEPJARiXjf4b7tcK1/xku+si7AkkXRxAZIwwk79fdBYofqNsKVPP/zFug+tPz4sP/MzwV9ZL/z/D+fkzxf4bDmw93/2f4xfr/7X+Gy1xZv/8zfHud//M/w5/yEsv/DM8L1wLNefFRe/V/hoPL95j/Z3jo068I1CVfyQw080vZfaD5hYfeA+2qUVoLtLfugzCQ9FYCuaGW4S3IDRZA8w/Ef38NczOYBACrgnLuR5CW7AAAAABJRU5ErkJggg==';
const FLICKER_SATZ =
  'Dieses Verfahren zeigt das Programm noch nicht – bitte ein anderes TAN-Verfahren wählen (im Bankzugang des Kontos).';

function tanFrage(bank: string, verfahren: string): AbrufSchritt {
  const art = new URLSearchParams(window.location.search).get('tan');
  const frage = {
    art: 'tan' as const,
    titel: `TAN für ${bank}`,
    verfahren,
    text: 'Bitte die TAN eingeben.\nAuftrag: Umsätze abrufen',
    entkoppelt: false,
    abstand_ms: 0,
    bild: null,
    hinweis: null,
  };
  if (art === 'bild') {
    return {
      ...frage,
      verfahren: 'photoTAN',
      text: 'Bitte die Grafik mit der App der Bank scannen und die angezeigte TAN eingeben.\nAuftrag: Umsätze abrufen',
      bild: { medientyp: 'image/png', base64: MUSTER_PNG },
    };
  }
  if (art === 'flicker') {
    return { ...frage, verfahren: 'chipTAN optisch', text: 'Bitte die TAN eingeben (chipTAN optisch).', hinweis: FLICKER_SATZ };
  }
  return frage;
}

export const antworten: TeilAntworten<BankabrufBefehle> = {
  async bankabruf_ansicht() {
    return ansicht(await holen());
  },

  async bankzugang_ansicht(args) {
    return structuredClone(zugang(await holen(), args.kontoId));
  },

  async bankzugang_speichern(args) {
    const s = await holen(true);
    const z = zugang(s, args.kontoId);
    pruefen(args.zugang);
    const e = { ...args.zugang, blz: args.zugang.blz.replace(/\s/g, ''), adresse: args.zugang.adresse.trim() };
    const gleich = z.eingerichtet && z.eingabe.blz === e.blz && z.eingabe.adresse === e.adresse && z.eingabe.benutzerkennung === e.benutzerkennung;
    if (!gleich) {
      z.verfahren = [];
      z.bank_konten = [];
      e.tan_verfahren = '';
      e.bank_iban = '';
      z.stand = 'Noch nicht geprüft. „Verbindung prüfen“ holt TAN-Verfahren und Konten der Bank.';
    }
    z.eingabe = e;
    z.eingerichtet = true;
    return { text: `Bankzugang für „${kontoName(s, args.kontoId)}“ gespeichert.`, ansicht: structuredClone(z) };
  },

  async bankzugang_entfernen(args) {
    const s = await holen(true);
    const z = zugang(s, args.kontoId);
    z.eingerichtet = false;
    z.eingabe = { blz: '', adresse: '', benutzerkennung: '', tan_verfahren: '', tan_medium: '', bank_iban: '' };
    z.verfahren = [];
    z.bank_konten = [];
    return { text: `Bankzugang für „${kontoName(s, args.kontoId)}“ entfernt.`, ansicht: structuredClone(z) };
  },

  async bankabruf_produktnummer_setzen(args) {
    const s = await holen(true);
    const wert = args.wert.trim();
    if (wert !== '' && !/^[A-Za-z0-9-]{1,30}$/.test(wert)) {
      throw fehler('ungueltig', 'Die Produktnummer besteht aus Buchstaben und Ziffern (höchstens 30 Zeichen).');
    }
    s.produktnummer = wert !== '';
    return {
      text: wert === '' ? 'Produktnummer entfernt. Ohne sie ist kein Bankabruf möglich.' : 'Produktnummer gespeichert.',
      ansicht: structuredClone(zugang(s, args.kontoId)),
    };
  },

  async bankabruf_starten(args) {
    const s = await holen(true);
    s.laufend = null;
    if (!s.produktnummer) {
      throw fehler(
        'ungueltig',
        `Für den Bankabruf fehlt die FinTS-Produktnummer. Sie wird einmal für alle Konten unter System › Anbindungen › Bank eingetragen. ${s.daten.produktnummer_erklaerung}`,
      );
    }
    const z = zugang(s, args.kontoId);
    if (!z.eingerichtet) throw fehler('ungueltig', 'Für dieses Konto ist noch kein Bankzugang eingerichtet.');
    if (args.pin.trim() === '') throw fehler('ungueltig', 'Bitte die PIN eingeben.');
    if (args.pin === '00000') throw fehler('ungueltig', PIN_FALSCH);
    if (args.nurPruefen) {
      const p = s.daten.pruefung[String(args.kontoId)];
      if (p) {
        s.zugaenge[String(args.kontoId)] = structuredClone(p.zugang);
        return { art: 'fertig', bericht: structuredClone(p.bericht) };
      }
      return {
        art: 'fertig',
        bericht: { erfolg: true, text: `Vorschau: Die Verbindung zu ${bankName(s, args.kontoId)} würde jetzt geprüft. Es wurde nichts gesendet.`, konten: [] },
      };
    }
    const code = z.eingabe.tan_verfahren;
    if (code === '') {
      const namen = z.verfahren.map((v) => `„${v.text}“`).join(', ');
      return {
        art: 'fertig',
        bericht: {
          erfolg: false,
          text: namen ? `Bitte im Bankzugang ein TAN-Verfahren wählen: ${namen}.` : 'Bitte im Bankzugang zuerst „Verbindung prüfen“.',
          konten: [],
        },
      };
    }
    // In den Beispieldaten ist „946“ die Freigabe in der App, alles andere TAN-Eingabe.
    const entkoppelt = code === '946';
    const verfahren = z.verfahren.find((v) => v.wert === code)?.text ?? '';
    s.laufend = { kontoId: args.kontoId, entkoppelt, abfragen: 0 };
    const bank = bankName(s, args.kontoId);
    return entkoppelt
      ? {
          art: 'tan',
          titel: `Freigabe für ${bank}`,
          verfahren,
          text: `Bitte den Abruf in der App der Bank freigeben (${verfahren}).`,
          entkoppelt: true,
          abstand_ms: 800,
          bild: null,
          hinweis: null,
        }
      : tanFrage(bank, verfahren);
  },

  async bankabruf_tan(args) {
    const s = await holen(true);
    const l = s.laufend;
    if (!l || l.entkoppelt) throw fehler('ungueltig', 'Es wartet keine Rückfrage der Bank (mehr). Bitte den Abruf neu starten.');
    if (args.tan.trim() === '') throw fehler('ungueltig', 'Bitte die TAN eingeben.');
    if (args.tan === '000000') {
      s.laufend = null;
      throw fehler('ungueltig', 'Die TAN stimmt nicht oder ist abgelaufen. Bitte den Abruf neu starten.');
    }
    return fertig(s, l.kontoId);
  },

  async bankabruf_weiter() {
    const s = await holen(true);
    const l = s.laufend;
    if (!l || !l.entkoppelt) throw fehler('ungueltig', 'Es wartet keine Rückfrage der Bank (mehr). Bitte den Abruf neu starten.');
    l.abfragen += 1;
    if (l.abfragen < 2) {
      const verfahren = zugang(s, l.kontoId).verfahren.find((v) => v.wert === '946')?.text ?? '';
      return {
        art: 'tan',
        titel: `Freigabe für ${bankName(s, l.kontoId)}`,
        verfahren,
        text: `Bitte den Abruf in der App der Bank freigeben (${verfahren}).`,
        entkoppelt: true,
        abstand_ms: 800,
        bild: null,
        hinweis: null,
      };
    }
    return fertig(s, l.kontoId);
  },

  async bankabruf_abbrechen() {
    const s = await holen();
    s.laufend = null;
    return null;
  },
};
