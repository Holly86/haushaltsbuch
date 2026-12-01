// Gruppe System, Teile der Seite „einstellungen“: Haushalt und Berechnung (T1), Konten und Banken (AP4),
// Kategorien und Regeln (AP3), Daten und Sicherung. Die Darstellung steht im Haushaltsmenü (Dialog);
// die alte Adresse …&reiter=darstellung öffnet denselben Dialog über Haushalt.
import { useState } from 'react';
import { reiterAusAdresse } from '../bereiche';
import { Darstellung } from '../einstellungen/Darstellung';
import { Dialog } from '../teile/Dialog';
import { useUnterseite } from '../unterseite';
import { Berechnung } from '../einstellungen/Berechnung';
import { Haushalt } from '../einstellungen/Haushalt';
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
  ];
  const [reiter] = useUnterseite(
    NAMEN,
    verfuegbar,
    new URLSearchParams(window.location.search).get('seite') === 'sicherung' ? 'Daten und Sicherung' : undefined,
  );

  const [darstellung, setDarstellung] = useState(() => reiterAusAdresse() === 'darstellung');

  return (
    <>
      {darstellung && (
        <Dialog
          titel="Darstellung auf diesem PC"
          breite="schmal"
          onSchliessen={() => setDarstellung(false)}
          merkmale={{ 'data-darstellung-dialog': '' }}
        >
          <Darstellung />
        </Dialog>
      )}
      {reiter === 'Haushalt' && <Haushalt onGeaendert={onGeaendert} />}
      {reiter === 'Konten und Banken' && <KontenUndBanken />}
      {reiter === 'Kategorien und Regeln' && <KategorienUndRegeln />}
      {reiter === 'Berechnung' && <Berechnung />}
      {reiter === 'Daten und Sicherung' && <Sicherung onGeaendert={onGeaendert} />}
    </>
  );
}
