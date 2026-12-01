// Vorschau-Antworten von S2 für den Browser (ohne Programmkern).
// Daten: vorschauDaten()['betriebe' | 'betrieb_suche' | 'uebergabe'] – erzeugt in crates/kern/src/vorschau_daten/betrieb.rs.
// Ändern wird hier nur nachgespielt: Es wird nichts gespeichert, die Ansichten bleiben wie im Kern erzeugt.

import type { BetriebBefehle, BetriebeAnsicht, BuchungZeile, UebergabeAnsicht } from '../vertrag/betrieb';
import { fehler, vorschauOffen, type TeilAntworten } from '../vorschau';

async function nurNachspielen(): Promise<null> {
  await vorschauOffen(true);
  return null;
}

async function nummer(): Promise<number> {
  await vorschauOffen(true);
  return 0;
}

/** Wie der Kern: klein, Umlaute umschrieben – nur für die nachgespielte Suche. */
function normalisieren(text: string): string {
  return text.toLowerCase().replace(/ä/g, 'ae').replace(/ö/g, 'oe').replace(/ü/g, 'ue').replace(/ß/g, 'ss');
}

const DATUM = /^\d{1,2}\.\d{1,2}\.\d{4}$/;
const BETRAG = /^\d{1,3}(\.?\d{3})*(,\d{1,2})?$/;

function datumPruefen(text: string, was: string): void {
  if (!DATUM.test(text.trim())) {
    throw fehler('ungueltig', `Bitte ${was} als Datum angeben, zum Beispiel 30.11.2026.`);
  }
}

function betragPruefen(text: string, was: string): void {
  if (!BETRAG.test(text.trim())) {
    throw fehler('ungueltig', `Bitte ${was} größer als 0 und ohne Minus eingeben.`);
  }
}

export const antworten: TeilAntworten<BetriebBefehle> = {
  async betriebe_ansicht({ betriebId, jahr }) {
    const { daten, zustand } = await vorschauOffen();
    const alle = daten['betriebe'] as Record<string, BetriebeAnsicht>;
    const start = daten['betriebe_start'] as string | null;
    const schluessel = Object.keys(alle);
    const wunsch =
      schluessel.find((s) => s === `${betriebId}:${jahr}`) ??
      // Betrieb gewählt, Jahr offen: sein neuestes Jahr.
      (betriebId !== null
        ? schluessel
            .filter((s) => s.startsWith(`${betriebId}:`))
            .sort()
            .pop()
        : undefined) ??
      start ??
      schluessel[0];
    const ansicht = wunsch ? alle[wunsch] : undefined;
    if (!ansicht) throw fehler('sonstiges', 'Die Beispieldaten für die Betriebe fehlen.');
    return { ...structuredClone(ansicht), nur_lesen: zustand.nur_lesen };
  },

  async betrieb_speichern({ eingabe }) {
    await vorschauOffen(true);
    if (eingabe.name.trim() === '') throw fehler('ungueltig', 'Der Betrieb braucht einen Namen.');
    return eingabe.id ?? 0;
  },

  async betrieb_ust_setzen({ ab }) {
    await vorschauOffen(true);
    datumPruefen(ab, 'den Tag');
    return null;
  },
  betrieb_ust_entfernen: nurNachspielen,

  async betrieb_buchungen_suchen({ betriebId, jahr, text }) {
    const { daten } = await vorschauOffen();
    const alle = (daten['betrieb_suche'] as Record<string, BuchungZeile[]>)[`${betriebId}:${jahr}`] ?? [];
    const woerter = normalisieren(text).split(/\s+/).filter(Boolean);
    return alle
      .filter((b) => {
        const heu = normalisieren(`${b.titel} ${b.unter} ${b.betrag.text} ${b.eingabe.text}`);
        return woerter.every((w) => heu.includes(w));
      })
      .slice(0, 30);
  },

  async betrieb_posten_speichern({ eingabe }) {
    await vorschauOffen(true);
    if (eingabe.umsatz_id === null) {
      datumPruefen(eingabe.zahlungsdatum, 'das Zahlungsdatum');
      betragPruefen(eingabe.betrag, 'den Betrag');
    }
    if (eingabe.art === 'ausgabe' && eingabe.zeile === '') {
      throw fehler('ungueltig', 'Bitte wählen, in welche Zeile der EÜR die Ausgabe gehört.');
    }
    return eingabe.id ?? 0;
  },
  betrieb_posten_entfernen: nurNachspielen,
  betrieb_jahreswechsel: nurNachspielen,

  async betrieb_rechnung_speichern({ eingabe }) {
    await vorschauOffen(true);
    if (eingabe.partner.trim() === '') throw fehler('ungueltig', 'Bitte angeben, wer zahlen soll.');
    datumPruefen(eingabe.rechnungsdatum, 'das Rechnungsdatum');
    betragPruefen(eingabe.betrag, 'den Rechnungsbetrag');
    return eingabe.id ?? 0;
  },
  betrieb_rechnung_loeschen: nurNachspielen,
  betrieb_rechnung_aufgeben: nurNachspielen,

  async betrieb_rechnung_erwartet({ tagText }) {
    await vorschauOffen(true);
    if (tagText.trim() !== '') datumPruefen(tagText, 'den erwarteten Tag');
    return null;
  },
  betrieb_rechnung_zahlung: nummer,

  async betrieb_rechnung_bar({ tagText, betragText }) {
    await vorschauOffen(true);
    datumPruefen(tagText, 'den Tag der Zahlung');
    betragPruefen(betragText, 'den Betrag');
    return 0;
  },

  async betrieb_anlage_speichern({ eingabe }) {
    await vorschauOffen(true);
    if (eingabe.name.trim() === '') throw fehler('ungueltig', 'Die Anlage braucht einen Namen.');
    datumPruefen(eingabe.angeschafft, 'das Kaufdatum');
    betragPruefen(eingabe.kosten, 'die Anschaffungskosten');
    return eingabe.id ?? 0;
  },
  betrieb_anlage_entfernen: nurNachspielen,

  async betrieb_steuer_speichern({ eingabe }) {
    await vorschauOffen(true);
    betragPruefen(eingabe.betrag, 'den Betrag');
    datumPruefen(eingabe.faellig, 'die Fälligkeit');
    return eingabe.id ?? 0;
  },
  betrieb_steuer_loeschen: nurNachspielen,
  betrieb_steuer_zahlung: nurNachspielen,
  betrieb_ruecklage_einrichten: nummer,

  async uebergabe_ansicht({ jahr }) {
    const { daten, zustand } = await vorschauOffen();
    const alle = daten['uebergabe'] as Record<string, UebergabeAnsicht>;
    const jahre = Object.keys(alle).sort().reverse();
    const ansicht = alle[String(jahr)] ?? (jahre[0] ? alle[jahre[0]] : undefined);
    if (!ansicht) throw fehler('sonstiges', 'Die Beispieldaten für die Übergabe fehlen.');
    return { ...structuredClone(ansicht), nur_lesen: zustand.nur_lesen };
  },
  uebergabe_status_setzen: nurNachspielen,

  async uebergabe_bestaetigen() {
    await vorschauOffen(true);
    return 1;
  },

  async uebergabe_exportieren({ jahr }) {
    await vorschauOffen();
    return `Vorschau: Hier würde „Uebergabe-WISO-${jahr}.zip“ gespeichert. Es wurde nichts geschrieben.`;
  },
};
