// Vorausgefülltes Formular zu einem Vorschlag aus Buchungen (R3): Vertrag, Planposten oder
// Gegenstand. Es ist das bekannte Formular des Bereichs; der Kern füllt es aus den Buchungen
// (und, wenn eingeschaltet, mit Hilfe der KI). Der Mensch ergänzt und speichert; erst dann gilt
// der Vorschlag als angenommen und die Buchungen hängen am Neuen.
import { useCallback, useEffect, useId, useState } from 'react';
import { datenGeaendert } from '../ansicht';
import { aufrufen, fehlertext, imProgramm } from '../api';
import { FussSpeichern } from '../besitz/Fuss';
import { GegenstandFormular } from '../besitz/GegenstandFormular';
import '../besitz/besitz.css';
import { PostenPanel } from '../plan/PostenPanel';
import '../plan/plan.css';
import { springen } from '../springen';
import { Dialog } from '../teile/Dialog';
import { melden } from '../teile/Meldungen';
import type { Monatsblatt } from '../vertrag/plan';
import type { VertraegeAnsicht, VertragEingabe } from '../vertrag/vertraege';
import type { Vorlage, VorschlagArt } from '../vertrag/vorschlaege';
import { VertragFormular } from '../vertraege/VertragFormular';
import '../vertraege/vertraege.css';
import { useKiArbeit } from './kiArbeit';
import { UmbuchungFormular } from './UmbuchungFormular';
import { VorschlagBuchungen, VorschlagKopf } from './VorschlagKopf';
import './vorschlaege.css';

interface Eigenschaften {
  aufgabeId: number;
  art: VorschlagArt;
  onSchliessen: () => void;
}

interface Geladen {
  vorlage: Vorlage;
  vertraege: VertraegeAnsicht | null;
  blatt: Monatsblatt | null;
  /** Schritt 7 · V: nach „Mit KI ergänzen“ neu geladene Vorlage (das Formular behält Eingaben). */
  neu?: Vorlage;
}

const TITEL: Record<VorschlagArt, string> = {
  vertrag: 'Vertrag anlegen',
  planposten: 'Planposten anlegen',
  besitz: 'In Besitz aufnehmen',
  umbuchung: 'Regelmäßige Umbuchung planen',
};

export function VorschlagDialog({ aufgabeId, art, onSchliessen }: Eigenschaften) {
  const [geladen, setGeladen] = useState<Geladen | null>(null);
  const [fehler, setFehler] = useState<string | null>(null);
  const [kiGestartet, setKiGestartet] = useState(false);
  const [kiFehler, setKiFehler] = useState<string | null>(null);
  const formId = useId();

  // Schritt 7 · V: Ist „Mit KI ergänzen“ (im Hintergrund) fertig, die Vorlage neu holen; das
  // Formular übernimmt Art, Name und Anbieter nur dort, wo noch nichts geändert wurde.
  const kiFertig = useCallback(() => {
    if (!kiGestartet) return;
    setKiGestartet(false);
    aufrufen('vorschlag_vorlage', { aufgabeId, art })
      .then((neu) => setGeladen((g) => (g ? { ...g, neu } : g)))
      .catch((grund: unknown) => setKiFehler(fehlertext(grund)));
  }, [kiGestartet, aufgabeId, art]);
  const kiStand = useKiArbeit(kiFertig);

  const kiStarten = () => {
    setKiFehler(null);
    aufrufen('vorschlaege_ki_einordnen', { aufgaben: [aufgabeId] })
      .then(() => setKiGestartet(true))
      .catch((grund: unknown) => setKiFehler(fehlertext(grund)));
  };

  // Einmal laden (nicht bei jeder Änderung neu): Nach dem Speichern gibt es den Vorschlag nicht mehr.
  useEffect(() => {
    let aktuell = true;
    Promise.all([
      aufrufen('vorschlag_vorlage', { aufgabeId, art }),
      art === 'vertrag' ? aufrufen('vertraege_ansicht') : Promise.resolve(null),
      art === 'planposten' ? aufrufen('plan_monatsblatt', { monat: null }) : Promise.resolve(null),
    ])
      .then(([vorlage, vertraege, blatt]) => {
        if (aktuell) setGeladen({ vorlage, vertraege, blatt });
      })
      .catch((grund: unknown) => {
        if (aktuell) setFehler(fehlertext(grund));
      });
    return () => {
      aktuell = false;
    };
  }, [aufgabeId, art]);

  /** Gespeichert: Vorschlag annehmen (Buchungen zuordnen), melden, schließen. */
  const gespeichert = (id: number) => {
    const umsaetze = geladen?.vorlage.buchungen.map((b) => b.umsatz_id) ?? [];
    aufrufen('vorschlag_angenommen', { aufgabeId, art, angelegtId: id, umsaetze })
      .then((satz) => {
        const ansehen =
          imProgramm && art === 'vertrag'
            ? { text: 'Ansehen →', tun: () => springen({ seite: 'vertraege', reiter: null, id }) }
            : imProgramm && art === 'besitz'
              ? { text: 'Ansehen →', tun: () => springen({ seite: 'besitz', reiter: 'gegenstaende', id }) }
              : undefined;
        melden(satz, 'gut', ansehen);
      })
      .catch((grund: unknown) => melden(fehlertext(grund), 'fehler'))
      .finally(() => {
        datenGeaendert();
        onSchliessen();
      });
  };

  if (!geladen) {
    return (
      <Dialog titel={TITEL[art]} untertitel="Vorschlag aus Buchungen" onSchliessen={onSchliessen} merkmale={{ 'data-vorschlag-dialog': '' }}>
        {fehler ? (
          <div className="hinweis hinweis--fehler" role="alert">
            {fehler}
          </div>
        ) : (
          <p className="vs-laedt" role="status">
            Wird aus den Buchungen vorausgefüllt …
          </p>
        )}
      </Dialog>
    );
  }

  const { vorlage, vertraege, blatt } = geladen;
  const kopf = <VorschlagKopf vorlage={vorlage} />;

  if (art === 'vertrag' && vorlage.vertrag && vertraege) {
    // Schritt 7 · V: Übersicht oben, wenige Felder, der Rest in Abschnitten, Buchungen am Ende.
    const aktuell = geladen.neu ?? vorlage;
    const nachgereicht: Partial<VertragEingabe> | null = geladen.neu?.vertrag
      ? { art: geladen.neu.vertrag.art, name: geladen.neu.vertrag.name, anbieter: geladen.neu.vertrag.anbieter }
      : null;
    return (
      <VertragFormular
        ansicht={vertraege}
        start={vorlage.vertrag}
        gegliedert
        ergaenzt={nachgereicht}
        kopf={
          <VorschlagKopf
            vorlage={aktuell}
            gegliedert
            onKi={kiStarten}
            kiStand={kiGestartet ? kiStand : null}
            kiFehler={kiFehler}
          />
        }
        fuss={<VorschlagBuchungen vorlage={vorlage} />}
        betragVorher={vorlage.betrag_vorher}
        untertitel="Vorschlag aus Buchungen"
        merkmale={{ 'data-vorschlag-dialog': 'vertrag' }}
        onSchliessen={onSchliessen}
        onGespeichert={gespeichert}
      />
    );
  }
  if (art === 'planposten' && vorlage.planposten && blatt) {
    return (
      <PostenPanel
        blatt={blatt}
        postenId={null}
        vorlage={vorlage.planposten}
        kopf={kopf}
        merkmale={{ 'data-vorschlag-dialog': 'planposten' }}
        onSchliessen={onSchliessen}
        onGespeichert={gespeichert}
      />
    );
  }
  if (art === 'umbuchung' && vorlage.umbuchung) {
    // Speichert selbst (Planposten anlegen und Vorschlag annehmen in einem Schritt im Kern).
    // Review 3: wie beim Vertrag – Übersicht oben, Buchungen zugeklappt am Ende.
    return (
      <UmbuchungFormular
        vorlage={vorlage}
        start={vorlage.umbuchung}
        kopf={<VorschlagKopf vorlage={vorlage} gegliedert />}
        fuss={<VorschlagBuchungen vorlage={vorlage} />}
        onSchliessen={onSchliessen}
      />
    );
  }
  if (art === 'besitz' && vorlage.besitz) {
    return (
      <Dialog
        titel={TITEL.besitz}
        untertitel="Vorschlag aus Buchungen"
        onSchliessen={onSchliessen}
        merkmale={{ 'data-vorschlag-dialog': 'besitz', 'data-seitenpanel': '' }}
        fuss={<FussSpeichern formId={formId} onAbbrechen={onSchliessen} text="Aufnehmen" />}
      >
        <GegenstandFormular start={vorlage.besitz} formId={formId} kopf={kopf} onFertig={gespeichert} />
      </Dialog>
    );
  }
  return null;
}
