// AP4 · „+ Neu“: von überall etwas von Hand anlegen (docs/PLAN-SCHRITT-1.md). Nur AP4 ändert diese Datei.
// Mittiger Dialog (teile/Dialog: dunkle Titelleiste, roter Strich). Erst wählen (Buchung,
// Umbuchung / Bargeld abheben, Konto; Weiteres „folgt“), dann das passende Formular. Esc schließt.
// Schritt 6 (R1): Nach dem Speichern schließt der Dialog; eine Meldung unten rechts sagt, was geschah.
// Vertrag, Planposten und Kauf öffnen die vorhandenen Formulare ihrer
// Bereiche (als eigener Dialog an Stelle der Auswahl); Zählerstand springt zu Besitz › Energie, wo
// die Ablesung beim Zähler eingetragen wird.
import { Schimmer } from './Laden';
import { useOberflaeche } from './Oberflaeche';
import { useEffect, useId, useRef, useState } from 'react';
import { useAnsicht } from '../ansicht';
import { useLaden } from '../buchungen/laden';
import '../aufgaben/aufgaben.css';
import { BuchungFormular } from '../aufgaben/BuchungFormular';
import { KontoFormular } from '../aufgaben/KontoFormular';
import { UmbuchungFormular } from '../aufgaben/UmbuchungFormular';
import '../besitz/besitz.css';
import { FussSpeichern } from '../besitz/Fuss';
import { GegenstandFormular, LEERE_EINGABE } from '../besitz/GegenstandFormular';
import { PostenPanel } from '../plan/PostenPanel';
import '../plan/plan.css';
import { springen } from '../springen';
import { VertragFormular } from '../vertraege/VertragFormular';
import '../vertraege/vertraege.css';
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
  const oberflaeche = useOberflaeche();
  const verwaltung = useAnsicht('konten_verwaltung');
  const [wahl, setWahl] = useState<string | null>(start);
  const kaufForm = useId();

  // Zählerstand: Das Formular steht beim Zähler unter Besitz › Energie – dorthin springen.
  useEffect(() => {
    if (wahl !== 'zaehlerstand') return;
    onSchliessen();
    springen({ seite: 'besitz', reiter: 'energie', id: null });
  }, [wahl, onSchliessen]);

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

  // Formulare anderer Bereiche sind selbst Dialoge: Sie ersetzen die Auswahl.
  if (wahl === 'vertrag') return <NeuerVertrag onSchliessen={onSchliessen} />;
  if (wahl === 'planposten') return <NeuerPlanposten onSchliessen={onSchliessen} />;
  if (wahl === 'kauf') {
    return (
      <Dialog
        titel="Neu: Kauf"
        untertitel="Gegenstand erfassen"
        onSchliessen={onSchliessen}
        merkmale={{ 'data-neu-dialog': 'kauf', 'data-seitenpanel': '' }}
        fuss={<FussSpeichern formId={kaufForm} onAbbrechen={onSchliessen} />}
      >
        <GegenstandFormular
          start={LEERE_EINGABE}
          formId={kaufForm}
          onFertig={(id) => {
            onSchliessen();
            melden(
              'Gegenstand erfasst.',
              'gut',
              id > 0 ? { text: 'Ansehen →', tun: () => springen({ seite: 'besitz', reiter: 'gegenstaende', id }) } : undefined,
            );
          }}
        />
      </Dialog>
    );
  }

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
              {/* Schritt 10 · A: Einträge ausgeblendeter Module fehlen. */}
              {neu.daten.eintraege.filter((e) => !oberflaeche.neuAus(e.kennung)).map((e, i) => (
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
            onZurueck={onSchliessen}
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

/** „+ Neu › Vertrag“: das Formular des Bereichs Verträge (lädt dessen Auswahl). */
function NeuerVertrag({ onSchliessen }: { onSchliessen: () => void }) {
  const ansicht = useAnsicht('vertraege_ansicht');
  if (!ansicht.daten) {
    return (
      <Dialog titel="Neu: Vertrag" onSchliessen={onSchliessen} merkmale={{ 'data-neu-dialog': 'vertrag' }}>
        {ansicht.fehler ? (
          <div className="hinweis hinweis--fehler" role="alert">
            {ansicht.fehler}
          </div>
        ) : (
          <Schimmer zeilen={4} />
        )}
      </Dialog>
    );
  }
  return (
    <VertragFormular
      ansicht={ansicht.daten}
      start={ansicht.daten.neu}
      untertitel="Neu anlegen"
      merkmale={{ 'data-neu-dialog': 'vertrag' }}
      onSchliessen={onSchliessen}
      onGespeichert={(id, name) => {
        onSchliessen();
        melden(
          `Vertrag „${name}“ angelegt.`,
          'gut',
          id > 0 ? { text: 'Ansehen →', tun: () => springen({ seite: 'vertraege', reiter: null, id }) } : undefined,
        );
      }}
    />
  );
}

/** „+ Neu › Planposten“: das Formular des Monatsblatts (lädt dessen Auswahl). */
function NeuerPlanposten({ onSchliessen }: { onSchliessen: () => void }) {
  const blatt = useLaden('plan_monatsblatt', { monat: null });
  if (!blatt.daten) {
    return (
      <Dialog titel="Neu: Planposten" onSchliessen={onSchliessen} merkmale={{ 'data-neu-dialog': 'planposten' }}>
        {blatt.fehler ? (
          <div className="hinweis hinweis--fehler" role="alert">
            {blatt.fehler}
          </div>
        ) : (
          <Schimmer zeilen={4} />
        )}
      </Dialog>
    );
  }
  return (
    <PostenPanel blatt={blatt.daten} postenId={null} merkmale={{ 'data-neu-dialog': 'planposten' }} onSchliessen={onSchliessen} />
  );
}
