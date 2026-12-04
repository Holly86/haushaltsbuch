// Bereich Steuern (Schritt 3, AP0): Reiter Steuermappe (S1), Betriebe und Übergabe an WISO (S2),
// dazu der Jahresabschluss (Schritt 8 · J) als geführte Prüfliste darüber.
// ?reiter=steuermappe|betriebe|übergabe-an-wiso|jahresabschluss springt direkt hin.
import { useUnterseite } from '../unterseite';
import { Betriebe, VERFUEGBAR as BETRIEBE_DA } from '../steuern/Betriebe';
import { Steuermappe, VERFUEGBAR as MAPPE_DA } from '../steuern/Steuermappe';
import { Uebergabe, VERFUEGBAR as UEBERGABE_DA } from '../steuern/Uebergabe';
import { Jahresabschluss, VERFUEGBAR as ABSCHLUSS_DA } from '../steuern/Jahresabschluss';
import { Platzhalter } from './Platzhalter';

const NAMEN = ['Steuermappe', 'Betriebe', 'Übergabe an WISO', 'Jahresabschluss'];

export function Steuern() {
  const verfuegbar = [
    ...(MAPPE_DA ? ['Steuermappe'] : []),
    ...(BETRIEBE_DA ? ['Betriebe'] : []),
    ...(UEBERGABE_DA ? ['Übergabe an WISO'] : []),
    ...(ABSCHLUSS_DA ? ['Jahresabschluss'] : []),
  ];
  const [reiter] = useUnterseite(NAMEN, verfuegbar);
  if (verfuegbar.length === 0) return <Platzhalter titel="Steuern" />;

  return (
    <>
      {reiter === 'Steuermappe' && <Steuermappe />}
      {reiter === 'Betriebe' && <Betriebe />}
      {reiter === 'Übergabe an WISO' && <Uebergabe />}
      {reiter === 'Jahresabschluss' && <Jahresabschluss />}
    </>
  );
}
