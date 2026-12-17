// Säulen (je Zeitabschnitt, nebeneinander oder gestapelt) und Linien – eigene SVG-Bausteine.
// Achsentexte und Werte kommen fertig aus dem Kern; hier wird nur die Höhe in Bildpunkte umgesetzt.
import { useId, useState, type CSSProperties } from 'react';
import type { Wert } from '../vertrag/auswertung';
import {
  type DiagrammEigenschaften,
  type Zeiger,
  ZeigerFeld,
  differenzZu,
  reihenFarbe,
  tasteWieKlick,
  useBreite,
  wertText,
} from './gemeinsam';

const LINKS = 72;
const RECHTS = 12;
const OBEN = 12;
const UNTEN = 28;

interface Marke {
  /** Der Zeitabschnitt läuft noch: schraffiert statt voll. */
  laeuft: boolean;
  schluessel: string;
  x: number;
  y: number;
  breite: number;
  hoehe: number;
  farbe: string;
  wert: Wert;
  spalte: string;
  spaltenText: string;
  reihe: string;
  reihenName: string;
}

export function Achsen({ ergebnis, onWert, kompakt, linie }: DiagrammEigenschaften & { linie: boolean }) {
  const [ref, breite] = useBreite<HTMLDivElement>();
  const [zeiger, setZeiger] = useState<Zeiger | null>(null);
  const muster = useId().replace(/:/g, '');
  const hoehe = kompakt ? 170 : 300;
  const { skala, spalten, reihen } = ergebnis;
  const gestapelt = ergebnis.darstellung === 'gestapelt';
  const flaecheB = Math.max(40, breite - LINKS - RECHTS);
  const flaecheH = hoehe - OBEN - UNTEN;
  const spanne = Math.max(1, skala.max - skala.min);
  const y = (cent: number) => OBEN + ((skala.max - cent) / spanne) * flaecheH;
  const gw = flaecheB / Math.max(1, spalten.length);
  const mitte = (i: number) => LINKS + gw * i + gw / 2;
  const jedeN = Math.max(1, Math.ceil(46 / gw));

  const marken: Marke[] = [];
  if (!linie) {
    spalten.forEach((s, i) => {
      if (gestapelt) {
        const bw = Math.min(48, gw * 0.62);
        let oben = 0;
        let unten = 0;
        reihen.forEach((r) => {
          const w = r.werte[i];
          if (!w || w.hoehe === 0) return;
          const von = w.hoehe > 0 ? oben : unten;
          const bis = von + w.hoehe;
          if (w.hoehe > 0) oben = bis;
          else unten = bis;
          marken.push({
            schluessel: `${s.schluessel}#${r.schluessel}`,
            x: mitte(i) - bw / 2,
            y: Math.min(y(von), y(bis)),
            breite: bw,
            hoehe: Math.max(1, Math.abs(y(bis) - y(von)) - 1),
            farbe: reihenFarbe(r, reihen.length),
            laeuft: s.laeuft === true,
            wert: w,
            spalte: s.schluessel,
            spaltenText: s.text,
            reihe: r.schluessel,
            reihenName: r.name,
          });
        });
      } else {
        const n = reihen.length;
        const bw = Math.min(40, (gw * 0.72) / n);
        reihen.forEach((r, k) => {
          const w = r.werte[i];
          if (!w) return;
          const x = mitte(i) - (bw * n) / 2 + k * bw + 1;
          marken.push({
            schluessel: `${s.schluessel}#${r.schluessel}`,
            x,
            y: Math.min(y(0), y(w.hoehe)),
            breite: Math.max(2, bw - 2),
            hoehe: w.hoehe === 0 ? 0 : Math.max(1, Math.abs(y(w.hoehe) - y(0))),
            farbe: reihenFarbe(r, reihen.length),
            laeuft: s.laeuft === true,
            wert: w,
            spalte: s.schluessel,
            spaltenText: s.text,
            reihe: r.schluessel,
            reihenName: r.name,
          });
        });
      }
    });
  }

  const zeigen = (m: { x: number; y: number }, spaltenText: string, reihenName: string, w: Wert, differenz?: string) =>
    setZeiger({
      x: Math.min(Math.max(m.x, 60), breite - 60),
      y: m.y,
      zeilen: [
        spaltenText,
        ...(reihen.length > 1 ? [`${reihenName}: ${w.kennzahl.betrag.text}`] : [w.kennzahl.betrag.text]),
        ...(w.anzahl_text ? [w.anzahl_text] : []),
        ...(differenz ? [`Differenz: ${differenz}`] : []),
        ...(w.vorlaeufig ? ['vorläufig'] : []),
      ],
    });
  const differenzText = (reihe: string, spalte: string) => differenzZu(ergebnis, reihe, spalten.findIndex((s) => s.schluessel === spalte))?.betrag.text;
  const waehlen = (spalte: string, reihe: string, w: Wert, text: string) => onWert({ spalte, reihe, wert: w, text });

  return (
    <div className="aw-achsen dg" ref={ref}>
      <svg width={breite} height={hoehe} role="group" aria-label={`${ergebnis.titel} – ${linie ? 'Linie' : 'Säulen'}`}>
        <defs>
          <pattern id={`schraffur-${muster}`} width="6" height="6" patternUnits="userSpaceOnUse" patternTransform="rotate(45)">
            <rect width="6" height="6" fill="transparent" />
            <line x1="0" y1="0" x2="0" y2="6" className="aw-schraffur" />
          </pattern>
          {/* Läuft noch: Die Säule behält ihre Farbe und wird über eine Maske schraffiert (stil/diagramm.css). */}
          <pattern id={`offen-${muster}`} width="6" height="6" patternUnits="userSpaceOnUse" patternTransform="rotate(45)">
            <line x1="1" y1="0" x2="1" y2="6" className="dg-maske-strich" />
          </pattern>
          <mask id={`offen-maske-${muster}`} maskUnits="userSpaceOnUse" x="0" y="0" width={breite} height={hoehe}>
            <rect x="0" y="0" width={breite} height={hoehe} fill={`url(#offen-${muster})`} />
          </mask>
        </defs>
        {skala.striche.map((s) => (
          <g key={s.cent}>
            <line x1={LINKS} x2={LINKS + flaecheB} y1={y(s.cent)} y2={y(s.cent)} className={s.cent === 0 ? 'dg-achse aw-null' : 'dg-raster aw-gitter'} />
            <text x={LINKS - 8} y={y(s.cent) + 4} textAnchor="end" className="dg-schrift aw-achsentext">
              {s.text}
            </text>
          </g>
        ))}
        {spalten.map((s, i) =>
          i % jedeN === 0 ? (
            <text key={s.schluessel} x={mitte(i)} y={hoehe - 8} textAnchor="middle" className="dg-schrift aw-achsentext">
              {s.kurz}
            </text>
          ) : null,
        )}
        {marken.map((m) => (
          <g
            key={m.schluessel}
            className="aw-marke"
            role="button"
            tabIndex={0}
            aria-label={wertText(m.spaltenText, reihen.length > 1 ? m.reihenName : null, m.wert)}
            onClick={() => waehlen(m.spalte, m.reihe, m.wert, `${m.spaltenText}${reihen.length > 1 ? ` · ${m.reihenName}` : ''}`)}
            onKeyDown={tasteWieKlick(() => waehlen(m.spalte, m.reihe, m.wert, `${m.spaltenText}${reihen.length > 1 ? ` · ${m.reihenName}` : ''}`))}
            onMouseEnter={() => zeigen({ x: m.x + m.breite / 2, y: m.y }, m.spaltenText, m.reihenName, m.wert, differenzText(m.reihe, m.spalte))}
            onMouseLeave={() => setZeiger(null)}
            onFocus={() => zeigen({ x: m.x + m.breite / 2, y: m.y }, m.spaltenText, m.reihenName, m.wert, differenzText(m.reihe, m.spalte))}
            onBlur={() => setZeiger(null)}
          >
            {/* Trefferfläche größer als die Säule */}
            <rect x={m.x - 2} y={OBEN} width={m.breite + 4} height={flaecheH} className="aw-treffer" />
            <rect
              x={m.x}
              y={m.y}
              width={m.breite}
              height={m.hoehe}
              className="dg-balken aw-saeule"
              style={{ '--dg-balken': m.farbe } as CSSProperties}
              mask={m.laeuft ? `url(#offen-maske-${muster})` : undefined}
              data-laeuft={m.laeuft ? '' : undefined}
            />
            {m.wert.vorlaeufig && m.hoehe > 0 && <rect x={m.x} y={m.y} width={m.breite} height={m.hoehe} fill={`url(#schraffur-${muster})`} />}
          </g>
        ))}
        {linie &&
          reihen.map((r) => {
            const farbe = reihenFarbe(r, reihen.length);
            const punkte = r.werte.map((w, i) => (w ? { x: mitte(i), y: y(w.hoehe), w, i } : null));
            let pfad = '';
            let neu = true;
            for (const p of punkte) {
              if (!p) {
                neu = true;
                continue;
              }
              pfad += `${neu ? 'M' : 'L'}${p.x.toFixed(1)},${p.y.toFixed(1)} `;
              neu = false;
            }
            return (
              <g key={r.schluessel}>
                <path d={pfad} className="dg-linie" style={{ '--dg-balken': farbe } as CSSProperties} />
                {punkte.map((p) =>
                  p ? (
                    <g
                      key={p.i}
                      className="aw-marke"
                      role="button"
                      tabIndex={0}
                      aria-label={wertText(spalten[p.i]?.text ?? '', reihen.length > 1 ? r.name : null, p.w)}
                      onClick={() => waehlen(spalten[p.i]?.schluessel ?? '', r.schluessel, p.w, `${spalten[p.i]?.text ?? ''}${reihen.length > 1 ? ` · ${r.name}` : ''}`)}
                      onKeyDown={tasteWieKlick(() => waehlen(spalten[p.i]?.schluessel ?? '', r.schluessel, p.w, `${spalten[p.i]?.text ?? ''}${reihen.length > 1 ? ` · ${r.name}` : ''}`))}
                      onMouseEnter={() => zeigen(p, spalten[p.i]?.text ?? '', r.name, p.w, differenzZu(ergebnis, r.schluessel, p.i)?.betrag.text)}
                      onMouseLeave={() => setZeiger(null)}
                      onFocus={() => zeigen(p, spalten[p.i]?.text ?? '', r.name, p.w, differenzZu(ergebnis, r.schluessel, p.i)?.betrag.text)}
                      onBlur={() => setZeiger(null)}
                    >
                      <circle cx={p.x} cy={p.y} r={12} className="aw-treffer" />
                      <circle cx={p.x} cy={p.y} r={4.5} fill={p.w.vorlaeufig ? 'var(--flaeche-karte)' : farbe} stroke={farbe} strokeWidth={2} className="aw-punkt" />
                    </g>
                  ) : null,
                )}
              </g>
            );
          })}
      </svg>
      <ZeigerFeld zeiger={zeiger} />
    </div>
  );
}
