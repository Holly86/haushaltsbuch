// Gespeicherte Auswertung als Kachel auf dem Start: Titel, Summe (anklickbar → Rechenweg), kleines
// Diagramm; ein Klick auf einen Wert zeigt die Buchungen. „Öffnen →“ springt zu Überblick › Auswertungen.
import { useEffect, useState } from 'react';
import { aufrufen, fehlertext } from '../api';
import { springen } from '../springen';
import { Rechenweg } from '../teile/Rechenweg';
import { Seitenpanel } from '../teile/Seitenpanel';
import type { StartKachel } from '../vertrag/auswertung';
import type { AuswertungErgebnis } from '../vertrag/auswertung';
import { Diagramm } from './Diagramm';
import type { WertZiel } from './gemeinsam';
import { WertDialog } from './WertDialog';

const DATEN_GEAENDERT = 'hhb-daten-geaendert';

export function AuswertungKachel({ kachel }: { kachel: StartKachel }) {
  const [ergebnis, setErgebnis] = useState<AuswertungErgebnis | null>(null);
  const [fehler, setFehler] = useState<string | null>(null);
  const [wert, setWert] = useState<WertZiel | null>(null);
  const [rechenweg, setRechenweg] = useState(false);
  const abfrage = kachel.abfrage;
  const abfrageText = JSON.stringify(abfrage);

  useEffect(() => {
    if (!abfrageText || abfrageText === 'null') return;
    let aktuell = true;
    const laden = () =>
      aufrufen('auswertung_rechnen', { abfrage: JSON.parse(abfrageText) })
        .then((e) => aktuell && setErgebnis(e))
        .catch((g: unknown) => aktuell && setFehler(fehlertext(g)));
    laden();
    window.addEventListener(DATEN_GEAENDERT, laden);
    return () => {
      aktuell = false;
      window.removeEventListener(DATEN_GEAENDERT, laden);
    };
  }, [abfrageText]);

  const id = Number(kachel.kennung.split(':')[1]);
  const summe = ergebnis?.summe ?? ergebnis?.weitere[ergebnis.weitere.length - 1] ?? null;

  return (
    <section className="karte aw-kachel" aria-label={kachel.titel} data-start-auswertung={id}>
      <div className="aw-kachel__kopf">
        <h2 className="aw-kachel__titel">{kachel.titel}</h2>
        <button type="button" className="knopf knopf--klein knopf--text knopf--weiter" onClick={() => springen({ seite: 'auswertungen', reiter: null, id })}>
          Öffnen →
        </button>
      </div>
      {fehler && <p className="hinweis hinweis--fehler">{fehler}</p>}
      {!ergebnis && !fehler && <p className="leise">Lädt …</p>}
      {ergebnis && (
        <>
          <div className="aw-kachel__summe">
            {summe && (
              <button type="button" className="kennzahl__wert--knopf aw-kachel__wert" title="Wie gerechnet?" onClick={() => setRechenweg(true)}>
                <span className="zahl" data-kennzahl={summe.schluessel}>
                  {summe.betrag.text}
                </span>
              </button>
            )}
            {ergebnis.vorlaeufig && <span className="pille pille--achtung">vorläufig</span>}
            <span className="aw-kachel__unter">{ergebnis.untertitel}</span>
          </div>
          <Diagramm ergebnis={ergebnis} onWert={setWert} kompakt />
        </>
      )}
      {wert && ergebnis && (
        <WertDialog abfrage={ergebnis.abfrage} ziel={wert} buchungenMoeglich={ergebnis.buchungen_moeglich} onSchliessen={() => setWert(null)} />
      )}
      {rechenweg && summe && (
        <Seitenpanel titel={`${summe.titel} – wie gerechnet?`} untertitel="Rechenweg" onSchliessen={() => setRechenweg(false)}>
          <Rechenweg zeilen={summe.rechenweg} ergebnisTitel={summe.titel} ergebnis={summe.betrag} schluessel={summe.schluessel} />
        </Seitenpanel>
      )}
    </section>
  );
}
