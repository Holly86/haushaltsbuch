// Bereich Einstellungen: je Reiter eine Seite. Konten und Banken (AP4), Kategorien und Regeln (AP3).
import { useState } from 'react';
import { startReiter } from '../bereiche';
import { Reiter } from '../teile/Reiter';
import { KategorienUndRegeln, VERFUEGBAR as KATEGORIEN_DA } from './KategorienUndRegeln';
import { KontenUndBanken, VERFUEGBAR as KONTEN_DA } from './KontenUndBanken';
import { Sicherung } from './Sicherung';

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
  const verfuegbar = [
    ...(KONTEN_DA ? ['Konten und Banken'] : []),
    ...(KATEGORIEN_DA ? ['Kategorien und Regeln'] : []),
    'Daten und Sicherung',
  ];
  const [reiter, setReiter] = useState(() =>
    new URLSearchParams(window.location.search).get('seite') === 'sicherung'
      ? 'Daten und Sicherung'
      : startReiter(NAMEN, verfuegbar),
  );

  return (
    <>
      <Reiter namen={NAMEN} aktiv={reiter} verfuegbar={verfuegbar} onWahl={setReiter} />
      {reiter === 'Konten und Banken' && <KontenUndBanken />}
      {reiter === 'Kategorien und Regeln' && <KategorienUndRegeln />}
      {reiter === 'Daten und Sicherung' && <Sicherung onGeaendert={onGeaendert} />}
    </>
  );
}
