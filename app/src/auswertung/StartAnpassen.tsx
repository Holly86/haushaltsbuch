// Dialog „Start anpassen“: Kacheln ein- und ausblenden, nach oben und unten schieben, breite oder
// schmale Spalte wählen. Gespeichert wird im Haushalt (gleich auf jedem PC).
import { useState } from 'react';
import { aufrufen, fehlertext } from '../api';
import { datenGeaendert } from '../ansicht';
import { Dialog } from '../teile/Dialog';
import { melden } from '../teile/Meldungen';
import type { KachelEingabe, StartKachel } from '../vertrag/auswertung';

const BEREICHE: { bereich: StartKachel['bereich']; titel: string }[] = [
  { bereich: 'oben', titel: 'Kennzahlen oben' },
  { bereich: 'haupt', titel: 'Breite Spalte' },
  { bereich: 'seite', titel: 'Schmale Spalte' },
];

export function StartAnpassen({ kacheln, onSchliessen }: { kacheln: StartKachel[]; onSchliessen: () => void }) {
  const [liste, setListe] = useState(kacheln);
  const [fehler, setFehler] = useState<string | null>(null);
  const [laeuft, setLaeuft] = useState(false);

  const aendern = (kennung: string, teil: Partial<StartKachel>) =>
    setListe((l) => l.map((k) => (k.kennung === kennung ? { ...k, ...teil } : k)));

  /** Verschiebt eine Kachel innerhalb ihres Bereichs um eine Stelle. */
  const schieben = (kennung: string, richtung: -1 | 1) =>
    setListe((l) => {
      const k = l.find((x) => x.kennung === kennung);
      if (!k) return l;
      const gleiche = l.filter((x) => x.bereich === k.bereich);
      const i = gleiche.indexOf(k);
      const ziel = gleiche[i + richtung];
      if (!ziel) return l;
      const a = l.indexOf(k);
      const b = l.indexOf(ziel);
      const neu = [...l];
      neu[a] = ziel;
      neu[b] = k;
      return neu;
    });

  const nachBereich = (b: StartKachel['bereich']) => liste.filter((k) => k.bereich === b);

  const fertig = (m: string) => {
    onSchliessen();
    datenGeaendert();
    melden(m);
  };

  const speichern = () => {
    setLaeuft(true);
    const eingabe: KachelEingabe[] = BEREICHE.flatMap((b) =>
      nachBereich(b.bereich).map((k) => ({ kennung: k.kennung, sichtbar: k.sichtbar, bereich: k.bereich })),
    );
    aufrufen('start_anordnung_speichern', { kacheln: eingabe })
      .then(fertig)
      .catch((g: unknown) => setFehler(fehlertext(g)))
      .finally(() => setLaeuft(false));
  };

  return (
    <Dialog
      titel="Start anpassen"
      untertitel="Kacheln zeigen, ausblenden und ordnen – gilt für den ganzen Haushalt"
      breite="mittel"
      onSchliessen={onSchliessen}
      merkmale={{ 'data-start-anpassen': '' }}
      fuss={
        <>
          <button
            type="button"
            className="knopf"
            disabled={laeuft}
            onClick={() =>
              aufrufen('start_anordnung_zuruecksetzen')
                .then(fertig)
                .catch((g: unknown) => setFehler(fehlertext(g)))
            }
          >
            Standard wiederherstellen
          </button>
          <button type="button" className="knopf" onClick={onSchliessen}>
            Abbrechen
          </button>
          <button type="button" className="knopf knopf--haupt" disabled={laeuft} onClick={speichern}>
            Speichern
          </button>
        </>
      }
    >
      <div className="aw-wert">
        {BEREICHE.map((b) => {
          const eigene = nachBereich(b.bereich);
          if (eigene.length === 0 && b.bereich === 'oben') return null;
          return (
            <section key={b.bereich} className="sa-gruppe" aria-label={b.titel}>
              <h3>{b.titel}</h3>
              {eigene.length === 0 && <p className="leise">Keine Kachel in dieser Spalte.</p>}
              <ul className="sa-liste">
                {eigene.map((k, i) => (
                  <li key={k.kennung} className="sa-zeile" data-kachel={k.kennung}>
                    <label>
                      <input type="checkbox" checked={k.sichtbar} onChange={(e) => aendern(k.kennung, { sichtbar: e.target.checked })} />
                      {k.titel}
                      {k.kennung.startsWith('auswertung:') && <span className="pille pille--info">Auswertung</span>}
                    </label>
                    {b.bereich !== 'oben' && (
                      <select
                        className="auswahl"
                        aria-label={`${k.titel}: Spalte`}
                        value={k.bereich}
                        onChange={(e) => aendern(k.kennung, { bereich: e.target.value as StartKachel['bereich'] })}
                      >
                        <option value="haupt">breit</option>
                        <option value="seite">schmal</option>
                      </select>
                    )}
                    <button type="button" className="knopf knopf--klein" aria-label={`${k.titel} nach oben`} disabled={i === 0} onClick={() => schieben(k.kennung, -1)}>
                      ↑
                    </button>
                    <button
                      type="button"
                      className="knopf knopf--klein"
                      aria-label={`${k.titel} nach unten`}
                      disabled={i === eigene.length - 1}
                      onClick={() => schieben(k.kennung, 1)}
                    >
                      ↓
                    </button>
                  </li>
                ))}
              </ul>
            </section>
          );
        })}
        <p className="leise">Eigene Kacheln entstehen unter Überblick › Auswertungen mit „Auf den Start legen“.</p>
        {fehler && (
          <p className="hinweis hinweis--fehler" role="alert">
            {fehler}
          </p>
        )}
      </div>
    </Dialog>
  );
}
