// Vorschau-Antworten von S4 für den Browser (ohne Programmkern).
// Daten: vorschauDaten()['<schlüssel>'] – erzeugt in crates/kern/src/vorschau_daten/paperless.rs.
// Im Browser geht nie etwas ins Netz: Paperless und der PSD2-Dienst werden nur nachgespielt.
// Im Beispielhaushalt ist beides aus; beim Einschalten zeigt die Vorschau die im Kern erzeugten
// Zustände „eingeschaltet“ (Texte und Zahlen stammen also weiter aus dem Kern).

import type {
  PaperlessAnsicht,
  PaperlessBefehle,
  Psd2AbrufKonto,
  Psd2Ansicht,
  Psd2Dienst,
  Psd2Schritt,
} from '../vertrag/paperless';
import { fehler, vorschauOffen, type TeilAntworten } from '../vorschau';

const NUR_VORSCHAU_PAPERLESS =
  'Vorschau: Im Browser gibt es keine Verbindung zu Paperless. Es wurde nichts abgefragt.';
const NUR_VORSCHAU_PSD2 = 'Vorschau: Im Browser gibt es keine Verbindung zum PSD2-Dienst. Es wurde nichts abgerufen.';

// ── Paperless ────────────────────────────────────────────────────────────────

let aus: PaperlessAnsicht | null = null;
let ein: PaperlessAnsicht | null = null;
let aktiv = false;

async function paperless(aendern = false): Promise<PaperlessAnsicht> {
  const { daten, zustand } = await vorschauOffen(aendern);
  aus ??= structuredClone(daten['paperless_ansicht'] as PaperlessAnsicht);
  ein ??= structuredClone(daten['paperless_ansicht_ein'] as PaperlessAnsicht);
  const a = aktiv ? ein : aus;
  a.nur_lesen = zustand.nur_lesen;
  return a;
}

function ganzeZahl(wert: string, von: number, bis: number, was: string): string {
  const zahl = /^\d+$/.test(wert.trim()) ? Number(wert.trim()) : Number.NaN;
  if (!(zahl >= von && zahl <= bis)) {
    throw fehler('ungueltig', `${was}: Bitte eine ganze Zahl von ${von} bis ${bis} eingeben.`);
  }
  return String(zahl);
}

// ── PSD2 ─────────────────────────────────────────────────────────────────────

type Psd2Zustaende = Record<Exclude<Psd2Schritt, 'abgelaufen'>, Psd2Ansicht>;

interface Psd2Stand {
  schritt: Exclude<Psd2Schritt, 'abgelaufen' | 'dienst_fehlt'>;
  bank: string;
}

const psd2Konten = new Map<number, Psd2Stand>();
/** T4: Der Startzustand aus der Adresse (`&psd2=verbunden`) ist schon angewendet. */
let psd2Start = false;
/** Die Angaben zum Dienst gelten für alle Konten. */
let dienst: Psd2Dienst | null = null;

async function psd2(kontoId: number, aendern = false): Promise<{ ansicht: Psd2Ansicht; stand: Psd2Stand }> {
  const { daten, zustand } = await vorschauOffen(aendern);
  const alle = daten['psd2_vorschau'] as Record<string, Psd2Zustaende>;
  const zustaende = alle[String(kontoId)];
  if (!zustaende) throw fehler('ungueltig', 'Dieses Konto gibt es nicht mehr.');
  dienst ??= structuredClone(zustaende.dienst_fehlt.dienst);
  let stand = psd2Konten.get(kontoId);
  if (!stand) {
    stand = { schritt: 'aus', bank: '' };
    psd2Konten.set(kontoId, stand);
  }
  const schritt = stand.schritt !== 'aus' && !dienst.vollstaendig ? 'dienst_fehlt' : stand.schritt;
  const ansicht = structuredClone(zustaende[schritt]);
  ansicht.dienst = { ...dienst };
  ansicht.nur_lesen = zustand.nur_lesen;
  if (stand.schritt !== 'aus') ansicht.bank = stand.bank;
  if (zustand.nur_lesen) ansicht.abrufbar = false;
  return { ansicht, stand };
}

export const antworten: TeilAntworten<PaperlessBefehle> = {
  async paperless_ansicht() {
    return structuredClone(await paperless());
  },

  async paperless_einstellung_setzen(args) {
    await paperless(true);
    const { schluessel } = args;
    const wert = args.wert.trim();
    if (schluessel === 'paperless.aktiv') {
      aktiv = wert === 'ja';
    } else {
      // Die Angaben gelten für beide nachgespielten Zustände.
      for (const a of [aus!, ein!]) {
        if (schluessel === 'paperless.adresse') {
          if (wert !== '' && !/^https?:\/\/[^\s@?#]+$/.test(wert)) {
            throw fehler(
              'ungueltig',
              'Die Adresse muss mit https:// oder http:// beginnen, so wie sie im Browser steht.',
            );
          }
          a.adresse = wert.replace(/\/+$/, '');
        } else if (schluessel === 'paperless.token') {
          a.token_eingetragen = wert !== '';
        } else if (schluessel === 'paperless.abstand_minuten') {
          a.abstand_minuten = ganzeZahl(wert, 1, 1440, 'Abstand in Minuten');
        } else if (schluessel === 'paperless.melden_nach_tagen') {
          a.melden_nach_tagen = ganzeZahl(wert, 0, 60, 'Tage');
        } else {
          throw fehler('ungueltig', 'Diese Einstellung gibt es hier nicht.');
        }
      }
    }
    return structuredClone(await paperless());
  },

  async paperless_typ_zuordnen(args) {
    const a = await paperless(true);
    a.typen = a.typen.map((t) => (t.id === args.typId ? { ...t, art: args.art } : t));
    return structuredClone(a);
  },

  async paperless_verbindung_pruefen() {
    const a = await paperless();
    return { text: NUR_VORSCHAU_PAPERLESS, ton: 'info' as const, ansicht: structuredClone(a) };
  },

  async paperless_jetzt_abholen() {
    const a = await paperless(true);
    return { text: NUR_VORSCHAU_PAPERLESS, ton: 'info' as const, ansicht: structuredClone(a) };
  },

  async psd2_ansicht(args) {
    return (await psd2(args.kontoId)).ansicht;
  },

  // T4: Zeilen der Karte „Umsätze abrufen“ – je Konto der im Kern erzeugte Text zum nachgespielten Zustand.
  // Mit `&psd2=verbunden` in der Adresse ist das PSD2-Konto der Beispieldaten schon verbunden.
  async psd2_abruf_konten() {
    const { daten, zustand } = await vorschauOffen();
    const alle = daten['psd2_abruf_vorschau'] as Record<string, Partial<Record<Psd2Schritt, Psd2AbrufKonto>>>;
    if (!psd2Start && new URLSearchParams(window.location.search).get('psd2') === 'verbunden') {
      // Das Konto, das im Beispielhaushalt über den PSD2-Dienst läuft (Tagesgeld); sonst das erste.
      const erstes =
        daten.konten.konten.find((k) => k.zugang === 'PSD2-Dienst')?.id ??
        Object.keys(alle).map(Number).sort((a, b) => a - b)[0];
      if (erstes !== undefined) {
        const { stand } = await psd2(erstes);
        dienst = { ...dienst!, anwendung_eingetragen: true, schluessel_eingetragen: true, rueckkehr_adresse: 'https://localhost/haushaltsbuch', vollstaendig: true };
        stand.schritt = 'verbunden';
        stand.bank = 'Beispielbank';
      }
    }
    psd2Start = true;
    const zeilen: Psd2AbrufKonto[] = [];
    for (const [kontoId, stand] of [...psd2Konten.entries()].sort((a, b) => a[0] - b[0])) {
      if (stand.schritt === 'aus') continue;
      const schritt = dienst && !dienst.vollstaendig ? 'dienst_fehlt' : stand.schritt;
      const zeile = alle[String(kontoId)]?.[schritt];
      if (!zeile) continue;
      zeilen.push({
        ...zeile,
        unter: stand.bank ? `${stand.bank} · über PSD2-Dienst` : zeile.unter,
        abrufbar: zeile.abrufbar && !zustand.nur_lesen,
      });
    }
    return zeilen;
  },

  async psd2_schalten(args) {
    const { stand } = await psd2(args.kontoId, true);
    stand.schritt = args.ein ? 'bank_fehlt' : 'aus';
    stand.bank = '';
    return (await psd2(args.kontoId)).ansicht;
  },

  async psd2_einstellung_setzen(args) {
    await psd2(args.kontoId, true);
    const d = dienst!;
    const wert = args.wert.trim();
    if (args.schluessel === 'psd2.adresse') {
      if (!/^https:\/\/\S+$/.test(wert)) {
        throw fehler('ungueltig', 'Die Adresse des Dienstes muss mit https:// beginnen.');
      }
      d.adresse = wert.replace(/\/+$/, '');
    } else if (args.schluessel === 'psd2.anwendung') {
      d.anwendung_eingetragen = wert !== '';
    } else if (args.schluessel === 'psd2.schluessel') {
      // Ob der Schlüssel taugt, prüft nur der Kern; die Vorschau merkt sich nur „eingetragen“.
      d.schluessel_eingetragen = wert !== '';
    } else if (args.schluessel === 'psd2.rueckkehr_adresse') {
      if (wert !== '' && !/^https:\/\/\S+$/.test(wert)) {
        throw fehler(
          'ungueltig',
          'Die Rückkehr-Adresse muss mit https:// beginnen – genau so, wie sie beim Dienst hinterlegt ist.',
        );
      }
      d.rueckkehr_adresse = wert;
    } else if (args.schluessel === 'psd2.gueltigkeit_tage') {
      d.gueltigkeit_tage = ganzeZahl(wert, 1, 180, 'Gültigkeit in Tagen');
    } else {
      throw fehler('ungueltig', 'Diese Einstellung gibt es hier nicht.');
    }
    d.vollstaendig = d.anwendung_eingetragen && d.schluessel_eingetragen && d.rueckkehr_adresse !== '';
    return (await psd2(args.kontoId)).ansicht;
  },

  async psd2_bank_setzen(args) {
    const { stand } = await psd2(args.kontoId, true);
    if (args.bank.trim() === '') {
      throw fehler('ungueltig', 'Bitte den Namen der Bank so eintragen, wie ihn der Dienst führt.');
    }
    if (!/^[A-Za-z]{2}$/.test(args.land.trim())) {
      throw fehler('ungueltig', 'Das Land besteht aus zwei Buchstaben, z. B. DE.');
    }
    stand.bank = args.bank.trim();
    if (stand.schritt === 'bank_fehlt') stand.schritt = 'zustimmung_fehlt';
    return (await psd2(args.kontoId)).ansicht;
  },

  async psd2_zustimmung_beginnen(args) {
    const { stand } = await psd2(args.kontoId, true);
    stand.schritt = 'wartet_auf_code';
    return {
      text: 'Vorschau: Im Programm öffnet sich jetzt die Seite Ihrer Bank im Browser. Hier wird das nur nachgespielt.',
      ton: 'info' as const,
      ansicht: (await psd2(args.kontoId)).ansicht,
    };
  },

  async psd2_zustimmung_oeffnen() {
    // Im Browser der Vorschau wird keine Bankseite geöffnet.
    return null;
  },

  async psd2_code_eintragen(args) {
    const { stand } = await psd2(args.kontoId, true);
    if (args.eingabe.trim() === '') {
      throw fehler(
        'ungueltig',
        'Darin steht kein Code. Bitte die ganze Adresse einfügen, auf der Sie nach der Zustimmung gelandet sind.',
      );
    }
    stand.schritt = 'verbunden';
    return {
      text: 'Vorschau: Die Zustimmung wurde nur nachgespielt. Mit einer Bank wurde nicht gesprochen.',
      ton: 'info' as const,
      ansicht: (await psd2(args.kontoId)).ansicht,
    };
  },

  async psd2_abrufen(args) {
    const { ansicht } = await psd2(args.kontoId, true);
    return { text: NUR_VORSCHAU_PSD2, ton: 'info' as const, ansicht };
  },
};
