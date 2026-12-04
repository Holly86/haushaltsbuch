// Schritt 8 · S: Das gezeichnete Diagramm als Bild (SVG oder PNG). Es wird nichts gerechnet und
// nichts formatiert: Titel, Beträge und Achsentexte stehen im Bild so, wie der Kern sie geliefert
// hat. Hier werden nur die Farben der Oberfläche (CSS-Variablen, hell/dunkel) fest ins Bild
// geschrieben, damit es auch außerhalb des Programms gleich aussieht, und Titel und Legende dazu
// gesetzt.
import type { AuswertungErgebnis } from '../vertrag/auswertung';
import { reihenFarbe, spaltenFarbe } from './gemeinsam';

const NS = 'http://www.w3.org/2000/svg';
const STIL = ['fill', 'stroke', 'stroke-width', 'stroke-dasharray', 'opacity', 'font-size', 'font-family', 'font-weight', 'text-anchor'] as const;

/** Eine CSS-Farbe (auch `var(--…)` oder `light-dark(…)`) als feste Farbe, wie sie gerade gilt. */
function aufloesen(farbe: string, bezug: Element): string {
  const probe = document.createElement('span');
  probe.style.color = farbe;
  bezug.appendChild(probe);
  const fest = getComputedStyle(probe).color;
  probe.remove();
  return fest;
}

/** Überträgt die berechneten Stile jedes Elements auf die Kopie (die Kopie kennt kein CSS). */
function stileFestschreiben(original: Element, kopie: Element) {
  const s = getComputedStyle(original);
  for (const name of STIL) {
    const wert = s.getPropertyValue(name);
    if (wert && wert !== 'none' && !(name === 'opacity' && wert === '1')) kopie.setAttribute(name, wert);
    else if (name === 'fill' && wert === 'none') kopie.setAttribute('fill', 'none');
  }
  // Trefferflächen (unsichtbar) bleiben unsichtbar.
  if (original.classList.contains('aw-treffer')) kopie.setAttribute('fill', 'transparent');
  const o = Array.from(original.children);
  const k = Array.from(kopie.children);
  o.forEach((kind, i) => k[i] && stileFestschreiben(kind, k[i]));
}

function text(x: number, y: number, inhalt: string, groesse: number, farbe: string, fett = false): SVGTextElement {
  const t = document.createElementNS(NS, 'text');
  t.setAttribute('x', String(x));
  t.setAttribute('y', String(y));
  t.setAttribute('font-size', String(groesse));
  t.setAttribute('font-family', 'Segoe UI, system-ui, sans-serif');
  t.setAttribute('fill', farbe);
  if (fett) t.setAttribute('font-weight', '600');
  t.textContent = inhalt;
  return t;
}

/** Legende: bei mehreren Reihen deren Namen, beim Ring die Segmente mit Betrag aus dem Kern. */
function legende(e: AuswertungErgebnis): { name: string; farbe: string }[] {
  if (e.reihen.length > 1) return e.reihen.map((r) => ({ name: r.name, farbe: reihenFarbe(r, e.reihen.length) }));
  if (e.darstellung === 'ring') {
    return e.spalten.map((s, i) => {
      const w = e.reihen[0]?.werte[i];
      return { name: w ? `${s.text} · ${w.kennzahl.betrag.text}${w.anteil ? ` · ${w.anteil}` : ''}` : s.text, farbe: spaltenFarbe(s) };
    });
  }
  return [];
}

/** Das Diagramm als eigenständige SVG-Datei mit Titel, Untertitel und Legende. */
export function alsSvg(svg: SVGSVGElement, e: AuswertungErgebnis): string {
  const breite = Number(svg.getAttribute('width')) || svg.getBoundingClientRect().width;
  const hoehe = Number(svg.getAttribute('height')) || svg.getBoundingClientRect().height;
  const huelle = svg.closest('.aw-karte') ?? document.body;
  const grund = aufloesen('var(--flaeche-karte)', huelle);
  const schrift = aufloesen('var(--text)', huelle);
  const leise = aufloesen('var(--text-leise)', huelle);
  const eintraege = legende(e);
  const zeilenLegende = eintraege.length;
  const oben = 56;
  const unten = zeilenLegende > 0 ? 16 + zeilenLegende * 20 : 12;
  const gesamtB = Math.max(breite + 32, 420);
  const gesamtH = oben + hoehe + unten;

  const aus = document.createElementNS(NS, 'svg');
  aus.setAttribute('xmlns', NS);
  aus.setAttribute('width', String(gesamtB));
  aus.setAttribute('height', String(gesamtH));
  aus.setAttribute('viewBox', `0 0 ${gesamtB} ${gesamtH}`);
  const flaeche = document.createElementNS(NS, 'rect');
  flaeche.setAttribute('width', '100%');
  flaeche.setAttribute('height', '100%');
  flaeche.setAttribute('fill', grund);
  aus.appendChild(flaeche);
  aus.appendChild(text(16, 26, e.titel, 16, schrift, true));
  aus.appendChild(text(16, 46, e.untertitel, 12, leise));

  const kopie = svg.cloneNode(true) as SVGSVGElement;
  stileFestschreiben(svg, kopie);
  kopie.removeAttribute('role');
  kopie.setAttribute('x', '16');
  kopie.setAttribute('y', String(oben));
  // Schraffur-Muster (vorläufig) behalten ihre eigene Füllung.
  aus.appendChild(kopie);

  eintraege.forEach((l, i) => {
    const y = oben + hoehe + 16 + i * 20;
    const r = document.createElementNS(NS, 'rect');
    r.setAttribute('x', '16');
    r.setAttribute('y', String(y - 10));
    r.setAttribute('width', '12');
    r.setAttribute('height', '12');
    r.setAttribute('rx', '3');
    r.setAttribute('fill', aufloesen(l.farbe, huelle));
    aus.appendChild(r);
    aus.appendChild(text(34, y, l.name, 12, schrift));
  });
  return new XMLSerializer().serializeToString(aus);
}

/** Dieselbe Grafik als PNG (doppelte Auflösung), als Bytes. */
export async function alsPng(svgText: string): Promise<number[]> {
  const bild = new Image();
  const url = URL.createObjectURL(new Blob([svgText], { type: 'image/svg+xml' }));
  try {
    await new Promise<void>((fertig, fehler) => {
      bild.onload = () => fertig();
      bild.onerror = () => fehler(new Error('Das Bild ließ sich nicht zeichnen.'));
      bild.src = url;
    });
    const faktor = 2;
    const leinwand = document.createElement('canvas');
    leinwand.width = bild.width * faktor;
    leinwand.height = bild.height * faktor;
    const ctx = leinwand.getContext('2d');
    if (!ctx) throw new Error('Das Bild ließ sich nicht zeichnen.');
    ctx.scale(faktor, faktor);
    ctx.drawImage(bild, 0, 0);
    const blob = await new Promise<Blob | null>((fertig) => leinwand.toBlob(fertig, 'image/png'));
    if (!blob) throw new Error('Das Bild ließ sich nicht zeichnen.');
    return Array.from(new Uint8Array(await blob.arrayBuffer()));
  } finally {
    URL.revokeObjectURL(url);
  }
}
