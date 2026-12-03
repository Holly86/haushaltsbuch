// P3 · Kleine Bausteine des Bereichs Verträge. Alle Texte und Zahlen kommen fertig aus dem Kern.
import { useId, type ReactNode } from 'react';
import { datenGeaendert } from '../ansicht';
import { aufrufen, fehlertext, imProgramm } from '../api';
import { Rechenweg } from '../teile/Rechenweg';
import { Seitenpanel } from '../teile/Seitenpanel';
import type { Befehle, Kennzahl } from '../vertrag';
import type { Pille as PilleDaten } from '../vertrag/vertraege';
import { melden as meldenUnten } from '../teile/Meldungen';

/** Farbiges Etikett. „wichtig“ ist rot (Achtung). */
export function Pille({ pille }: { pille: PilleDaten }) {
  return (
    <span className={`pille vt-pille--${pille.ton} pille--${pille.ton}`}>
      {pille.ton === 'wichtig' && <span className="nur-vorlesen">Achtung: </span>}
      {pille.text}
    </span>
  );
}

/** Beschriftetes Feld: Die Beschriftung gehört über `id` zum Eingabefeld. */
export function Feld({
  titel,
  hilfe,
  children,
}: {
  titel: string;
  hilfe?: string;
  children: (id: string) => ReactNode;
}) {
  const id = useId();
  return (
    <div className="feld">
      <label htmlFor={id}>{titel}</label>
      {children(id)}
      {hilfe && <span className="vt-hilfe">{hilfe}</span>}
    </div>
  );
}

/** „Wie gerechnet?“ für eine Kennzahl, schwebend am rechten Rand. */
export function RechenwegPanel({ kennzahl, onSchliessen }: { kennzahl: Kennzahl; onSchliessen: () => void }) {
  return (
    <Seitenpanel titel={kennzahl.titel} onSchliessen={onSchliessen} schwebend>
      <div className="seitenpanel__gross">
        <span className="kennzahl__titel">{kennzahl.untertitel ?? 'Ergebnis'}</span>
        <span className="kennzahl__wert zahl" data-kennzahl={kennzahl.schluessel}>
          {kennzahl.betrag.text}
        </span>
      </div>
      <h3 className="abschnitt-titel">Wie gerechnet?</h3>
      <Rechenweg
        zeilen={kennzahl.rechenweg}
        ergebnisTitel="Ergebnis"
        ergebnis={kennzahl.betrag}
        schluessel={kennzahl.schluessel}
      />
    </Seitenpanel>
  );
}

export interface Rueckmeldung {
  art: 'gut' | 'fehler';
  text: string;
}

/**
 * Führt einen ändernden Befehl aus. Danach laden alle Ansichten neu, damit überall dieselbe Zahl steht.
 * In der Vorschau (Browser) wird nichts gespeichert – das sagt die Meldung ehrlich.
 */
export function ausfuehren<K extends keyof Befehle>(
  befehl: K,
  args: Befehle[K]['args'],
  melden: (meldung: Rueckmeldung | null) => void,
  danach?: (antwort: Befehle[K]['antwort']) => void,
  erfolg?: string,
): void {
  melden(null);
  aufrufen(befehl, args)
    .then((antwort) => {
      datenGeaendert();
      if (!imProgramm) {
        melden({ art: 'gut', text: 'Vorschau: Hier würde jetzt gespeichert. Es wurde nichts geändert.' });
      } else {
        // R1: Rückmeldung unten rechts – sie bleibt sichtbar, auch wenn sich der Dialog danach schließt.
        meldenUnten(erfolg ?? 'Gespeichert.');
      }
      danach?.(antwort);
    })
    .catch((grund: unknown) => melden({ art: 'fehler', text: fehlertext(grund) }));
}

export function Meldung({ meldung }: { meldung: Rueckmeldung | null }) {
  return (
    <div role="status" aria-live="polite">
      {meldung && (
        <div className={`hinweis hinweis--${meldung.art} vt-meldung`} data-meldung={meldung.art}>
          {meldung.text}
        </div>
      )}
    </div>
  );
}
