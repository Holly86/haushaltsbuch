// Das Diagramm einer Auswertung als Bild (SVG oder PNG) zum Weitergeben. Es wird nichts gerechnet
// und nichts formatiert: Titel, Beträge, Achsentexte, Datenstand und der Satz zu „vorläufig“ stehen
// im Bild so, wie der Kern sie geliefert hat. Hier werden nur die Farben fest ins Bild geschrieben
// (immer die helle Darstellung – gut für Druck und Weitergabe, auch wenn das Programm dunkel ist)
// und Titel, Legende und Fußzeilen gesetzt. Säulen, Linie und Ring sind das gezeichnete SVG der
// Seite; Balken (Liste ohne Zeitachse) zeichnet diese Datei selbst nach.
import type { AuswertungErgebnis, Wert } from '../vertrag/auswertung';
import { differenzZu, einzelnVorlaeufig, reihenFarbe, spaltenFarbe } from './gemeinsam';

const NS = 'http://www.w3.org/2000/svg';
const STIL = ['fill', 'stroke', 'stroke-width', 'stroke-opacity', 'stroke-dasharray', 'opacity', 'font-size', 'font-family', 'font-weight', 'text-anchor'] as const;
const SCHRIFT = 'Segoe UI, system-ui, sans-serif';
const SCHRAFFUR = 'bild-schraffur';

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
    if (wert && wert !== 'none' && !((name === 'opacity' || name === 'stroke-opacity') && wert === '1')) kopie.setAttribute(name, wert);
    else if (name === 'fill' && wert === 'none') kopie.setAttribute('fill', 'none');
  }
  // Eigene Farbangaben am Element (`style="--dg-balken: var(--…)"`) gelten im Bild nicht – die
  // berechnete Farbe steht jetzt fest im Attribut.
  kopie.removeAttribute('style');
  // Trefferflächen (unsichtbar) bleiben unsichtbar.
  if (original.classList.contains('aw-treffer')) kopie.setAttribute('fill', 'transparent');
  const o = Array.from(original.children);
  const k = Array.from(kopie.children);
  o.forEach((kind, i) => k[i] && stileFestschreiben(kind, k[i]));
}

function element<K extends keyof SVGElementTagNameMap>(name: K, attribute: Record<string, string | number>): SVGElementTagNameMap[K] {
  const e = document.createElementNS(NS, name);
  for (const [k, v] of Object.entries(attribute)) e.setAttribute(k, String(v));
  return e;
}

function text(x: number, y: number, inhalt: string, groesse: number, farbe: string, fett = false, anker: 'start' | 'end' = 'start'): SVGTextElement {
  const t = element('text', { x, y, 'font-size': groesse, 'font-family': SCHRIFT, fill: farbe, 'text-anchor': anker });
  if (fett) t.setAttribute('font-weight', '600');
  t.textContent = inhalt;
  return t;
}

/** Ungefähre Breite eines Texts (für Spalten und Zeilenumbruch; das Bild hat keinen Textfluss). */
function textBreite(inhalt: string, groesse: number): number {
  return inhalt.length * groesse * 0.56;
}

/** Bricht einen Satz an Wortgrenzen um, damit er in die Bildbreite passt. */
export function umbrechen(satz: string, breite: number, groesse: number): string[] {
  const zeilen: string[] = [];
  let zeile = '';
  for (const wort of satz.split(/\s+/).filter(Boolean)) {
    const neu = zeile ? `${zeile} ${wort}` : wort;
    if (zeile && textBreite(neu, groesse) > breite) {
      zeilen.push(zeile);
      zeile = wort;
    } else zeile = neu;
  }
  if (zeile) zeilen.push(zeile);
  return zeilen;
}

/** Schraffur wie auf der Seite: helle Striche über der Farbe des Werts. */
function schraffurMuster(strich: string): SVGDefsElement {
  const defs = element('defs', {});
  const muster = element('pattern', { id: SCHRAFFUR, width: 6, height: 6, patternUnits: 'userSpaceOnUse', patternTransform: 'rotate(45)' });
  muster.appendChild(element('line', { x1: 0, y1: 0, x2: 0, y2: 6, stroke: strich, 'stroke-width': 2 }));
  defs.appendChild(muster);
  return defs;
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

/** Gibt es im Bild einen vorläufigen Wert? */
function mitVorlaeufig(e: AuswertungErgebnis): boolean {
  return e.reihen.some((r) => r.werte.some((w) => w?.vorlaeufig));
}

/** Wie das Bild „vorläufig“ zeigt: Säulen und Balken schraffiert, die Linie mit hohlem Punkt, der Ring gar nicht. */
function zeichenVorlaeufig(e: AuswertungErgebnis): 'schraffur' | 'punkt' | null {
  if (!mitVorlaeufig(e) || e.darstellung === 'ring') return null;
  return e.zeitachse && e.darstellung === 'linie' ? 'punkt' : 'schraffur';
}

/** Balken (Liste ohne Zeitachse), nachgezeichnet: Name, Balken, Anteil und Betrag aus dem Kern. */
function balken(e: AuswertungErgebnis, breite: number, huelle: Element): { g: SVGGElement; hoehe: number } {
  const g = element('g', {});
  const schrift = aufloesen('var(--text)', huelle);
  const linie = aufloesen('var(--rand-feld)', huelle);
  const mehrere = e.reihen.length > 1;
  // „vorläufig“ je Zeile nur, wenn nicht alles vorläufig ist (wie in der Liste); die Fußzeile sagt es immer.
  const jeZeile = einzelnVorlaeufig(e);
  const zeilen = e.spalten.flatMap((s, i) =>
    e.reihen.flatMap((r) => {
      const w = r.werte[i];
      if (!w) return [];
      const rechts = [w.anteil, w.kennzahl.betrag.text, jeZeile && w.vorlaeufig ? 'vorläufig' : null, differenzZu(e, r.schluessel, i) ? `Differenz ${differenzZu(e, r.schluessel, i)!.betrag.text}` : null]
        .filter(Boolean)
        .join(' · ');
      return [{ name: mehrere ? `${s.text} · ${r.name}` : s.text, w, rechts, farbe: mehrere ? reihenFarbe(r, e.reihen.length) : spaltenFarbe(s) }];
    }),
  );
  const nameB = Math.min(breite * 0.36, Math.max(...zeilen.map((z) => textBreite(z.name, 12)), 60) + 12);
  const rechtsB = Math.max(...zeilen.map((z) => textBreite(z.rechts, 12)), 60) + 12;
  const streckeX = nameB;
  const streckeB = Math.max(80, breite - nameB - rechtsB);
  const { min, max } = e.skala;
  const spanne = Math.max(1, max - Math.min(0, min));
  const nullX = streckeX + (-Math.min(0, min) / spanne) * streckeB;
  const ZEILE = 26;
  zeilen.forEach((z, i) => {
    const y = i * ZEILE;
    const zuLang = textBreite(z.name, 12) > nameB - 12;
    const name = zuLang ? `${z.name.slice(0, Math.max(4, Math.floor((nameB - 12) / (12 * 0.56)) - 1))}…` : z.name;
    g.appendChild(text(0, y + 15, name, 12, schrift));
    const w: Wert = z.w;
    const b = (Math.abs(w.hoehe) / spanne) * streckeB;
    const x = w.hoehe < 0 ? nullX - b : nullX;
    const farbe = aufloesen(z.farbe, huelle);
    g.appendChild(element('rect', { x, y: y + 5, width: Math.max(b, 0.5), height: 12, fill: farbe }));
    if (w.vorlaeufig) g.appendChild(element('rect', { x, y: y + 5, width: Math.max(b, 0.5), height: 12, fill: `url(#${SCHRAFFUR})` }));
    g.appendChild(text(breite, y + 15, z.rechts, 12, schrift, false, 'end'));
  });
  if (min < 0) g.appendChild(element('line', { x1: nullX, x2: nullX, y1: 0, y2: zeilen.length * ZEILE, stroke: linie, 'stroke-width': 1 }));
  return { g, hoehe: zeilen.length * ZEILE };
}

/**
 * Das Diagramm als eigenständige SVG-Datei mit Titel, Untertitel, Legende und den Fußzeilen aus
 * dem Kern (Datenstand, „vorläufig“ mit Grund). `huelle` ist der Bereich mit dem Diagramm der Seite.
 * `null`, wenn es für diese Darstellung kein Bild gibt (Tabelle, nichts zu zeigen).
 */
export function alsSvg(huelle: HTMLElement, e: AuswertungErgebnis): string | null {
  if (e.leer || e.darstellung === 'tabelle') return null;
  const svg = huelle.querySelector<SVGSVGElement>('svg');
  const alsBalken = !e.zeitachse && e.darstellung !== 'ring';
  if (!svg && !alsBalken) return null;
  // Immer hell: Die Farben der Seite sind `light-dark(…)`; für die Dauer des Festschreibens gilt
  // auf der Karte die helle Darstellung. Es wird nichts dazwischen gezeichnet (alles synchron).
  const karte = (huelle.closest('.aw-karte') as HTMLElement | null) ?? huelle;
  const vorher = karte.style.colorScheme;
  karte.style.colorScheme = 'light';
  try {
    return zusammensetzen(huelle, karte, svg, alsBalken, e);
  } finally {
    karte.style.colorScheme = vorher;
  }
}

function zusammensetzen(huelle: HTMLElement, karte: HTMLElement, svg: SVGSVGElement | null, alsBalken: boolean, e: AuswertungErgebnis): string {
  const grund = aufloesen('var(--flaeche-bild)', karte);
  const schrift = aufloesen('var(--text)', karte);
  const leise = aufloesen('var(--text-leise)', karte);
  const achtung = aufloesen('var(--achtung)', karte);

  let inhaltB: number;
  let inhaltH: number;
  let inhalt: SVGElement;
  if (alsBalken) {
    inhaltB = Math.min(Math.max(huelle.getBoundingClientRect().width, 520), 900);
    const b = balken(e, inhaltB, karte);
    inhalt = b.g;
    inhaltH = b.hoehe;
  } else {
    const s = svg!;
    inhaltB = Number(s.getAttribute('width')) || s.getBoundingClientRect().width;
    inhaltH = Number(s.getAttribute('height')) || s.getBoundingClientRect().height;
    const kopie = s.cloneNode(true) as SVGSVGElement;
    stileFestschreiben(s, kopie);
    kopie.removeAttribute('role');
    inhalt = kopie;
  }

  const gesamtB = Math.max(inhaltB + 32, 480);
  const textB = gesamtB - 32;
  const eintraege = legende(e);
  const zeichen = zeichenVorlaeufig(e);
  const grundZeilen = e.bild.vorlaeufig && (zeichen || mitVorlaeufig(e) || e.vorlaeufig) ? umbrechen(e.bild.vorlaeufig, textB, 12) : [];
  const oben = 56;
  let y = oben + inhaltH + 8;
  const fuss: (() => void)[] = [];
  const aus = element('svg', { xmlns: NS });

  eintraege.forEach((l) => {
    y += 20;
    const zeileY = y;
    fuss.push(() => {
      aus.appendChild(element('rect', { x: 16, y: zeileY - 10, width: 12, height: 12, fill: aufloesen(l.farbe, karte) }));
      aus.appendChild(text(34, zeileY, l.name, 12, schrift));
    });
  });
  if (zeichen) {
    y += 22;
    const zeileY = y;
    fuss.push(() => {
      if (zeichen === 'schraffur') {
        aus.appendChild(element('rect', { x: 16, y: zeileY - 10, width: 12, height: 12, fill: aufloesen('var(--aw-farbe-8)', karte) }));
        aus.appendChild(element('rect', { x: 16, y: zeileY - 10, width: 12, height: 12, fill: `url(#${SCHRAFFUR})` }));
      } else {
        aus.appendChild(element('circle', { cx: 22, cy: zeileY - 4, r: 4.5, fill: grund, stroke: aufloesen('var(--aw-farbe-8)', karte), 'stroke-width': 2 }));
      }
      aus.appendChild(text(34, zeileY, zeichen === 'schraffur' ? 'Schraffiert = vorläufig' : 'Hohler Punkt = vorläufig', 12, achtung, true));
    });
  }
  grundZeilen.forEach((z, i) => {
    y += i === 0 && !zeichen ? 22 : 16;
    const zeileY = y;
    fuss.push(() => aus.appendChild(text(16, zeileY, z, 12, schrift)));
  });
  if (e.bild.stand) {
    y += 22;
    const zeileY = y;
    fuss.push(() => aus.appendChild(text(16, zeileY, e.bild.stand, 11, leise)));
  }
  const gesamtH = y + 14;

  aus.setAttribute('width', String(gesamtB));
  aus.setAttribute('height', String(gesamtH));
  aus.setAttribute('viewBox', `0 0 ${gesamtB} ${gesamtH}`);
  aus.appendChild(schraffurMuster('rgba(255, 255, 255, 0.75)'));
  aus.appendChild(element('rect', { width: '100%', height: '100%', fill: grund }));
  aus.appendChild(text(16, 26, e.titel, 16, schrift, true));
  aus.appendChild(text(16, 46, e.untertitel, 12, leise));
  if (inhalt instanceof SVGSVGElement) {
    inhalt.setAttribute('x', '16');
    inhalt.setAttribute('y', String(oben));
  } else inhalt.setAttribute('transform', `translate(16 ${oben})`);
  aus.appendChild(inhalt);
  fuss.forEach((zeichnen) => zeichnen());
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
