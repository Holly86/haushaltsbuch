// Vorschau-Antworten von T4 für den Browser (ohne Programmkern).
// Daten: vorschauDaten()['kurse_ansicht'] und ['kurse_fremd'] – erzeugt in crates/kern/src/vorschau_daten/kurse.rs.
//
// Der Beispielhaushalt führt nur Euro. Mit `&fremdwaehrung=mit` (oder `ohne`, `alt`) in der Adresse
// zeigt die Vorschau zusätzlich ein erfundenes Konto in US-Dollar: mit aktuellem Kurs, ohne Kurs
// oder mit einem alten Kurs („vorläufig“). Start, Konten und Kurse kommen dann zusammen aus
// demselben im Kern gerechneten Zustand – darum beantwortet diese Datei in dem Fall auch
// `start_ansicht` und `konten_ansicht`. Ohne die Angabe bleibt alles, wie es ist.

import type { BasisBefehle, KontenAnsicht, StartAnsicht } from '../vertrag';
import type { KurseAnsicht, KurseBefehle } from '../vertrag/kurse';
import { fehler, vorschauOffen, type TeilAntworten } from '../vorschau';

type Name = 'ohne' | 'alt' | 'mit' | 'neu';
interface Zustand {
  start: StartAnsicht;
  konten: KontenAnsicht;
  kurse: KurseAnsicht;
}
type Fremd = Record<Name, Zustand> & { neu_text: string };

let aktuell: Name | null | undefined;

function ausAdresse(): Name | null {
  const wert = new URLSearchParams(window.location.search).get('fremdwaehrung');
  if (wert === null) return null;
  return wert === 'ohne' || wert === 'alt' ? wert : 'mit';
}

async function zustand(aendern = false): Promise<{ z: Zustand | null; fremd: Fremd; nurLesen: boolean; eigene: KurseAnsicht }> {
  const { daten, zustand: programm } = await vorschauOffen(aendern);
  if (aktuell === undefined) aktuell = ausAdresse();
  const fremd = daten['kurse_fremd'] as Fremd;
  return {
    z: aktuell ? fremd[aktuell] : null,
    fremd,
    nurLesen: programm.nur_lesen,
    eigene: daten['kurse_ansicht'] as KurseAnsicht,
  };
}

type Befehle = KurseBefehle & Pick<BasisBefehle, 'start_ansicht' | 'konten_ansicht'>;

export const antworten: TeilAntworten<Befehle> = {
  async start_ansicht() {
    const { daten } = await vorschauOffen();
    return (await zustand()).z?.start ?? daten.start;
  },

  async konten_ansicht() {
    const { daten } = await vorschauOffen();
    return (await zustand()).z?.konten ?? daten.konten;
  },

  async kurse_ansicht() {
    const { z, nurLesen, eigene } = await zustand();
    return { ...(z?.kurse ?? eigene), nur_lesen: nurLesen };
  },

  async kurs_eintragen({ eingabe }) {
    const { z, fremd, nurLesen } = await zustand(true);
    if (!z) throw fehler('ungueltig', 'Im Beispielhaushalt gibt es kein Konto in Fremdwährung.');
    // Die Prüfungen des Kerns in Kürze; gerechnet wird hier nichts.
    if (!/^\d{1,7}([.,]\d{1,6})?$/.test(eingabe.kurs.trim()) || /^0+([.,]0*)?$/.test(eingabe.kurs.trim())) {
      throw fehler(
        'ungueltig',
        'Bitte den Kurs als Zahl größer als null eingeben, z. B. 0,92 (höchstens sechs Stellen nach dem Komma).',
      );
    }
    if (!/^\d{1,2}\.\d{1,2}\.\d{4}$/.test(eingabe.tag.trim())) {
      throw fehler('ungueltig', 'Bitte den Tag angeben, an dem der Kurs galt, z. B. 27.11.2026.');
    }
    if (eingabe.quelle.trim() === '') {
      throw fehler(
        'ungueltig',
        'Bitte angeben, woher der Kurs stammt, z. B. „EZB-Referenzkurs“ oder „Kontoauszug der Bank“.',
      );
    }
    // Die Vorschau rechnet nicht: Sie zeigt den im Kern vorbereiteten Zustand mit einem Kurs von heute.
    aktuell = 'neu';
    return {
      text: `Vorschau: Statt Ihrer Eingabe wurde der Beispielkurs eingetragen. ${fremd.neu_text}`,
      ansicht: { ...fremd.neu.kurse, nur_lesen: nurLesen },
    };
  },

  async kurs_loeschen() {
    const { z, fremd, nurLesen } = await zustand(true);
    if (!z) throw fehler('ungueltig', 'Diesen Kurs gibt es nicht mehr.');
    aktuell = 'ohne';
    return {
      text: 'Vorschau: Die Beispielkurse wurden entfernt. Das Konto zählt jetzt nicht mehr in Euro-Summen.',
      ansicht: { ...fremd.ohne.kurse, nur_lesen: nurLesen },
    };
  },
};
