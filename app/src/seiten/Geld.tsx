// Bereich Geld: Reiter Konten (Schritt 0), Buchungen (AP3), Vorschau (AP5), Monatsabschluss (später).
import { useState } from 'react';
import { startReiter } from '../bereiche';
import { Reiter } from '../teile/Reiter';
import { Buchungen, VERFUEGBAR as BUCHUNGEN_DA } from './Buchungen';
import { Konten } from './Konten';
import { Monatsabschluss, VERFUEGBAR as ABSCHLUSS_DA } from './Monatsabschluss';
import { Vorschau, VERFUEGBAR as VORSCHAU_DA } from './Vorschau';

const NAMEN = ['Konten', 'Buchungen', 'Vorschau', 'Monatsabschluss'];

interface Eigenschaften {
  gewaehltesKonto: number | null;
  onKontoWahl: (kontoId: number | null) => void;
}

export function Geld({ gewaehltesKonto, onKontoWahl }: Eigenschaften) {
  const verfuegbar = [
    'Konten',
    ...(BUCHUNGEN_DA ? ['Buchungen'] : []),
    ...(VORSCHAU_DA ? ['Vorschau'] : []),
    ...(ABSCHLUSS_DA ? ['Monatsabschluss'] : []),
  ];
  const [reiter, setReiter] = useState(() => (gewaehltesKonto !== null ? 'Konten' : startReiter(NAMEN, verfuegbar)));

  return (
    <>
      <Reiter namen={NAMEN} aktiv={reiter} verfuegbar={verfuegbar} onWahl={setReiter} />
      {reiter === 'Konten' && <Konten gewaehlt={gewaehltesKonto} onWahl={onKontoWahl} />}
      {reiter === 'Buchungen' && <Buchungen />}
      {reiter === 'Vorschau' && <Vorschau />}
      {reiter === 'Monatsabschluss' && <Monatsabschluss />}
    </>
  );
}
