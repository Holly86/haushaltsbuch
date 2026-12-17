// Schritt 10 · B2a: Diagramm „Je Monat“ mit Zeitraum-Auswahl.
// - Überfahren oder Fokus zeigt ein Fadenkreuz mit dem Wert des Monats (fertiger Text aus dem Kern).
// - Ziehen über Monate wählt einen Abschnitt; ein Klick wählt einen Monat, ein Klick auf den einzigen
//   gewählten Monat hebt die Auswahl auf. Umschalt + Klick erweitert.
// - Tastatur: Pfeile bewegen, Eingabe oder Leertaste wählt, Umschalt + Pfeil erweitert, Esc hebt auf.
// - Touch: Antippen setzt den Anfang, ein zweites Antippen das Ende.
// Gerechnet wird nichts: Höhen und Marken sind Promille-Werte aus dem Kern; die Auswahl sind Monate.
import { useEffect, useRef, useState, type KeyboardEvent, type PointerEvent as ZeigerEreignis } from 'react';
import type { DrillMonat } from '../vertrag/auswertung';

interface Eigenschaften {
  monate: DrillMonat[];
  /** Ist ein Abschnitt gewählt (sonst gilt der ganze Zeitraum)? */
  abschnitt: boolean;
  /** Monate „2026-03“; beide leer hebt die Auswahl auf. */
  onWahl: (von: string, bis: string) => void;
  /** Rechtsklick oder Menütaste auf einem Monat. */
  onMenue: (monat: DrillMonat, x: number, y: number, ausloeser: HTMLElement) => void;
  beschriftung: string;
}

type Bereich = [number, number];

const geordnet = (a: number, b: number): Bereich => (a <= b ? [a, b] : [b, a]);

export function Monatswahl({ monate, abschnitt, onWahl, onMenue, beschriftung }: Eigenschaften) {
  const huelle = useRef<HTMLDivElement>(null);
  // Auswahl während des Ziehens bzw. bis das neue Ergebnis da ist.
  const [vorab, setVorab] = useState<Bereich | null>(null);
  const [zeiger, setZeiger] = useState<number | null>(null);
  // Fokus wandert mit den Pfeiltasten (ein Tab-Halt für das ganze Diagramm).
  const [fokus, setFokus] = useState(0);
  const anker = useRef<number | null>(null);
  const zieht = useRef<{ start: number; bewegt: boolean } | null>(null);
  // Nach dem Ziehen schickt der Browser noch einen Klick – der zählt nicht.
  const geradeGezogen = useRef(false);

  const ersterGewaehlt = monate.findIndex((m) => m.gewaehlt);
  const letzterGewaehlt = monate.reduce((l, m, i) => (m.gewaehlt ? i : l), -1);
  const gewaehlt: Bereich | null = abschnitt && ersterGewaehlt >= 0 ? [ersterGewaehlt, letzterGewaehlt] : null;
  const sichtbar = vorab ?? gewaehlt;

  // Das Ergebnis des Kerns ist da: die vorläufige Auswahl hat ihren Dienst getan.
  useEffect(() => {
    setVorab(null);
  }, [monate]);
  useEffect(() => {
    if (fokus >= monate.length) setFokus(Math.max(0, monate.length - 1));
  }, [fokus, monate.length]);

  const waehlen = (b: Bereich | null) => {
    setVorab(b);
    if (!b) {
      anker.current = null;
      onWahl('', '');
      return;
    }
    const [von, bis] = [monate[b[0]], monate[b[1]]];
    if (von && bis) onWahl(von.monat, bis.monat);
  };

  const monatUnter = (x: number): number | null => {
    const r = huelle.current?.getBoundingClientRect();
    if (!r) return null;
    const ziel = document.elementFromPoint(Math.min(Math.max(x, r.left + 1), r.right - 1), r.top + r.height / 2);
    const nr = ziel?.closest<HTMLElement>('[data-monat-nr]')?.dataset.monatNr;
    return nr === undefined ? null : Number(nr);
  };

  const beiDruck = (e: ZeigerEreignis<HTMLDivElement>) => {
    if (e.button !== 0 || e.pointerType === 'touch') return;
    const nr = monatUnter(e.clientX);
    if (nr === null) return;
    zieht.current = { start: nr, bewegt: false };
  };

  const beiBewegung = (e: ZeigerEreignis<HTMLDivElement>) => {
    const nr = monatUnter(e.clientX);
    setZeiger(nr);
    const z = zieht.current;
    if (!z || nr === null) return;
    if (nr !== z.start) z.bewegt = true;
    if (z.bewegt) setVorab(geordnet(z.start, nr));
  };

  const beiLoslassen = (e: ZeigerEreignis<HTMLDivElement>) => {
    const z = zieht.current;
    zieht.current = null;
    if (!z || !z.bewegt) return;
    const nr = monatUnter(e.clientX) ?? z.start;
    anker.current = z.start;
    geradeGezogen.current = true;
    window.setTimeout(() => (geradeGezogen.current = false), 0);
    setFokus(nr);
    waehlen(geordnet(z.start, nr));
  };

  const beiKlick = (nr: number, umschalt: boolean, tippen: boolean) => {
    setFokus(nr);
    if (geradeGezogen.current) {
      geradeGezogen.current = false;
      return;
    }
    const einzeln = sichtbar !== null && sichtbar[0] === sichtbar[1];
    if (umschalt && anker.current !== null) {
      waehlen(geordnet(anker.current, nr));
      return;
    }
    // Touch: Das zweite Antippen setzt das Ende.
    if (tippen && einzeln && anker.current !== null && anker.current !== nr) {
      waehlen(geordnet(anker.current, nr));
      anker.current = null;
      return;
    }
    if (einzeln && sichtbar[0] === nr) {
      waehlen(null);
      return;
    }
    anker.current = nr;
    waehlen([nr, nr]);
  };

  const beiTaste = (e: KeyboardEvent<HTMLButtonElement>, nr: number) => {
    if (e.key === 'ArrowLeft' || e.key === 'ArrowRight' || e.key === 'Home' || e.key === 'End') {
      e.preventDefault();
      const ziel = e.key === 'Home' ? 0 : e.key === 'End' ? monate.length - 1 : Math.min(monate.length - 1, Math.max(0, nr + (e.key === 'ArrowRight' ? 1 : -1)));
      setFokus(ziel);
      huelle.current?.querySelector<HTMLElement>(`[data-monat-nr="${ziel}"]`)?.focus();
      if (e.shiftKey) {
        anker.current ??= nr;
        waehlen(geordnet(anker.current, ziel));
      }
      return;
    }
    if (e.key === 'Enter' || e.key === ' ') {
      e.preventDefault();
      beiKlick(nr, e.shiftKey, false);
      return;
    }
    if (e.key === 'Escape' && sichtbar) {
      e.preventDefault();
      e.stopPropagation();
      waehlen(null);
      return;
    }
    if (e.key === 'ContextMenu' || (e.key === 'F10' && e.shiftKey)) {
      e.preventDefault();
      const r = e.currentTarget.getBoundingClientRect();
      const m = monate[nr];
      if (m) onMenue(m, r.left + r.width / 2, r.top + r.height / 2, e.currentTarget);
    }
  };

  const gezeigt = zeiger !== null ? monate[zeiger] : undefined;

  return (
    <div
      ref={huelle}
      className="ds-monate dg"
      role="group"
      aria-label={beschriftung}
      data-monatswahl
      onPointerDown={beiDruck}
      onPointerMove={beiBewegung}
      onPointerUp={beiLoslassen}
      onPointerLeave={() => {
        setZeiger(null);
        if (zieht.current?.bewegt) setVorab(null);
        zieht.current = null;
      }}
    >
      {/* Fadenkreuz: waagrechte Linie auf Höhe des Werts; das Schild steht am Monat. */}
      {gezeigt && <span className="ds-monate__linie" style={{ bottom: `calc(var(--ds-fuss) + (100% - var(--ds-fuss) - var(--ds-kopf)) * ${gezeigt.hoehe} / 1000)` }} aria-hidden="true" />}
      {monate.map((m, nr) => {
        const drin = sichtbar === null || (nr >= sichtbar[0] && nr <= sichtbar[1]);
        const klassen = ['ds-monat'];
        if (!drin) klassen.push('ds-monat--aus');
        if (sichtbar !== null && drin) klassen.push('ds-monat--gewaehlt');
        if (zeiger === nr) klassen.push('ds-monat--zeiger');
        return (
          <button
            key={m.monat}
            type="button"
            className={klassen.join(' ')}
            tabIndex={nr === fokus ? 0 : -1}
            aria-pressed={sichtbar !== null && drin}
            aria-label={`${m.text}: ${m.wert.betrag.text}, ${m.anzahl_text}${m.laeuft ? ', läuft noch' : ''}${m.vorlaeufig ? ', vorläufig' : ''}${m.vergleich ? `. ${m.vergleich.titel}` : ''}`}
            data-monat={m.monat}
            data-monat-nr={nr}
            onClick={(e) => beiKlick(nr, e.shiftKey, (e.nativeEvent as PointerEvent).pointerType === 'touch')}
            onKeyDown={(e) => beiTaste(e, nr)}
            onFocus={() => setZeiger(nr)}
            onBlur={() => setZeiger((z) => (z === nr ? null : z))}
            onContextMenu={(e) => {
              e.preventDefault();
              onMenue(m, e.clientX, e.clientY, e.currentTarget);
            }}
          >
            <span className="ds-monat__feld">
              <span className="dg-schild ds-monat__schild" data-kennzahl={m.wert.schluessel}>
                {m.wert.betrag.text}
              </span>
              {m.vergleich?.marke != null && <span className="dg-vergleich ds-monat__marke" style={{ bottom: `${m.vergleich.marke / 10}%` }} data-vergleich-marke />}
              <span className={`dg-balken ds-monat__balken${m.laeuft ? ' dg-balken--offen' : ''}${!drin ? ' dg-balken--aus' : ''}`} style={{ height: `${m.hoehe / 10}%` }} />
            </span>
            <span className="dg-schrift ds-monat__name">
              {m.kurz}
              {m.vorlaeufig && <span className="ds-monat__vorlaeufig" aria-hidden="true" title="vorläufig">*</span>}
            </span>
          </button>
        );
      })}
    </div>
  );
}
