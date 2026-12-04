// Schritt 8 · R: Sucht einmal nach dem Öffnen des Haushalts nach einer neueren Version (wenn die
// Einstellung „Beim Start nach Updates suchen“ an ist – das prüft das Programm selbst). Gibt es eine,
// erscheint eine kurze Meldung mit Sprung nach System › Daten und Sicherung › Updates. Fehler beim
// Start bleiben still; „Nach Updates suchen“ zeigt sie.
import { useEffect } from 'react';
import { aufrufen } from '../api';
import { springen } from '../springen';
import { melden } from '../teile/Meldungen';
import type { UpdateAnsicht } from '../vertrag/update';

/** Ereignis mit dem neuen Stand, damit ein offener Abschnitt „Updates“ ihn gleich zeigt. */
export const UPDATE_EREIGNIS = 'hhb-update-stand';

export function updateStandMelden(ansicht: UpdateAnsicht): void {
  window.dispatchEvent(new CustomEvent<UpdateAnsicht>(UPDATE_EREIGNIS, { detail: ansicht }));
}

let gesucht = false;

export function UpdateBeimStart() {
  useEffect(() => {
    if (gesucht) return;
    gesucht = true;
    // Etwas warten, damit die erste Seite in Ruhe lädt.
    const zeitgeber = window.setTimeout(() => {
      aufrufen('update_pruefen', { beimStart: true })
        .then((ansicht) => {
          updateStandMelden(ansicht);
          if (ansicht.stand !== 'neu') return;
          melden(`${ansicht.text}.`, 'hinweis', {
            text: 'Neuigkeiten ansehen →',
            tun: () => springen({ seite: 'einstellungen', reiter: 'daten-und-sicherung', id: null }),
          });
        })
        .catch(() => undefined);
    }, 1500);
    return () => {
      window.clearTimeout(zeitgeber);
      gesucht = false;
    };
  }, []);
  return null;
}
