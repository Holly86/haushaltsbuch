// Schritt 10 · B: Knöpfe in vier Stufen und der geteilte Knopf mit Menü.
// Das Aussehen steht in stil/oberflaeche.css (.knopf …); wer lieber Klassen schreibt, nimmt
// `knopfKlasse` oder die Klassen direkt.
//
// - haupt:  rot gefüllt – der EINE Hauptknopf einer Seite oder eines Dialogs
// - zweite: mit Tinte gefüllt
// - dritte: umrandet (Standard)
// - text:   Text-Aktion ohne Rahmen; `weiter` färbt sie rot („hier geht es weiter“, Sprung mit „→“),
//           `leise` grau (Abbrechen, Später)
import type { ButtonHTMLAttributes, ReactNode } from 'react';
import { MehrMenue, type MenuePunkt } from './MehrMenue';

export type KnopfStufe = 'haupt' | 'zweite' | 'dritte' | 'text';

interface KlassenWahl {
  stufe?: KnopfStufe;
  klein?: boolean;
  /** Nur bei Text-Aktionen: rot = „hier geht es weiter“. */
  weiter?: boolean;
  /** Nur bei Text-Aktionen: grau. */
  leise?: boolean;
}

/** Klassen eines Knopfs dieser Stufe. */
export function knopfKlasse({ stufe = 'dritte', klein = false, weiter = false, leise = false }: KlassenWahl = {}): string {
  const teile = ['knopf'];
  if (stufe === 'haupt') teile.push('knopf--haupt');
  if (stufe === 'zweite') teile.push('knopf--dunkel');
  if (stufe === 'text') teile.push('knopf--text');
  if (klein) teile.push('knopf--klein');
  if (weiter) teile.push('knopf--weiter');
  if (leise) teile.push('knopf--leise');
  return teile.join(' ');
}

interface Eigenschaften extends KlassenWahl, Omit<ButtonHTMLAttributes<HTMLButtonElement>, 'className'> {
  /** Tastenkürzel, das diesen Knopf auslöst – steht als kleines Schild im Knopf (z. B. „Strg K“, „Esc“). */
  kuerzel?: string;
  /** Zusätzliche Klassen (z. B. für die Anordnung). */
  klasse?: string;
  children: ReactNode;
}

export function Knopf({ stufe, klein, weiter, leise, kuerzel, klasse, children, type = 'button', ...rest }: Eigenschaften) {
  return (
    <button type={type} className={`${knopfKlasse({ stufe, klein, weiter, leise })}${klasse ? ` ${klasse}` : ''}`} {...rest}>
      {children}
      {kuerzel && (
        <kbd className="kuerzel" aria-hidden="true">
          {kuerzel}
        </kbd>
      )}
    </button>
  );
}

interface GeteiltEigenschaften extends Omit<Eigenschaften, 'weiter' | 'leise'> {
  /** Beschriftung des Pfeils für Vorleser, z. B. „Weitere Arten zu speichern“. */
  menueTitel: string;
  punkte: MenuePunkt[];
}

/** Geteilter Knopf: links die häufigste Aktion, rechts „▾“ mit den übrigen als Menü. */
export function GeteilterKnopf({ menueTitel, punkte, stufe = 'zweite', klein, ...rest }: GeteiltEigenschaften) {
  return (
    <span className="knopf-geteilt" data-knopf-geteilt>
      <Knopf stufe={stufe} klein={klein} {...rest} />
      <MehrMenue
        titel={menueTitel}
        punkte={punkte}
        klasse={`${knopfKlasse({ stufe, klein })} knopf-geteilt__pfeil`}
        knopf={
          <svg aria-hidden="true" width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.6" strokeLinecap="round" strokeLinejoin="round">
            <path d="M6 9l6 6 6-6" />
          </svg>
        }
        merkmale={{ 'aria-label': menueTitel }}
      />
    </span>
  );
}
