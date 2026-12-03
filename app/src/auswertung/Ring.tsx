// Ring (Anteile ohne Zeitachse): Summe in der Mitte, Segmente anklickbar, aufgeklappte Kategorie
// als äußerer Ring mit ihren Unterkategorien. Daneben die Liste mit Beträgen und Anteilen aus dem Kern.
import { useState } from 'react';
import type { Spalte, Wert } from '../vertrag/auswertung';
import { type DiagrammEigenschaften, type Zeiger, ZeigerFeld, spaltenFarbe, tasteWieKlick, wertText } from './gemeinsam';
import { Liste } from './Liste';

function bogen(cx: number, cy: number, r1: number, r2: number, von: number, bis: number): string {
  const p = (r: number, w: number) => [cx + r * Math.cos(w), cy + r * Math.sin(w)] as const;
  const gross = bis - von > Math.PI ? 1 : 0;
  const [a1x, a1y] = p(r2, von);
  const [a2x, a2y] = p(r2, bis);
  const [i2x, i2y] = p(r1, bis);
  const [i1x, i1y] = p(r1, von);
  return `M${a1x},${a1y} A${r2},${r2} 0 ${gross} 1 ${a2x},${a2y} L${i2x},${i2y} A${r1},${r1} 0 ${gross} 0 ${i1x},${i1y} Z`;
}

interface Segment {
  spalte: Spalte;
  wert: Wert;
  von: number;
  bis: number;
}

export function Ring(props: DiagrammEigenschaften) {
  const { ergebnis, onWert, kompakt, offen } = props;
  const [zeiger, setZeiger] = useState<Zeiger | null>(null);
  const groesse = kompakt ? 150 : 240;
  const c = groesse / 2;
  const aussen = c - 14;
  const innen = aussen * 0.62;
  const reihe = ergebnis.reihen[0];
  const werte = ergebnis.spalten
    .map((s, i) => ({ spalte: s, wert: reihe?.werte[i] ?? null }))
    .filter((x): x is { spalte: Spalte; wert: Wert } => x.wert !== null && x.wert.hoehe > 0);
  const gesamt = werte.reduce((a, x) => a + x.wert.hoehe, 0);
  const luecke = werte.length > 1 ? 0.012 : 0;
  let winkel = -Math.PI / 2;
  const segmente: Segment[] = werte.map((x) => {
    const teil = (x.wert.hoehe / Math.max(1, gesamt)) * Math.PI * 2;
    const s = { spalte: x.spalte, wert: x.wert, von: winkel + luecke / 2, bis: winkel + teil - luecke / 2 };
    winkel += teil;
    return s;
  });
  const zeigen = (seg: { von: number; bis: number }, zeilen: string[]) => {
    const m = (seg.von + seg.bis) / 2;
    setZeiger({ x: c + (aussen + 6) * Math.cos(m), y: c + (aussen + 6) * Math.sin(m), zeilen });
  };
  const summe = ergebnis.summe;

  return (
    <div className={`aw-ring${kompakt ? ' aw-ring--kompakt' : ''}`}>
      <div className="aw-ring__bild">
        <svg width={groesse} height={groesse} role="group" aria-label={`${ergebnis.titel} – Ring`}>
          {segmente.map((seg) => {
            const ziel = { spalte: seg.spalte.schluessel, reihe: '', wert: seg.wert, text: seg.spalte.text };
            const auf = offen?.has(seg.spalte.schluessel) && seg.spalte.unter.length > 0;
            const unterGesamt = seg.spalte.unter.reduce((a, u) => a + Math.max(0, u.wert.hoehe), 0);
            let u0 = seg.von;
            return (
              <g key={seg.spalte.schluessel}>
                <g
                  className="aw-marke"
                  role="button"
                  tabIndex={0}
                  aria-label={wertText(seg.spalte.text, null, seg.wert)}
                  onClick={() => onWert(ziel)}
                  onKeyDown={tasteWieKlick(() => onWert(ziel))}
                  onMouseEnter={() => zeigen(seg, [seg.spalte.text, seg.wert.kennzahl.betrag.text, seg.wert.anteil ?? ''])}
                  onMouseLeave={() => setZeiger(null)}
                  onFocus={() => zeigen(seg, [seg.spalte.text, seg.wert.kennzahl.betrag.text, seg.wert.anteil ?? ''])}
                  onBlur={() => setZeiger(null)}
                >
                  <path d={bogen(c, c, innen, auf ? aussen - 8 : aussen, seg.von, seg.bis)} fill={spaltenFarbe(seg.spalte)} className="aw-segment" />
                </g>
                {auf &&
                  seg.spalte.unter
                    .filter((u) => u.wert.hoehe > 0)
                    .map((u, k) => {
                      const teil = ((seg.bis - seg.von) * u.wert.hoehe) / Math.max(1, unterGesamt);
                      const unterSeg = { von: u0 + 0.004, bis: u0 + teil - 0.004 };
                      u0 += teil;
                      const uziel = { spalte: u.schluessel, reihe: '', wert: u.wert, text: `${seg.spalte.text} › ${u.text}` };
                      return (
                        <g
                          key={u.schluessel}
                          className="aw-marke"
                          role="button"
                          tabIndex={0}
                          aria-label={wertText(`${seg.spalte.text} › ${u.text}`, null, u.wert)}
                          onClick={() => onWert(uziel)}
                          onKeyDown={tasteWieKlick(() => onWert(uziel))}
                          onMouseEnter={() => zeigen(unterSeg, [u.text, u.wert.kennzahl.betrag.text, u.wert.anteil ?? ''])}
                          onMouseLeave={() => setZeiger(null)}
                          onFocus={() => zeigen(unterSeg, [u.text, u.wert.kennzahl.betrag.text, u.wert.anteil ?? ''])}
                          onBlur={() => setZeiger(null)}
                        >
                          <path
                            d={bogen(c, c, aussen - 5, aussen + 6, unterSeg.von, unterSeg.bis)}
                            fill={spaltenFarbe(seg.spalte)}
                            opacity={1 - (k % 4) * 0.18}
                            className="aw-segment"
                          />
                        </g>
                      );
                    })}
              </g>
            );
          })}
        </svg>
        {summe && (
          <div className="aw-ring__mitte" aria-hidden="true">
            {/* Im kleinen Ring (Kachel) passt die Summe nicht ins Loch – sie steht schon über dem Ring. */}
            {!kompakt && <span className="aw-ring__summe zahl">{summe.betrag.text}</span>}
            <span className="aw-ring__titel">{ergebnis.abfrage.kennzahl === 'einnahmen' ? 'Einnahmen' : ergebnis.reihen[0]?.name}</span>
          </div>
        )}
        <ZeigerFeld zeiger={zeiger} />
      </div>
      {kompakt ? <Legende segmente={werte} onWert={onWert} /> : <Liste {...props} />}
    </div>
  );
}

/** Legende der kleinen Kachel: jedes Segment mit Farbe, Name, Anteil und Betrag (alles aus dem Kern). */
function Legende({ segmente, onWert }: { segmente: { spalte: Spalte; wert: Wert }[]; onWert: DiagrammEigenschaften['onWert'] }) {
  return (
    <ul className="aw-kleinlegende" aria-label="Legende">
      {segmente.map(({ spalte, wert }) => {
        const ziel = { spalte: spalte.schluessel, reihe: '', wert, text: spalte.text };
        return (
          <li key={spalte.schluessel}>
            <button type="button" className="aw-kleinlegende__zeile" aria-label={wertText(spalte.text, null, wert)} onClick={() => onWert(ziel)}>
              <span className="aw-kleinlegende__farbe" style={{ background: spaltenFarbe(spalte) }} aria-hidden="true" />
              <span className="aw-kleinlegende__name" title={spalte.text}>
                {spalte.text}
              </span>
              <span className="aw-kleinlegende__anteil">{wert.anteil ?? ''}</span>
              <span className="aw-kleinlegende__betrag zahl" data-kennzahl={wert.kennzahl.schluessel}>
                {wert.kennzahl.betrag.text}
              </span>
            </button>
          </li>
        );
      })}
    </ul>
  );
}
