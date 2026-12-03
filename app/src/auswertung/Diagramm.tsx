// Wählt den Baustein zur Darstellung des Ergebnisses: Ring, Säulen (auch gestapelt), Linie,
// Balken als Liste (ohne Zeitachse) oder Tabelle. Bei mehreren Reihen steht eine Legende darüber.
import type { AuswertungErgebnis } from '../vertrag/auswertung';
import { Achsen } from './Achsen';
import { type DiagrammEigenschaften, reihenFarbe } from './gemeinsam';
import { Liste } from './Liste';
import { Ring } from './Ring';
import { Tabelle } from './Tabelle';

export function Legende({ ergebnis }: { ergebnis: AuswertungErgebnis }) {
  if (ergebnis.reihen.length < 2) return null;
  return (
    <ul className="aw-legende" aria-label="Legende">
      {ergebnis.reihen.map((r) => (
        <li key={r.schluessel}>
          <span className="aw-liste__farbe" style={{ background: reihenFarbe(r, ergebnis.reihen.length) }} aria-hidden="true" />
          {r.name}
        </li>
      ))}
    </ul>
  );
}

export function Diagramm(props: DiagrammEigenschaften) {
  const { ergebnis, kompakt } = props;
  if (ergebnis.leer) return <p className="karte__leer">{ergebnis.leer}</p>;
  const d = ergebnis.darstellung;
  let inhalt;
  if (d === 'tabelle') inhalt = <Tabelle {...props} />;
  else if (d === 'ring') inhalt = <Ring {...props} />;
  else if (!ergebnis.zeitachse) inhalt = <Liste {...props} mitBalken />;
  else inhalt = <Achsen {...props} linie={d === 'linie'} />;
  return (
    <div className="aw-diagramm" data-darstellung={d}>
      {!kompakt && d !== 'tabelle' && <Legende ergebnis={ergebnis} />}
      {inhalt}
    </div>
  );
}
