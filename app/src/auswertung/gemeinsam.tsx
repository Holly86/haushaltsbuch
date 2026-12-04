// Gemeinsames der Diagramm-Bausteine (Schritt 7 · A). Hier wird nichts gerechnet, was angezeigt
// wird: Beträge, Anteile und Achsentexte kommen fertig aus dem Kern. Umgerechnet wird nur die
// Höhe (Cent) in Bildpunkte.
import { useEffect, useRef, useState } from 'react';
import type { Kennzahl } from '../vertrag';
import type { AuswertungErgebnis, Reihe, Spalte, Wert } from '../vertrag/auswertung';

/** Was angeklickt wurde: Spalte (oder Unterzeile), Reihe und der Wert. */
export interface WertZiel {
  spalte: string;
  reihe: string;
  wert: Wert;
  /** Für den Titel des Dialogs, z. B. „Nov. 2026 · Ausgaben“. */
  text: string;
}

export interface DiagrammEigenschaften {
  ergebnis: AuswertungErgebnis;
  onWert: (ziel: WertZiel) => void;
  /** Kleine Fassung für Kacheln auf dem Start (ohne Legende und Tabelle). */
  kompakt?: boolean;
  /** Aufgeklappte Spalten (Kategorie → Unterkategorien). */
  offen?: Set<string>;
  onUmschalten?: (spalte: string) => void;
  /** Schritt 8 · S: öffnet den Rechenweg einer Kennzahl (Differenz zum Vorjahr). Optional. */
  onRechenweg?: (k: Kennzahl) => void;
}

/** Schritt 8 · S: Differenz zum Vorjahr für den Wert der Vorjahresreihe `reihe` in Spalte `i`. */
export function differenzZu(e: AuswertungErgebnis, reihe: string, i: number): Kennzahl | null {
  if (!e.vorjahr || !reihe.startsWith('vorjahr:')) return null;
  const basis = reihe.slice('vorjahr:'.length);
  return e.vorjahr.differenzen.find((d) => d.reihe === basis)?.werte[i] ?? null;
}

/** Farbe einer Spalte (Ring, Balken ohne Reihen): feste Palette, 8 = grau. */
export function spaltenFarbe(s: Spalte): string {
  return `var(--aw-farbe-${s.farbe})`;
}

/** Farbe einer Reihe: Einnahmen grün, Ausgaben blau, eine einzelne neutrale Reihe violett, sonst Palette. */
export function reihenFarbe(r: Reihe, anzahl: number): string {
  // Schritt 8 · S: das Vorjahr blasser in der Farbe seiner Reihe (grau bei einer Reihe).
  if (r.art === 'vorjahr') {
    if (r.schluessel === 'vorjahr:einnahmen') return 'var(--aw-vorjahr-einnahme)';
    if (r.schluessel === 'vorjahr:ausgaben') return 'var(--aw-vorjahr-ausgabe)';
    return 'var(--aw-vorjahr)';
  }
  if (r.art === 'einnahme') return 'var(--aw-einnahme)';
  if (r.art === 'ausgabe') return 'var(--aw-ausgabe)';
  if (anzahl === 1) return 'var(--aw-neutral)';
  return `var(--aw-farbe-${r.farbe})`;
}

/** Breite eines Elements in Bildpunkten (für SVG-Diagramme, die mit der Seite mitwachsen). */
export function useBreite<T extends HTMLElement>(): [React.RefObject<T | null>, number] {
  const ref = useRef<T>(null);
  const [breite, setBreite] = useState(600);
  useEffect(() => {
    const element = ref.current;
    if (!element) return;
    const messen = () => setBreite(Math.max(200, Math.floor(element.getBoundingClientRect().width)));
    messen();
    const beobachter = new ResizeObserver(messen);
    beobachter.observe(element);
    return () => beobachter.disconnect();
  }, []);
  return [ref, breite];
}

/** Text für Vorlesen und Hinweisfeld eines Werts. */
export function wertText(spalte: string, reihe: string | null, w: Wert): string {
  return [spalte, reihe ? `${reihe}: ${w.kennzahl.betrag.text}` : w.kennzahl.betrag.text, w.anzahl_text, w.anteil, w.vorlaeufig ? 'vorläufig' : null]
    .filter(Boolean)
    .join(' · ');
}

/** Enter und Leertaste lösen aus wie ein Klick (für SVG-Marken mit role="button"). */
export function tasteWieKlick(tun: () => void) {
  return (e: React.KeyboardEvent) => {
    if (e.key === 'Enter' || e.key === ' ') {
      e.preventDefault();
      tun();
    }
  };
}

/** Kleines Hinweisfeld über einem Wert (Maus oder Tastatur). */
export interface Zeiger {
  x: number;
  y: number;
  zeilen: string[];
}

export function ZeigerFeld({ zeiger }: { zeiger: Zeiger | null }) {
  if (!zeiger) return null;
  return (
    <div className="aw-zeiger" style={{ left: zeiger.x, top: zeiger.y }} role="presentation">
      {zeiger.zeilen.map((z, i) => (
        <div key={i} className={i === 0 ? 'aw-zeiger__titel' : undefined}>
          {z}
        </div>
      ))}
    </div>
  );
}

/**
 * Sind nur manche Werte vorläufig? Dann bekommt jeder vorläufige Wert seine Pille. Sind alle
 * vorläufig, steht das einmal oben als Hinweis (und an der Summe) – nicht in jeder Zeile.
 */
export function einzelnVorlaeufig(e: AuswertungErgebnis): boolean {
  const werte = e.reihen.flatMap((r) => r.werte).filter((w): w is Wert => w !== null);
  return werte.some((w) => w.vorlaeufig) && werte.some((w) => !w.vorlaeufig);
}
