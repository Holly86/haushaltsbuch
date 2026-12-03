// AP4 · „+ Neu“: von überall etwas von Hand anlegen (docs/PLAN-SCHRITT-1.md). Nur AP4 ändert diese Datei.
// Mittiger Dialog (teile/Dialog: dunkle Titelleiste, roter Strich). Erst wählen (Buchung,
// Umbuchung / Bargeld abheben, Konto; Weiteres „folgt“), dann das passende Formular. Esc schließt.
// Schritt 6 (R1): Nach dem Speichern schließt der Dialog; eine Meldung unten rechts sagt, was geschah.
import { useRef, useState } from 'react';
import { useAnsicht } from '../ansicht';
import '../aufgaben/aufgaben.css';
import { BuchungFormular } from '../aufgaben/BuchungFormular';
import { KontoFormular } from '../aufgaben/KontoFormular';
import { UmbuchungFormular } from '../aufgaben/UmbuchungFormular';
import { springen } from '../springen';
import { Dialog } from './Dialog';
import { melden } from './Meldungen';

interface Eigenschaften {
  onSchliessen: () => void;
  /** Gleich mit diesem Formular öffnen (z. B. „konto“ vom Knopf auf Geld › Konten). */
  start?: string | null;
}

export const NEU_EREIGNIS = 'hhb-neu-oeffnen';

/** Öffnet „+ Neu“ von überall, auf Wunsch gleich mit einem Formular („konto“, „buchung“ …). */
export function neuOeffnen(wahl: string | null = null): void {
  window.dispatchEvent(new CustomEvent<string | null>(NEU_EREIGNIS, { detail: wahl }));
}

export function NeuDialog({ onSchliessen, start = null }: Eigenschaften) {
  const inhalt = useRef<HTMLDivElement>(null);
  const neu = useAnsicht('neu_ansicht');
  const verwaltung = useAnsicht('konten_verwaltung');
  const [wahl, setWahl] = useState<string | null>(start);

  const eintrag = neu.daten?.eintraege.find((e) => e.kennung === wahl) ?? null;
  const titel = eintrag ? `Neu: ${eintrag.text}` : 'Neu anlegen';

  /** Gespeichert: Dialog zu, Meldung unten rechts. */
  const fertig = (text: string) => {
    onSchliessen();
    melden(text);
  };

  const zurueck = () => {
    const vorher = wahl;
    setWahl(null);
    requestAnimationFrame(() => {
      inhalt.current?.querySelector<HTMLElement>(`[data-neu="${vorher ?? ''}"]`)?.focus();
    });
  };

  return (
    <Dialog
      titel={titel}
      untertitel={eintrag ? 'Neu anlegen' : 'Von Hand etwas Neues anlegen'}
      onSchliessen={onSchliessen}
      merkmale={{ 'data-neu-dialog': '' }}
    >
      <div className="neu-fenster__inhalt" ref={inhalt}>
        {neu.fehler && (
          <div className="hinweis hinweis--fehler" role="alert">
            {neu.fehler}
          </div>
        )}

        {neu.daten && wahl === null && (
          <>
            <div className="neu-auswahl" role="group" aria-label="Was anlegen?">
              {neu.daten.eintraege.map((e, i) => (
                <button
                  key={e.kennung}
                  type="button"
                  className="neu-auswahl__knopf"
                  data-neu={e.kennung}
                  disabled={!e.verfuegbar}
                  title={e.verfuegbar ? undefined : 'folgt'}
                  autoFocus={i === 0}
                  onClick={() => setWahl(e.kennung)}
                >
                  <span className="neu-auswahl__name">{e.text}</span>
                  <span className="neu-auswahl__erklaerung">{e.verfuegbar ? e.erklaerung : 'folgt'}</span>
                </button>
              ))}
            </div>
          </>
        )}

        {neu.daten && wahl === 'buchung' && (
          <BuchungFormular ansicht={neu.daten} onZurueck={zurueck} onFertig={fertig} />
        )}
        {neu.daten && wahl === 'umbuchung' && (
          <UmbuchungFormular ansicht={neu.daten} onZurueck={zurueck} onFertig={fertig} />
        )}
        {wahl === 'konto' && verwaltung.daten && (
          <KontoFormular
            verwaltung={verwaltung.daten}
            id={null}
            start={verwaltung.daten.neu}
            zurueckText="Zurück"
            onZurueck={zurueck}
            onGespeichert={(text, id) => {
              onSchliessen();
              melden(
                text,
                'gut',
                id === null
                  ? undefined
                  : { text: 'Ansehen →', tun: () => springen({ seite: 'einstellungen', reiter: 'konten-und-banken', id }) },
              );
            }}
          />
        )}
      </div>
    </Dialog>
  );
}
