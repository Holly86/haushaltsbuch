// Schritt 8 · P · Prognose als Linie mit Band (Geld › Vorschau). Bausteine aus `auswertung/`
// (Breite, Hinweisfeld, Achsen-Stil) werden nur benutzt. Hier wird nur Geometrie gerechnet (wo liegt
// ein Punkt); alle Beträge, Achsentexte und Marken kommen fertig aus dem Kern.
import { useState, type KeyboardEvent, type PointerEvent } from 'react';
import '../auswertung/auswertung.css';
import { useBreite, ZeigerFeld } from '../auswertung/gemeinsam';
import type { BandPunkt, Horizont } from '../vertrag/plan';

interface Eigenschaften {
  titel: string;
  horizont: Horizont;
  /** Tageswerte ab heute (mindestens bis `horizont.bis`). */
  verlauf: BandPunkt[];
  linieTitel: string;
  realTitel: string;
  bandTitel: string;
}

const HOEHE = 300;
const LINKS = 72;
const RECHTS = 16;
const OBEN = 18;
const UNTEN = 28;

/**
 * Linie „mit Sicherheit“, Band der Schätzungen, gestrichelt „real“, Reserve bzw. Untergrenze, tiefster Stand
 * und Engpässe. Mit Maus oder Pfeiltasten (Bild auf/ab: eine Woche, Pos1/Ende) lässt sich jeder Tag ablesen.
 */
export function PrognoseDiagramm({ titel, horizont, verlauf, linieTitel, realTitel, bandTitel }: Eigenschaften) {
  const [ref, breite] = useBreite<HTMLDivElement>();
  const [zeiger, setZeiger] = useState<number | null>(null);
  const { diagramm, bis } = horizont;
  const tage = verlauf.slice(0, bis + 1);
  const letzte = Math.max(tage.length - 1, 1);
  const flaeche = Math.max(40, breite - LINKS - RECHTS);
  const x = (stelle: number) => LINKS + (stelle / letzte) * flaeche;
  const spanne = Math.max(diagramm.oben - diagramm.unten, 1);
  const y = (cent: number) => OBEN + ((diagramm.oben - cent) / spanne) * (HOEHE - OBEN - UNTEN);
  // Stufenlinie: Der Stand gilt bis zum nächsten Tag, dann springt er.
  const stufen = (wert: (p: BandPunkt) => number, rueckwaerts = false) => {
    const punkte: string[] = [];
    tage.forEach((p, s) => {
      if (s > 0) punkte.push(`${x(s).toFixed(1)},${y(wert(tage[s - 1] as BandPunkt)).toFixed(1)}`);
      punkte.push(`${x(s).toFixed(1)},${y(wert(p)).toFixed(1)}`);
    });
    return rueckwaerts ? punkte.reverse() : punkte;
  };
  const band = [...stufen((p) => p.oben.cent), ...stufen((p) => p.unten.cent, true)].join(' ');
  const mitBand = bandTitel !== '';

  const stelleAus = (ereignis: PointerEvent<SVGSVGElement>) => {
    const rahmen = ereignis.currentTarget.getBoundingClientRect();
    const stelle = Math.round(((ereignis.clientX - rahmen.left - LINKS) / flaeche) * letzte);
    return Math.min(Math.max(stelle, 0), tage.length - 1);
  };
  const beiTaste = (ereignis: KeyboardEvent<SVGSVGElement>) => {
    const schritt = { ArrowLeft: -1, ArrowRight: 1, PageUp: -7, PageDown: 7 }[ereignis.key];
    if (schritt !== undefined) {
      ereignis.preventDefault();
      setZeiger((bisher) => Math.min(Math.max((bisher ?? 0) + schritt, 0), tage.length - 1));
    } else if (ereignis.key === 'Home') {
      ereignis.preventDefault();
      setZeiger(0);
    } else if (ereignis.key === 'End') {
      ereignis.preventDefault();
      setZeiger(tage.length - 1);
    }
  };

  const tief = tage[diagramm.tiefpunkt.stelle];
  const engpassStellen = new Set(horizont.engpaesse.map((m) => m.stelle));
  const tiefZeigen = tief && !engpassStellen.has(diagramm.tiefpunkt.stelle);
  const anker = (stelle: number) => (x(stelle) > breite - 190 ? 'end' : 'start');
  const versatz = (stelle: number) => (x(stelle) > breite - 190 ? -10 : 10);
  const textHoehe = (cent: number) => (y(cent) > HOEHE - UNTEN - 26 ? y(cent) - 10 : y(cent) + 18);
  // Liegt ein Engpass nah am tiefsten Stand, steht dessen Beschriftung eine Zeile tiefer – beide unter
  // der Linie (der tiefste Punkt hat darunter nichts mehr), oben nur, wenn unten kein Platz ist.
  const nahAmEngpass = horizont.engpaesse.some((m) => Math.abs(x(m.stelle) - x(diagramm.tiefpunkt.stelle)) < 220);
  const tiefHoehe = (cent: number) => {
    if (!nahAmEngpass) return textHoehe(cent);
    const zweiteZeile = Math.max(
      y(cent) + 18,
      ...horizont.engpaesse.map((m) => textHoehe(tage[m.stelle]?.sicher.cent ?? cent) + 16),
    );
    return zweiteZeile <= HOEHE - UNTEN - 4 ? zweiteZeile : y(cent) - 12;
  };
  const gewaehlt = zeiger !== null ? tage[zeiger] : undefined;

  return (
    <div className="diagramm prognose-diagramm dg" ref={ref}>
      <svg
        width={breite}
        height={HOEHE}
        role="img"
        tabIndex={0}
        aria-label={`${titel}: Prognose für ${horizont.titel}. ${horizont.stand.titel}: ${horizont.stand.betrag.text}, Spanne ${horizont.unten.betrag.text} bis ${horizont.oben.betrag.text}. Mit den Pfeiltasten lässt sich jeder Tag ablesen; die Werte stehen auch in der Tabelle.`}
        onPointerMove={(e) => setZeiger(stelleAus(e))}
        onPointerLeave={() => setZeiger(null)}
        onBlur={() => setZeiger(null)}
        onKeyDown={beiTaste}
      >
        {diagramm.achse.map((wert) => (
          <g key={wert.cent}>
            <line
              className={wert.cent === 0 ? 'dg-achse aw-null' : 'dg-raster aw-gitter'}
              x1={LINKS}
              x2={LINKS + flaeche}
              y1={y(wert.cent)}
              y2={y(wert.cent)}
            />
            <text className="dg-schrift aw-achsentext" x={LINKS - 8} y={y(wert.cent) + 4} textAnchor="end">
              {wert.text}
            </text>
          </g>
        ))}
        {diagramm.zeit.map((marke) => (
          <text
            key={marke.stelle}
            className="dg-schrift aw-achsentext"
            x={x(marke.stelle)}
            y={HOEHE - 6}
            textAnchor={marke.stelle === 0 ? 'start' : marke.stelle >= tage.length - 1 ? 'end' : 'middle'}
          >
            {marke.text}
          </text>
        ))}
        {mitBand && <polygon className="prognose-band" points={band} />}
        {diagramm.grenze && (
          <line
            className="diagramm__grenze"
            x1={LINKS}
            x2={LINKS + flaeche}
            y1={y(diagramm.grenze.cent)}
            y2={y(diagramm.grenze.cent)}
          />
        )}
        <polyline className="diagramm__linie diagramm__linie--real prognose-real" points={stufen((p) => p.real.cent).join(' ')} />
        <polyline className="diagramm__linie diagramm__linie--sicher" points={stufen((p) => p.sicher.cent).join(' ')} />
        {tiefZeigen && (
          <g>
            <circle className="diagramm__punkt" cx={x(diagramm.tiefpunkt.stelle)} cy={y(tief.sicher.cent)} r={5} />
            <text
              className="diagramm__marke"
              x={x(diagramm.tiefpunkt.stelle) + versatz(diagramm.tiefpunkt.stelle)}
              y={tiefHoehe(tief.sicher.cent)}
              textAnchor={anker(diagramm.tiefpunkt.stelle)}
            >
              {diagramm.tiefpunkt.text} · {tief.sicher.text}
            </text>
          </g>
        )}
        {horizont.engpaesse.map((marke) => {
          const punkt = tage[marke.stelle];
          if (!punkt) return null;
          return (
            <g key={marke.stelle} data-engpass-marke={marke.stelle}>
              <circle className="diagramm__punkt diagramm__punkt--engpass" cx={x(marke.stelle)} cy={y(punkt.sicher.cent)} r={5} />
              <text
                className="diagramm__marke"
                x={x(marke.stelle) + versatz(marke.stelle)}
                y={textHoehe(punkt.sicher.cent)}
                textAnchor={anker(marke.stelle)}
              >
                {marke.text} · {punkt.sicher.text}
              </text>
            </g>
          );
        })}
        {zeiger !== null && gewaehlt && (
          <g>
            <line className="diagramm__zeiger" x1={x(zeiger)} x2={x(zeiger)} y1={OBEN} y2={HOEHE - UNTEN} />
            <circle className="diagramm__punkt" cx={x(zeiger)} cy={y(gewaehlt.sicher.cent)} r={4} />
          </g>
        )}
      </svg>
      <ZeigerFeld
        zeiger={
          zeiger !== null && gewaehlt
            ? {
                x: Math.min(Math.max(x(zeiger), 110), breite - 110),
                y: Math.max(y(gewaehlt.oben.cent), OBEN + 70),
                zeilen: [
                  gewaehlt.datum,
                  `${linieTitel}: ${gewaehlt.sicher.text}`,
                  ...(mitBand ? [`Spanne: ${gewaehlt.unten.text} bis ${gewaehlt.oben.text}`] : []),
                  `${realTitel}: ${gewaehlt.real.text}`,
                ],
              }
            : null
        }
      />
    </div>
  );
}
