// Bereich Geld: Reiter Konten (Schritt 0), Buchungen (AP3), Vorschau (AP5), Monatsabschluss (später).
import { useUnterseite } from '../unterseite';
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
  const [reiter] = useUnterseite(NAMEN, verfuegbar, gewaehltesKonto !== null ? 'Konten' : undefined);

  return (
    <>
      {reiter === 'Konten' && <Konten gewaehlt={gewaehltesKonto} onWahl={onKontoWahl} />}
      {reiter === 'Buchungen' && <Buchungen />}
      {reiter === 'Vorschau' && <Vorschau />}
      {reiter === 'Monatsabschluss' && <Monatsabschluss />}
    </>
  );
}
