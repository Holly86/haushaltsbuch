// Mittiges Fenster (Popup) für Bearbeiten, Anlegen, Einstellungen und tiefere Ansichten.
// Aufbau wie in der Vorlage: dunkle Titelleiste mit rotem Strich und ×, Inhalt mit eigenem
// Bildlauf, darunter eine Fußleiste mit den Knöpfen rechts. Esc oder × schließt; der Fokus
// bleibt im Fenster, solange es offen ist. Nach dem Schließen steht der Fokus wieder auf dem
// Element, das das Fenster geöffnet hat (gibt es das nicht mehr: auf dem Seitentitel).
import { useEffect, useId, useRef, type ReactNode } from 'react';

export type DialogBreite = 'schmal' | 'mittel' | 'breit';

interface Eigenschaften {
  titel: string;
  onSchliessen: () => void;
  /** Kleine Zeile unter dem Titel (z. B. „Vertrag · Kredit“). */
  untertitel?: string;
  breite?: DialogBreite;
  /** Knöpfe unten rechts. Ohne Angabe gibt es keine Fußleiste. */
  fuss?: ReactNode;
  /** Zusätzliche Merkmale für Tests und Stil, z. B. `{ 'data-seitenpanel': '' }`. */
  merkmale?: Record<string, string>;
  children: ReactNode;
}

/**
 * Review 3: Fokus nach dem Schließen zurückgeben – an `ausloeser`, wenn es noch da ist, sonst an den
 * Seitentitel. Hat inzwischen schon jemand bewusst ein anderes Element fokussiert (z. B. die Zeile der
 * Liste), bleibt es dabei.
 */
function fokusZurueck(ausloeser: Element | null, fenster: HTMLDialogElement | null): void {
  const jetzt = document.activeElement;
  const frei = jetzt === null || jetzt === document.body || (fenster !== null && fenster.contains(jetzt));
  if (!frei) return;
  // Auch Werte in Diagrammen (SVG) können den Dialog geöffnet haben.
  const fokussierbar = ausloeser instanceof HTMLElement || ausloeser instanceof SVGElement;
  if (fokussierbar && ausloeser !== document.body && ausloeser.isConnected) {
    ausloeser.focus({ preventScroll: true });
    if (document.activeElement === ausloeser) return;
  }
  const titel = document.querySelector<HTMLElement>('main .kopf h1');
  if (!titel) return;
  if (!titel.hasAttribute('tabindex')) titel.setAttribute('tabindex', '-1');
  titel.focus({ preventScroll: true });
}

export function Dialog({ titel, onSchliessen, untertitel, breite = 'mittel', fuss, merkmale, children }: Eigenschaften) {
  const fenster = useRef<HTMLDialogElement>(null);
  // Wer hatte den Fokus, als das Fenster aufging? (Beim ersten Zeichnen, also vor showModal.)
  const ausloeser = useRef<Element | null | undefined>(undefined);
  if (ausloeser.current === undefined) ausloeser.current = document.activeElement;
  const titelId = useId();
  const schliessen = useRef(onSchliessen);
  schliessen.current = onSchliessen;
  const druckAufHintergrund = useRef(false);

  /** Liegt der Zeiger auf dem Hintergrund (außerhalb des Fensters)? */
  const ausserhalb = (ereignis: { target: EventTarget; clientX: number; clientY: number }) => {
    const element = fenster.current;
    if (!element || ereignis.target !== element) return false;
    const r = element.getBoundingClientRect();
    const { clientX: x, clientY: y } = ereignis;
    return x < r.left || x > r.right || y < r.top || y > r.bottom;
  };

  useEffect(() => {
    const element = fenster.current;
    if (element && !element.open) {
      element.showModal();
      // Den Inhalt beim Öffnen oben zeigen; der Fokus steht auf dem Fenster selbst,
      // damit Tab im Inhalt weitergeht und Esc sofort schließt.
      element.focus({ preventScroll: true });
    }
  }, []);

  // Beim Schließen (das Fenster wird abgebaut): Fokus zurück. Erst im nächsten Bild, damit das Fenster
  // sicher weg ist und eine Seite, die selbst einen Fokus setzt, Vorrang hat.
  useEffect(() => {
    const element = fenster.current;
    const zurueck = ausloeser.current ?? null;
    return () => {
      window.requestAnimationFrame(() => {
        if (element?.isConnected) return; // nur ein Zwischenschritt (z. B. StrictMode), kein Schließen
        fokusZurueck(zurueck, element);
      });
    };
  }, []);

  return (
    <dialog
      ref={fenster}
      className={`dialog dialog--${breite}`}
      aria-labelledby={titelId}
      tabIndex={-1}
      onCancel={(ereignis) => {
        // Liegt ein Dialog in einem anderen (z. B. Rechenweg über einer Abrechnung), reicht React das
        // Ereignis an den äußeren weiter. Esc schließt nur den obersten.
        if (ereignis.target !== fenster.current) return;
        ereignis.preventDefault();
        schliessen.current();
      }}
      onClose={(ereignis) => {
        // Der Browser schließt ein Popup bei Esc manchmal selbst, ohne vorher „cancel“ zu schicken
        // (Schutz gegen Missbrauch ohne Nutzeraktion). Dann den Zustand nachziehen, sonst bliebe das
        // Popup unsichtbar „offen“ und ließe sich nicht wieder öffnen. Nur für dieses Fenster.
        if (ereignis.target !== fenster.current) return;
        schliessen.current();
      }}
      onPointerDown={(ereignis) => {
        druckAufHintergrund.current = ausserhalb(ereignis);
      }}
      onClick={(ereignis) => {
        // Nur ein Klick, der auf dem abgedunkelten Hintergrund beginnt UND endet, schließt.
        // Sonst schloss das Fenster, wenn man im Feld Text markierte und die Maus außerhalb
        // losließ, oder bei Klicks in Vorschlagslisten des Browsers – und Eingaben gingen verloren.
        const begonnen = druckAufHintergrund.current;
        druckAufHintergrund.current = false;
        if (begonnen && ausserhalb(ereignis)) schliessen.current();
      }}
      {...merkmale}
    >
      <div className="dialog__kopf">
        <div className="dialog__titel">
          <h2 id={titelId}>{titel}</h2>
          {untertitel && <span>{untertitel}</span>}
        </div>
        <button
          type="button"
          className="dialog__zu"
          aria-label="Schließen"
          title="Schließen (Esc)"
          onClick={() => schliessen.current()}
        >
          ×
        </button>
      </div>
      <div className="dialog__inhalt">{children}</div>
      {fuss && <div className="dialog__fuss">{fuss}</div>}
    </dialog>
  );
}
