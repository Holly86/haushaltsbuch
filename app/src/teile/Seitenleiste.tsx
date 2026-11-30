import { useAnsicht } from '../ansicht';
import '../aufgaben/aufgaben.css';
import { HAUPTBEREICHE, NEBENBEREICHE, SCHLOSS_SYMBOL, type Bereich, type Seite } from '../bereiche';
import type { Zustand } from '../vertrag';
import { Pfad } from './Pfad';
import { Symbol } from './Symbol';

interface Eigenschaften {
  zustand: Zustand;
  seite: Seite;
  onSeite: (seite: Seite) => void;
  onSperren: () => void;
}

/** Feste dunkle Leiste links. Im schmalen Fenster bleiben nur die Symbole. */
export function Seitenleiste({ zustand, seite, onSeite, onSperren }: Eigenschaften) {
  // AP4: Zähler offener Aufgaben bei „Start“; rot nur, wenn wichtige dabei sind.
  const aufgaben = useAnsicht('zu_erledigen_ansicht').daten;
  const offen = aufgaben?.anzahl ?? 0;

  const knopf = (bereich: Bereich) => {
    const zaehler = bereich.seite === 'start' && offen > 0;
    const name = zaehler ? `${bereich.titel} – ${offen} offen` : bereich.titel;
    return (
      <button
        key={bereich.seite}
        type="button"
        className="leiste__knopf"
        aria-label={name}
        title={name}
        aria-current={bereich.seite === seite ? 'page' : undefined}
        onClick={() => onSeite(bereich.seite)}
      >
        <Symbol weg={bereich.symbol} />
        <span>{bereich.titel}</span>
        {zaehler && (
          <span
            className={`leiste__zaehler${aufgaben && aufgaben.wichtige > 0 ? ' leiste__zaehler--achtung' : ''}`}
            aria-hidden="true"
            data-zaehler="start"
          >
            {offen}
          </span>
        )}
      </button>
    );
  };

  return (
    <nav className="leiste" aria-label="Bereiche">
      <div className="leiste__marke">
        <div className="marke-zeichen" aria-hidden="true">
          H
        </div>
        <div className="leiste__name">
          <strong>Haushaltsbuch</strong>
          {zustand.haushalt && <span>{zustand.haushalt}</span>}
        </div>
      </div>

      <div className="leiste__liste">{HAUPTBEREICHE.map(knopf)}</div>
      <div className="leiste__luft" />
      <div className="leiste__liste">
        {NEBENBEREICHE.map(knopf)}
        <button type="button" className="leiste__knopf" aria-label="Sperren" title="Sperren" onClick={onSperren}>
          <Symbol weg={SCHLOSS_SYMBOL} />
          <span>Sperren</span>
        </button>
      </div>

      <div className="leiste__fuss">
        <div>
          Daten: <Pfad pfad={zustand.speicherort} />
        </div>
        <div>
          {zustand.nur_lesen ? 'Nur zum Ansehen geöffnet' : 'Geöffnet an diesem PC – für andere gesperrt'}
        </div>
      </div>
    </nav>
  );
}
