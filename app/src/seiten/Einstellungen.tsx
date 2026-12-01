// Bereich Einstellungen: je Reiter eine Seite. Haushalt, Berechnung und Darstellung (T1),
// Konten und Banken (AP4), Kategorien und Regeln (AP3), Daten und Sicherung.
import { useState } from 'react';
import { startReiter } from '../bereiche';
import { Berechnung } from '../einstellungen/Berechnung';
import { Darstellung } from '../einstellungen/Darstellung';
import { Haushalt } from '../einstellungen/Haushalt';
import { Reiter } from '../teile/Reiter';
import { KategorienUndRegeln, VERFUEGBAR as KATEGORIEN_DA } from './KategorienUndRegeln';
import { KontenUndBanken, VERFUEGBAR as KONTEN_DA } from './KontenUndBanken';
import { Sicherung } from './Sicherung';

/** T1: Haushalt, Berechnung und Darstellung haben Inhalt. */
export const VERFUEGBAR = true;

const NAMEN = [
  'Haushalt',
  'Konten und Banken',
  'Kategorien und Regeln',
  'Berechnung',
  'Daten und Sicherung',
  'Darstellung',
];

interface Eigenschaften {
  /** Wird gerufen, wenn sich eine Einstellung geändert hat, die das ganze Programm betrifft. */
  onGeaendert: () => void;
}

export function Einstellungen({ onGeaendert }: Eigenschaften) {
  // Ohne Angabe in der Adresse öffnet der erste verfügbare Reiter: weiter „Konten und Banken“
  // (am häufigsten gebraucht), nicht „Haushalt“.
  const verfuegbar = [
    ...(KONTEN_DA ? ['Konten und Banken'] : []),
    ...(KATEGORIEN_DA ? ['Kategorien und Regeln'] : []),
    ...(VERFUEGBAR ? ['Haushalt', 'Berechnung'] : []),
    'Daten und Sicherung',
    ...(VERFUEGBAR ? ['Darstellung'] : []),
  ];
  const [reiter, setReiter] = useState(() =>
    new URLSearchParams(window.location.search).get('seite') === 'sicherung'
      ? 'Daten und Sicherung'
      : startReiter(NAMEN, verfuegbar),
  );

  return (
    <>
      <Reiter namen={NAMEN} aktiv={reiter} verfuegbar={verfuegbar} onWahl={setReiter} />
      {reiter === 'Haushalt' && <Haushalt onGeaendert={onGeaendert} />}
      {reiter === 'Konten und Banken' && <KontenUndBanken />}
      {reiter === 'Kategorien und Regeln' && <KategorienUndRegeln />}
      {reiter === 'Berechnung' && <Berechnung />}
      {reiter === 'Daten und Sicherung' && <Sicherung onGeaendert={onGeaendert} />}
      {reiter === 'Darstellung' && <Darstellung />}
    </>
  );
}
