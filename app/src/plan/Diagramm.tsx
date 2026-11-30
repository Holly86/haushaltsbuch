import { useState, type KeyboardEvent, type PointerEvent } from 'react';
import type { VorschauBereich } from '../vertrag/plan';

interface Eigenschaften {
  bereich: VorschauBereich;
  sicherTitel: string;
  realTitel: string;
}

// Zeichenfläche in SVG-Einheiten. Hier wird nur Geometrie gerechnet (wo liegt ein Punkt);
// alle Beträge und Beschriftungen kommen fertig aus dem Kern.
const BREITE = 1000;
const HOEHE = 300;
const LINKS = 70;
const RECHTS = 16;
const OBEN = 18;
const UNTEN = 28;

/**
 * Verlauf der nächsten 90 Tage als Liniendiagramm: „mit Sicherheit“ und „real“, dazu die Reserve-Linie,
 * der tiefste Stand und – falls vorhanden – der Engpass. Mit Maus oder Pfeiltasten lässt sich jeder Tag ablesen.
 */
export function Diagramm({ bereich, sicherTitel, realTitel }: Eigenschaften) {
  const { diagramm, tage } = bereich;
  const [zeiger, setZeiger] = useState<number | null>(null);
  const letzte = Math.max(tage.length - 1, 1);
  const x = (stelle: number) => LINKS + (stelle / letzte) * (BREITE - LINKS - RECHTS);
  const spanne = Math.max(diagramm.oben - diagramm.unten, 1);
  const y = (cent: number) => OBEN + ((diagramm.oben - cent) / spanne) * (HOEHE - OBEN - UNTEN);
  // Stufenlinie: Der Stand gilt bis zum nächsten Tag, dann springt er.
  const linie = (wert: (stelle: number) => number) =>
    tage
      .map((_, stelle) => {
        const punkt = `${x(stelle).toFixed(1)},${y(wert(stelle)).toFixed(1)}`;
        return stelle === 0 ? punkt : `${x(stelle).toFixed(1)},${y(wert(stelle - 1)).toFixed(1)} ${punkt}`;
      })
      .join(' ');

  const stelleAus = (ereignis: PointerEvent<SVGSVGElement>) => {
    const rahmen = ereignis.currentTarget.getBoundingClientRect();
    const anteil = ((ereignis.clientX - rahmen.left) / rahmen.width) * BREITE;
    const stelle = Math.round(((anteil - LINKS) / (BREITE - LINKS - RECHTS)) * letzte);
    return Math.min(Math.max(stelle, 0), tage.length - 1);
  };

  const beiTaste = (ereignis: KeyboardEvent<SVGSVGElement>) => {
    const schritt = { ArrowLeft: -1, ArrowRight: 1, PageUp: -7, PageDown: 7 }[ereignis.key];
    if (schritt !== undefined) {
      ereignis.preventDefault();
      setZeiger((bisher) => Math.min(Math.max((bisher ?? 0) + schritt, 0), tage.length - 1));
    } else if (ereignis.key === 'Home') {
      setZeiger(0);
    } else if (ereignis.key === 'End') {
      setZeiger(tage.length - 1);
    }
  };

  const tief = tage[diagramm.tiefpunkt.stelle];
  const eng = diagramm.engpass ? tage[diagramm.engpass.stelle] : undefined;
  // Tiefpunkt und Engpass am selben Tag: nur der Engpass wird beschriftet.
  const tiefZeigen = tief && diagramm.engpass?.stelle !== diagramm.tiefpunkt.stelle;
  const gewaehlt = zeiger !== null ? tage[zeiger] : undefined;
  const anker = (stelle: number) => (x(stelle) > BREITE - 170 ? 'end' : 'start');
  const versatz = (stelle: number) => (x(stelle) > BREITE - 170 ? -10 : 10);
  // Beschriftung unter dem Punkt; liegt er ganz unten, darüber (sonst stünde sie in der Zeitachse).
  const textHoehe = (cent: number) => (y(cent) > HOEHE - UNTEN - 26 ? y(cent) - 10 : y(cent) + 18);

  return (
    <div className="diagramm">
      <svg
        viewBox={`0 0 ${BREITE} ${HOEHE}`}
        role="img"
        tabIndex={0}
        aria-label={`${bereich.titel}: Verlauf der nächsten 90 Tage. ${bereich.niedrigster.titel}: ${bereich.niedrigster.betrag.text} ${bereich.niedrigster.untertitel ?? ''}. Mit den Pfeiltasten lässt sich jeder Tag ablesen; die Werte stehen auch in der Tabelle darunter.`}
        onPointerMove={(e) => setZeiger(stelleAus(e))}
        onPointerLeave={() => setZeiger(null)}
        onBlur={() => setZeiger(null)}
        onKeyDown={beiTaste}
      >
        {diagramm.achse.map((wert) => (
          <g key={wert.cent}>
            <line
              className={wert.cent === 0 ? 'diagramm__null' : 'diagramm__gitter'}
              x1={LINKS}
              x2={BREITE - RECHTS}
              y1={y(wert.cent)}
              y2={y(wert.cent)}
            />
            <text x={LINKS - 10} y={y(wert.cent) + 4} textAnchor="end">
              {wert.text}
            </text>
          </g>
        ))}
        {diagramm.zeit.map((marke) => (
          <text
            key={marke.stelle}
            x={x(marke.stelle)}
            y={HOEHE - 6}
            textAnchor={marke.stelle === 0 ? 'start' : marke.stelle >= tage.length - 1 ? 'end' : 'middle'}
          >
            {marke.text}
          </text>
        ))}
        {diagramm.grenze && (
          <line
            className="diagramm__grenze"
            x1={LINKS}
            x2={BREITE - RECHTS}
            y1={y(diagramm.grenze.cent)}
            y2={y(diagramm.grenze.cent)}
          />
        )}
        <polyline className="diagramm__linie diagramm__linie--real" points={linie((s) => tage[s]?.real.cent ?? 0)} />
        <polyline className="diagramm__linie diagramm__linie--sicher" points={linie((s) => tage[s]?.sicher.cent ?? 0)} />
        {tiefZeigen && (
          <g>
            <circle className="diagramm__punkt" cx={x(diagramm.tiefpunkt.stelle)} cy={y(tief.sicher.cent)} r={5} />
            <text
              className="diagramm__marke"
              x={x(diagramm.tiefpunkt.stelle) + versatz(diagramm.tiefpunkt.stelle)}
              y={textHoehe(tief.sicher.cent)}
              textAnchor={anker(diagramm.tiefpunkt.stelle)}
            >
              {diagramm.tiefpunkt.text} · {tief.sicher.text}
            </text>
          </g>
        )}
        {diagramm.engpass && eng && (
          <g>
            <circle
              className="diagramm__punkt diagramm__punkt--engpass"
              cx={x(diagramm.engpass.stelle)}
              cy={y(eng.sicher.cent)}
              r={5}
            />
            <text
              className="diagramm__marke"
              x={x(diagramm.engpass.stelle) + versatz(diagramm.engpass.stelle)}
              y={textHoehe(eng.sicher.cent)}
              textAnchor={anker(diagramm.engpass.stelle)}
            >
              {diagramm.engpass.text} · {eng.sicher.text}
            </text>
          </g>
        )}
        {zeiger !== null && gewaehlt && (
          <g>
            <line className="diagramm__zeiger" x1={x(zeiger)} x2={x(zeiger)} y1={OBEN} y2={HOEHE - UNTEN} />
            <circle className="diagramm__punkt" cx={x(zeiger)} cy={y(gewaehlt.real.cent)} r={4} />
            <circle className="diagramm__punkt" cx={x(zeiger)} cy={y(gewaehlt.sicher.cent)} r={4} />
          </g>
        )}
      </svg>
      {zeiger !== null && gewaehlt && (
        <div
          className="diagramm__tipp"
          role="status"
          style={
            x(zeiger) > BREITE / 2
              ? { right: `${100 - (x(zeiger) / BREITE) * 100 + 2}%` }
              : { left: `${(x(zeiger) / BREITE) * 100 + 2}%` }
          }
        >
          <strong>{gewaehlt.datum}</strong>
          <span className="legende">
            <span>
              <i /> {sicherTitel}: <span className="zahl">{gewaehlt.sicher.text}</span>
            </span>
          </span>
          <span className="legende">
            <span>
              <i className="legende--real" /> {realTitel}: <span className="zahl">{gewaehlt.real.text}</span>
            </span>
          </span>
        </div>
      )}
    </div>
  );
}
