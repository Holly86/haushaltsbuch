// Kennzahl: Beschriftung als Etikett mit „?“, Wert groß in der Titelschrift, Untertitel. Kein Kasten.
// Die Zahl blendet sanft ein (stil/bewegung.css) – sie zählt nie hoch.
// Der Wert selbst ist anklickbar und öffnet den Rechenweg – der eigene Knopf „Wie gerechnet?“ entfällt.
// Alle Texte kommen fertig aus dem Kern; hier wird nichts gerechnet oder formatiert.
import type { ReactNode } from 'react';
import type { BetragAnzeige } from '../vertrag';
import { Hilfe } from './Hilfe';

interface Eigenschaften {
  titel: string;
  /** Fertiger Wert aus dem Kern (Betrag oder Text wie „2 von 5“). */
  wert: BetragAnzeige | string;
  /** Kennzahl-Name für `data-kennzahl`. Ohne Angabe (Wert ohne eigene Kennzahl, z. B. „4,79 %“) kein Merkmal. */
  schluessel?: string;
  untertitel?: ReactNode;
  /** Erklärung hinter dem „?“ an der Beschriftung. */
  hilfe?: ReactNode;
  /** Öffnet den Rechenweg (Dialog). Ohne Angabe ist der Wert nicht anklickbar. */
  onRechenweg?: () => void;
  /** Pille oder Hinweis rechts oben (z. B. „vorläufig“). */
  marke?: ReactNode;
  /** Wert in Bernstein (Achtung); „gut“ trägt keine eigene Farbe. */
  ton?: 'achtung' | 'gut';
  /** Schritt 10 · B: die eine, sehr große Zahl einer Seite (Start: „Auf allen Konten“). */
  gross?: boolean;
}

export function Kennzahl({ titel, wert, schluessel, untertitel, hilfe, onRechenweg, marke, ton, gross }: Eigenschaften) {
  const text = typeof wert === 'string' ? wert : wert.text;
  const zahl = (
    <span className="zahl" data-kennzahl={schluessel}>
      {text}
    </span>
  );
  return (
    <div className={`kennzahl${ton ? ` kennzahl--${ton}` : ''}${gross ? ' kennzahl--gross' : ''}`}>
      <span className="kennzahl__kopf">
        <span className="kennzahl__titel">{titel}</span>
        {hilfe && <Hilfe titel={titel}>{hilfe}</Hilfe>}
        {marke && <span className="kennzahl__marke">{marke}</span>}
      </span>
      {onRechenweg ? (
        <button type="button" className="kennzahl__wert kennzahl__wert--knopf" aria-label={`${titel}: ${text} – Wie gerechnet?`} title="Wie gerechnet?" onClick={onRechenweg}>
          {zahl}
        </button>
      ) : (
        <span className="kennzahl__wert">{zahl}</span>
      )}
      {untertitel && <span className="kennzahl__unter">{untertitel}</span>}
    </div>
  );
}
