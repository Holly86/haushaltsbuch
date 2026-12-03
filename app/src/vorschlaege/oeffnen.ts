// Vorschläge aus Buchungen (R3): von überall das vorausgefüllte Formular öffnen.
// „Zu erledigen“, die Seite Verträge und die Folgefrage nach dem Zuordnen einer Kategorie rufen
// `vorschlagOeffnen`; `VorschlagHost` (einmal im Programmrahmen) zeigt dann den Dialog.
import { datenGeaendert } from '../ansicht';
import { aufrufen, fehlertext } from '../api';
import { melden } from '../teile/Meldungen';
import { FORMULAR_PRAEFIX, type VorschlagArt } from '../vertrag/vorschlaege';

export const VORSCHLAG_EREIGNIS = 'hhb-vorschlag-oeffnen';

export interface VorschlagWahl {
  aufgabeId: number;
  art: VorschlagArt;
}

export function vorschlagOeffnen(aufgabeId: number, art: VorschlagArt): void {
  window.dispatchEvent(new CustomEvent<VorschlagWahl>(VORSCHLAG_EREIGNIS, { detail: { aufgabeId, art } }));
}

/** Öffnet diese Antwort ein Formular („formular:vertrag“ …)? Dann die Art, sonst null. */
export function formularDerAntwort(kennung: string): VorschlagArt | null {
  if (!kennung.startsWith(FORMULAR_PRAEFIX)) return null;
  const art = kennung.slice(FORMULAR_PRAEFIX.length);
  return art === 'vertrag' || art === 'planposten' || art === 'besitz' || art === 'umbuchung' ? art : null;
}

/**
 * Nach dem Zuordnen einer Kategorie: Steckt ein Vertrag (Planposten, Gegenstand) dahinter?
 * Wenn ja, eine kurze Meldung mit „Vertrag anlegen …“ und „Nein, kein Vertrag“ (gilt dauerhaft für
 * diese Gegenpartei). Fehler bleiben still – die Frage steht ohnehin in „Zu erledigen“.
 */
export async function folgefrageNachKategorie(umsatzId: number): Promise<void> {
  try {
    const frage = await aufrufen('vorschlag_zur_buchung', { umsatzId });
    if (frage) {
      melden(frage.text, 'hinweis', [
        { text: frage.aktion, tun: () => vorschlagOeffnen(frage.aufgabe_id, frage.art) },
        { text: frage.nein, tun: () => ablehnen(frage.aufgabe_id, frage.nein_kennung) },
      ]);
    }
  } catch {
    // nichts: Die Kategorie ist gespeichert; der Vorschlag kommt über „Zu erledigen“.
  }
}

/** „Nein“ aus der Folgefrage: wie die gleiche Antwort in „Zu erledigen“. */
function ablehnen(aufgabeId: number, kennung: string): void {
  aufrufen('aufgabe_beantworten', { id: aufgabeId, antwort: kennung })
    .then(() => {
      datenGeaendert();
      melden('Verstanden – für diese Gegenpartei kommt die Frage nicht wieder.');
    })
    .catch((grund: unknown) => melden(fehlertext(grund), 'fehler'));
}
