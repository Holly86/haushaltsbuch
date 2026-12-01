// T5 · System › Daten und Sicherung: Abschnitt „Programmversion und Neuigkeiten“ (V6: aufklappbar).
// Version und Liste kommen aus dem Kern (eingebettet aus docs/WAS-IST-NEU.md).
import { useState } from 'react';
import { Abschnitt } from '../teile/Abschnitt';
import type { VersionAnzeige } from '../vertrag/notfall';
import './notfall.css';

export function Programmversion({ version }: { version: VersionAnzeige }) {
  const [alle, setAlle] = useState(false);
  const [neueste, ...fruehere] = version.neuigkeiten;
  const sichtbar = alle ? version.neuigkeiten : neueste ? [neueste] : [];

  return (
    <Abschnitt
      titel="Programmversion und Neuigkeiten"
      merken="sicherung.programmversion"
      rechts={<span className="klein">{version.programm}</span>}
      kurz={version.datenstand}
      merkmale={{ 'aria-label': 'Programmversion und Neuigkeiten', 'data-programmversion': '' }}
    >
      <div className="karte__inhalt">
        <p style={{ margin: 0 }}>
          <strong data-version>{version.programm}</strong>
        </p>
        <p className="klein leise" style={{ margin: '2px 0 0' }}>
          {version.datenstand}
        </p>
        <p className="klein leise" style={{ margin: '8px 0 0' }}>
          {version.update}
        </p>
      </div>
      {sichtbar.map((n) => (
        <div className="nf-schritt" key={n.titel} data-neuigkeit>
          <h3>Was ist neu · {n.titel}</h3>
          <ul className="nf-liste">
            {n.punkte.map((p) => (
              <li key={p}>{p}</li>
            ))}
          </ul>
        </div>
      ))}
      {fruehere.length > 0 && (
        <div className="knopfreihe">
          <button type="button" className="knopf" aria-expanded={alle} onClick={() => setAlle(!alle)}>
            {alle ? 'Nur das Neueste zeigen' : 'Frühere Schritte zeigen'}
          </button>
        </div>
      )}
    </Abschnitt>
  );
}
