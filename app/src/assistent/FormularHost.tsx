// Schritt 8 · A: Öffnet das vorhandene Formular eines Bereichs, vorausgefüllt vom Assistenten –
// Vertrag, Planposten, Sparziel (Rücklage mit Ziel), Kauf oder Regel. Es sind dieselben Formulare
// wie unter „+ Neu“ und auf den Seiten; gespeichert wird nur dort, mit deren Hauptknopf.
// Einmal im Programmrahmen eingebunden (App.tsx).
import { Schimmer } from '../teile/Laden';
import { useEffect, useId, useState, type ReactNode } from 'react';
import { datenGeaendert, useAnsicht } from '../ansicht';
import { imProgramm } from '../api';
import { FussSpeichern } from '../besitz/Fuss';
import { GegenstandFormular } from '../besitz/GegenstandFormular';
import '../besitz/besitz.css';
import { RegelPanel } from '../buchungen/RegelPanel';
import { useLaden } from '../buchungen/laden';
import { PostenPanel } from '../plan/PostenPanel';
import { TopfPanel } from '../plan/TopfPanel';
import '../plan/plan.css';
import { springen } from '../springen';
import { Dialog } from '../teile/Dialog';
import { melden } from '../teile/Meldungen';
import type { AssistentAktion } from '../vertrag/assistent';
import { VertragFormular } from '../vertraege/VertragFormular';
import '../vertraege/vertraege.css';
import './assistent.css';

type FormularAktion = Extract<AssistentAktion, { art: 'vertrag' | 'planposten' | 'ziel' | 'kauf' | 'regel' }>;

const EREIGNIS = 'hhb-assistent-formular';

/** Öffnet das Formular zu einer vorbereiteten Aktion. */
export function formularOeffnen(aktion: FormularAktion): void {
  window.dispatchEvent(new CustomEvent<FormularAktion>(EREIGNIS, { detail: aktion }));
}

export function hatFormular(aktion: AssistentAktion): aktion is FormularAktion {
  return ['vertrag', 'planposten', 'ziel', 'kauf', 'regel'].includes(aktion.art);
}

export function FormularHost() {
  const [offen, setOffen] = useState<(FormularAktion & { nr: number }) | null>(null);
  useEffect(() => {
    let nr = 0;
    const oeffnen = (e: Event) => {
      nr += 1;
      setOffen({ ...(e as CustomEvent<FormularAktion>).detail, nr });
    };
    window.addEventListener(EREIGNIS, oeffnen);
    return () => window.removeEventListener(EREIGNIS, oeffnen);
  }, []);
  if (!offen) return null;
  const zu = () => setOffen(null);
  return <Formular key={offen.nr} aktion={offen} onSchliessen={zu} />;
}

/** Ein Satz über dem Formular: woher die Vorbelegung kommt. */
function Herkunft({ children }: { children?: ReactNode }) {
  return (
    <p className="as-herkunft" data-assistent-herkunft>
      Vom Assistenten vorausgefüllt – bitte prüfen. {children}
    </p>
  );
}

function Laedt({ titel, fehler, onSchliessen }: { titel: string; fehler: string | null; onSchliessen: () => void }) {
  return (
    <Dialog titel={titel} onSchliessen={onSchliessen} merkmale={{ 'data-assistent-formular': '' }}>
      {fehler ? (
        <div className="hinweis hinweis--fehler" role="alert">
          {fehler}
        </div>
      ) : (
        <Schimmer zeilen={4} />
      )}
    </Dialog>
  );
}

function Formular({ aktion, onSchliessen }: { aktion: FormularAktion; onSchliessen: () => void }) {
  switch (aktion.art) {
    case 'vertrag':
      return <Vertrag aktion={aktion} onSchliessen={onSchliessen} />;
    case 'planposten':
      return <Planposten aktion={aktion} onSchliessen={onSchliessen} />;
    case 'ziel':
      return <Ziel aktion={aktion} onSchliessen={onSchliessen} />;
    case 'kauf':
      return <Kauf aktion={aktion} onSchliessen={onSchliessen} />;
    case 'regel':
      return <Regel aktion={aktion} onSchliessen={onSchliessen} />;
  }
}

function Vertrag({ aktion, onSchliessen }: { aktion: Extract<FormularAktion, { art: 'vertrag' }>; onSchliessen: () => void }) {
  const ansicht = useAnsicht('vertraege_ansicht');
  if (!ansicht.daten) return <Laedt titel="Neuer Vertrag" fehler={ansicht.fehler} onSchliessen={onSchliessen} />;
  return (
    <VertragFormular
      ansicht={ansicht.daten}
      start={aktion.eingabe}
      gegliedert
      kopf={<Herkunft />}
      untertitel="Vom Assistenten vorbereitet"
      merkmale={{ 'data-assistent-formular': 'vertrag' }}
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

function Planposten({ aktion, onSchliessen }: { aktion: Extract<FormularAktion, { art: 'planposten' }>; onSchliessen: () => void }) {
  const blatt = useLaden('plan_monatsblatt', { monat: null });
  if (!blatt.daten) return <Laedt titel="Neuer Planposten" fehler={blatt.fehler} onSchliessen={onSchliessen} />;
  return (
    <PostenPanel
      blatt={blatt.daten}
      postenId={null}
      vorlage={aktion.eingabe}
      kopf={<Herkunft />}
      untertitel="Planposten · vom Assistenten vorbereitet"
      merkmale={{ 'data-assistent-formular': 'planposten' }}
      onSchliessen={onSchliessen}
    />
  );
}

function Ziel({ aktion, onSchliessen }: { aktion: Extract<FormularAktion, { art: 'ziel' }>; onSchliessen: () => void }) {
  const ansicht = useAnsicht('plan_ruecklagen');
  if (!ansicht.daten) return <Laedt titel="Neue Rücklage" fehler={ansicht.fehler} onSchliessen={onSchliessen} />;
  return (
    <TopfPanel
      ansicht={ansicht.daten}
      topfId={null}
      vorlage={aktion.eingabe}
      kopf={<Herkunft />}
      untertitel="Sparziel · vom Assistenten vorbereitet"
      merkmale={{ 'data-assistent-formular': 'ziel' }}
      onSchliessen={onSchliessen}
    />
  );
}

function Kauf({ aktion, onSchliessen }: { aktion: Extract<FormularAktion, { art: 'kauf' }>; onSchliessen: () => void }) {
  const formId = useId();
  return (
    <Dialog
      titel="Neu: Kauf"
      untertitel="Vom Assistenten vorbereitet"
      onSchliessen={onSchliessen}
      merkmale={{ 'data-assistent-formular': 'kauf', 'data-seitenpanel': '' }}
      fuss={<FussSpeichern formId={formId} onAbbrechen={onSchliessen} />}
    >
      <GegenstandFormular
        start={aktion.eingabe}
        formId={formId}
        kopf={<Herkunft />}
        onFertig={(id) => {
          onSchliessen();
          datenGeaendert();
          melden(
            imProgramm ? 'Gegenstand erfasst.' : 'Vorschau: Hier würde jetzt gespeichert. Es wurde nichts geändert.',
            'gut',
            id > 0 ? { text: 'Ansehen →', tun: () => springen({ seite: 'besitz', reiter: 'gegenstände', id }) } : undefined,
          );
        }}
      />
    </Dialog>
  );
}

function Regel({ aktion, onSchliessen }: { aktion: Extract<FormularAktion, { art: 'regel' }>; onSchliessen: () => void }) {
  const ansicht = useAnsicht('kategorien_ansicht');
  if (!ansicht.daten) return <Laedt titel="Neue Regel" fehler={ansicht.fehler} onSchliessen={onSchliessen} />;
  const r = aktion.regel;
  return (
    <RegelPanel
      regel={null}
      ansicht={ansicht.daten}
      vorlage={{ art: r.art, muster: r.muster, kategorie_id: r.kategorie_id }}
      kopf={<Herkunft>{r.treffer_text}</Herkunft>}
      onSchliessen={onSchliessen}
      onGeaendert={(antwort) => {
        onSchliessen();
        datenGeaendert();
        melden(antwort.meldung);
      }}
    />
  );
}
