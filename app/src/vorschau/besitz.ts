// Vorschau-Antworten von P4 für den Browser (ohne Programmkern).
// Daten: vorschauDaten()['besitz' …] – erzeugt in crates/kern/src/vorschau_daten/besitz.rs.
// Ändern wird hier nur nachgespielt: Es wird nichts gespeichert, die Ansichten bleiben wie im Kern erzeugt.

import type { Schreiben } from '../vertrag/schreiben';
import type {
  BelegDetails,
  BelegeAnsicht,
  BesitzAnsicht,
  BesitzBefehle,
  EnergieAnsicht,
  FotoAnsicht,
  FotoErgebnis,
  GegenstandDetails,
  SuchGruppe,
  SuchTreffer,
} from '../vertrag/besitz';
import { fehler, vorschauOffen, type TeilAntworten } from '../vorschau';

interface IndexEintrag {
  gruppe: string;
  /** Vom Kern normalisierter Text (klein, ä → ae …). */
  text: string;
  treffer: SuchTreffer;
}

const GRUPPEN = [
  'Seiten',
  'Buchungen',
  'Gegenstände',
  'Dokumente',
  'Verträge',
  'Konten',
  'Zähler',
  // T4
  'Betriebe',
  'Rechnungen',
  'Steuerfälle',
  'Nebenkostenabrechnungen',
];
const JE_GRUPPE = 6;
const PLATZHALTER_MANGEL = '[Bitte den Mangel genau beschreiben: was, seit wann, wie oft]';

/** Wie kern::suche::normalisieren – nur für die nachgespielte Suche der Vorschau. */
function normalisieren(text: string): string {
  return text
    .toLowerCase()
    .replace(/ä/g, 'ae')
    .replace(/ö/g, 'oe')
    .replace(/ü/g, 'ue')
    .replace(/ß/g, 'ss')
    .normalize('NFD')
    .replace(/[̀-ͯ]/g, '');
}

async function daten<T>(schluessel: string, aendern = false): Promise<T> {
  const { daten } = await vorschauOffen(aendern);
  return daten[schluessel] as T;
}

async function eintrag<T>(schluessel: string, id: number): Promise<T> {
  const alle = await daten<Record<string, T>>(schluessel);
  const wert = alle[String(id)];
  if (!wert) throw fehler('ungueltig', 'Diesen Eintrag gibt es nicht mehr.');
  return structuredClone(wert);
}

/** U2: „Foto ablesen“ mit dem Beispielfoto, vom Kern durchgespielt (crates/kern/src/vorschau_daten/besitz.rs). */
interface FotoDemo {
  /** Eindeutig gelesen und eingetragen. */
  eindeutig: FotoErgebnis;
  /** Zwei mögliche Stände: Rückfrage. */
  rueckfrage: FotoErgebnis;
  /** Je Antwort auf die Rückfrage: was danach im Panel steht. */
  nach_antwort: Record<string, FotoErgebnis>;
  /** Die Antwort, nach der derselbe Stand eingetragen ist wie im eindeutigen Fall. */
  antwort_wie_eindeutig: string;
  /** Energie mit der neuen Ablesung samt Foto. */
  ansicht: EnergieAnsicht;
  fotos: Record<string, FotoAnsicht>;
}

/** Nach „Foto ablesen“ zeigt die Vorschau die Ansicht mit der neuen Ablesung (bis zum Neuladen). */
let fotoAbgelesen = false;

/** ?zaehlerfoto=rueckfrage spielt den Fall „zwei mögliche Stände“ nach, sonst „eindeutig“. */
function fotoFall(): 'eindeutig' | 'rueckfrage' {
  return new URLSearchParams(window.location.search).get('zaehlerfoto') === 'rueckfrage' ? 'rueckfrage' : 'eindeutig';
}

async function nurNachspielen(): Promise<null> {
  await vorschauOffen(true);
  return null;
}

export const antworten: TeilAntworten<BesitzBefehle> = {
  async besitz_ansicht() {
    const { daten: d, zustand } = await vorschauOffen();
    return { ...(d['besitz'] as BesitzAnsicht), nur_lesen: zustand.nur_lesen };
  },

  async besitz_gegenstand({ id }) {
    const { zustand } = await vorschauOffen();
    const details = await eintrag<GegenstandDetails>('besitz_gegenstaende', id);
    return { ...details, nur_lesen: zustand.nur_lesen };
  },

  async besitz_gegenstand_speichern({ eingabe }) {
    await vorschauOffen(true);
    if (eingabe.name.trim() === '') throw fehler('ungueltig', 'Der Gegenstand braucht einen Namen.');
    return eingabe.id ?? 0;
  },

  besitz_gegenstand_entfernen: nurNachspielen,
  besitz_zahlung: nurNachspielen,
  besitz_rueckgabe: nurNachspielen,

  async besitz_maengel_schreiben({ kaufId, beschreibung }) {
    const s = await eintrag<Schreiben>('besitz_maengel', kaufId);
    const text = beschreibung.trim();
    if (text === '') return s;
    return { ...s, text: s.text.replace(PLATZHALTER_MANGEL, text), brief: s.brief.replace(PLATZHALTER_MANGEL, text) };
  },

  async besitz_belege({ anfrage }) {
    const alle = structuredClone(await daten<BelegeAnsicht>('besitz_belege'));
    const details = await daten<Record<string, BelegDetails>>('besitz_beleg');
    const woerter = normalisieren(anfrage.text).split(/\s+/).filter(Boolean);
    const gesamt = alle.belege.length;
    alle.belege = alle.belege.filter((b) => {
      const art = anfrage.art === '' || b.art.text === alle.arten.find((a) => a.wert === anfrage.art)?.text;
      const jahr = anfrage.jahr === '' || b.unter.includes(`.${anfrage.jahr}`);
      const text = normalisieren(`${b.titel} ${b.unter} ${details[String(b.id)]?.text ?? ''}`);
      return art && jahr && woerter.every((w) => text.includes(w));
    });
    if (alle.belege.length !== gesamt) {
      alle.zusammenfassung = `${alle.belege.length} von ${gesamt} ${gesamt === 1 ? 'Beleg' : 'Belegen'}`;
    }
    return alle;
  },

  async besitz_beleg({ id }) {
    const { zustand } = await vorschauOffen();
    return { ...(await eintrag<BelegDetails>('besitz_beleg', id)), nur_lesen: zustand.nur_lesen };
  },

  besitz_beleg_zuordnen: nurNachspielen,

  async energie_ansicht() {
    const { daten: d, zustand } = await vorschauOffen();
    const ansicht = fotoAbgelesen ? (d['energie_foto'] as FotoDemo).ansicht : (d['energie'] as EnergieAnsicht);
    return { ...ansicht, nur_lesen: zustand.nur_lesen };
  },

  async energie_zaehler_speichern({ eingabe }) {
    await vorschauOffen(true);
    return eingabe.id ?? 0;
  },
  energie_tarif_speichern: nurNachspielen,

  async energie_ablesung_erfassen({ stand }) {
    await vorschauOffen(true);
    if (!/^[\d.]+(,\d{1,3})?$/.test(stand.trim())) {
      throw fehler('ungueltig', 'Den Zählerstand bitte als Zahl angeben, z. B. 43.920,5.');
    }
    return null;
  },
  energie_ablesung_entfernen: nurNachspielen,

  async energie_foto_waehlen({ zaehlerId }) {
    // Die Vorschau kann keinen Dateidialog öffnen: Es wird das Beispielfoto „gewählt“.
    await vorschauOffen(true);
    const demo = await daten<FotoDemo>('energie_foto');
    const ergebnis = structuredClone(demo[fotoFall()]);
    if (ergebnis.zaehler_id !== zaehlerId) {
      throw fehler('ungueltig', 'Die Vorschau hat nur ein Beispielfoto für den Stromzähler.');
    }
    if (ergebnis.ton === 'gut') fotoAbgelesen = true;
    return ergebnis;
  },

  async energie_foto_antworten({ antwort }) {
    await vorschauOffen(true);
    const demo = await daten<FotoDemo>('energie_foto');
    const nachher = demo.nach_antwort[antwort];
    if (!nachher) throw fehler('ungueltig', 'Diese Antwort passt nicht zur Frage.');
    // Die Ansicht mit Foto passt nur zum Stand, den auch das eindeutige Beispiel einträgt.
    if (antwort === demo.antwort_wie_eindeutig) fotoAbgelesen = true;
    return structuredClone(nachher);
  },

  async energie_foto_eintragen({ stand }) {
    await vorschauOffen(true);
    if (!/^[\d.]+(,\d{1,3})?$/.test(stand.trim())) {
      throw fehler('ungueltig', 'Den Zählerstand bitte als Zahl angeben, z. B. 43.920,5.');
    }
    const demo = await daten<FotoDemo>('energie_foto');
    return {
      ...structuredClone(demo.rueckfrage),
      rueckfrage: null,
      selbst_eintragen: false,
      ton: 'info',
      satz: 'In der Vorschau wird nichts gespeichert.',
    };
  },

  async energie_foto({ dokumentId }) {
    const demo = await daten<FotoDemo>('energie_foto');
    const foto = demo.fotos[String(dokumentId)];
    if (!foto) throw fehler('ungueltig', 'Dieses Foto gibt es nicht mehr.');
    return structuredClone(foto);
  },

  async suchen({ text }) {
    const index = await daten<IndexEintrag[]>('suche_index');
    const woerter = normalisieren(text).split(/\s+/).filter(Boolean);
    if (woerter.join('').length < 2) {
      return {
        gruppen: [],
        leer: 'Wonach suchen? Zum Beispiel Händler, Betrag, Gegenstand, Belegtext oder Seite.',
      };
    }
    const gruppen: SuchGruppe[] = [];
    for (const titel of GRUPPEN) {
      const treffer = index
        .filter((e) => e.gruppe === titel && woerter.every((w) => e.text.includes(w)))
        .map((e) => e.treffer);
      if (treffer.length === 0) continue;
      const mehr = treffer.length - JE_GRUPPE;
      gruppen.push({
        titel,
        treffer: treffer.slice(0, JE_GRUPPE),
        weitere: mehr > 0 ? `und ${mehr} ${mehr === 1 ? 'weiterer' : 'weitere'} – Suche genauer fassen` : null,
      });
    }
    return { gruppen, leer: gruppen.length === 0 ? `Nichts gefunden zu „${text.trim()}“.` : null };
  },
};
