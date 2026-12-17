// Klick auf einen Wert: Dialog mit dem Wert (anklickbar → Rechenweg) und den Buchungen dahinter.
// Beim Kontostand gibt es keine einzelnen Buchungen – dann steht gleich der Rechenweg da.
import { useEffect, useState } from 'react';
import { aufrufen, fehlertext } from '../api';
import { springen } from '../springen';
import { Dialog } from '../teile/Dialog';
import { Kennzahl } from '../teile/Kennzahl';
import { Rechenweg } from '../teile/Rechenweg';
import type { Abfrage, AuswertungBuchungen } from '../vertrag/auswertung';
import type { WertZiel } from './gemeinsam';
import { Hinweis } from '../teile/Hinweis';

interface Eigenschaften {
  abfrage: Abfrage;
  ziel: WertZiel;
  buchungenMoeglich: boolean;
  onSchliessen: () => void;
  /** Schritt 10 · B2a: Bei einem Bereich der Ausgaben – weiter in den Drill-down an dieser Stelle. */
  onHineinsehen?: (pfad: string[]) => void;
}

export function WertDialog({ abfrage, ziel, buchungenMoeglich, onSchliessen, onHineinsehen }: Eigenschaften) {
  const [daten, setDaten] = useState<AuswertungBuchungen | null>(null);
  const [fehler, setFehler] = useState<string | null>(null);
  const [rechenweg, setRechenweg] = useState(!buchungenMoeglich);
  const k = ziel.wert.kennzahl;
  // Hineinsehen geht bei einem Bereich der Ausgaben ohne weitere Filter (derselbe Wert wie dort).
  const hinein =
    onHineinsehen &&
    abfrage.kennzahl === 'ausgaben' &&
    abfrage.gruppe === 'kategorie' &&
    abfrage.kategorien.length === 0 &&
    abfrage.text === '' &&
    (abfrage.schlagwoerter ?? []).length === 0 &&
    /^kategorie:(\d+|ohne)$/.test(ziel.spalte)
      ? onHineinsehen
      : null;

  useEffect(() => {
    if (!buchungenMoeglich) return;
    let aktuell = true;
    aufrufen('auswertung_buchungen', { abfrage, spalte: ziel.spalte, reihe: ziel.reihe })
      .then((d) => aktuell && setDaten(d))
      .catch((g: unknown) => aktuell && setFehler(fehlertext(g)));
    return () => {
      aktuell = false;
    };
  }, [abfrage, ziel, buchungenMoeglich]);

  return (
    <Dialog
      titel={ziel.text}
      untertitel={k.titel}
      breite="breit"
      onSchliessen={onSchliessen}
      merkmale={{ 'data-wert-dialog': '' }}
      fuss={
        <>
          {hinein && (
            <button type="button" className="knopf knopf--text knopf--weiter" data-hineinsehen onClick={() => hinein([ziel.spalte])}>
              Hineinsehen →
            </button>
          )}
          <button type="button" className="knopf" onClick={onSchliessen}>
            Schließen
          </button>
        </>
      }
    >
      <div className="aw-wert">
        <div className="kennzahlen aw-wert__kennzahl">
          <Kennzahl
            titel={buchungenMoeglich ? 'Wert' : 'Stand'}
            wert={k.betrag}
            schluessel={k.schluessel}
            untertitel={[ziel.wert.anzahl_text, ziel.wert.anteil ? `${ziel.wert.anteil} der Summe` : null].filter(Boolean).join(' · ') || undefined}
            marke={ziel.wert.vorlaeufig ? <span className="pille pille--achtung">vorläufig</span> : undefined}
            onRechenweg={() => setRechenweg((r) => !r)}
          />
        </div>
        {ziel.wert.vorlaeufig && (
          <p data-hinweis-stufe="achtung" className="hw hw--achtung hw--kasten">Vorläufig: Für diesen Zeitraum fehlt noch ein Kontoauszug; der Wert kann sich ändern.</p>
        )}
        {rechenweg && (
          <section aria-label="Rechenweg" className="aw-wert__rechenweg">
            <h3 className="abschnitt-titel">Wie gerechnet?</h3>
            <Rechenweg zeilen={k.rechenweg} ergebnisTitel={k.titel} ergebnis={k.betrag} schluessel={k.schluessel} />
          </section>
        )}
        {buchungenMoeglich && (
          <section aria-label="Buchungen">
            <h3 className="abschnitt-titel">Buchungen</h3>
            {fehler && (
              <p className="hinweis hinweis--fehler" role="alert">
                {fehler}
              </p>
            )}
            {!daten && !fehler && <p className="leise">Lädt …</p>}
            {daten && (
              <>
                <p className="karte__hinweis">Zeile anklicken öffnet die Buchung in Geld › Buchungen.</p>
                {daten.hinweis && <Hinweis>{daten.hinweis}</Hinweis>}
                <div className="schiebekasten">
                  <table className="aw-tabelle aw-buchungen">
                    <thead>
                      <tr>
                        <th scope="col">Datum</th>
                        <th scope="col">Gegenpartei</th>
                        <th scope="col">Kategorie</th>
                        <th scope="col">Konto</th>
                        <th scope="col" className="rechts">
                          Betrag
                        </th>
                      </tr>
                    </thead>
                    <tbody>
                      {daten.zeilen.map((z) => (
                        <tr
                          key={`${z.id}-${z.betrag.cent}`}
                          className="aw-buchungen__zeile"
                          tabIndex={0}
                          data-buchung={z.id}
                          onClick={() => {
                            onSchliessen();
                            springen({ seite: 'geld', reiter: 'buchungen', id: z.id });
                          }}
                          onKeyDown={(e) => {
                            if (e.key === 'Enter') {
                              onSchliessen();
                              springen({ seite: 'geld', reiter: 'buchungen', id: z.id });
                            }
                          }}
                        >
                          <td className="zahl">{z.datum}</td>
                          <td>
                            <span className="fett">{z.name}</span>
                            {z.zweck && <span className="aw-buchungen__zweck">{z.zweck}</span>}
                          </td>
                          <td>
                            <span className={`pille ${z.kategorie.art === 'ohne' ? 'pille--achtung' : 'pille--neutral'}`}>{z.kategorie.text}</span>
                          </td>
                          <td>{z.konto}</td>
                          <td className="rechts zahl">{z.betrag.text}</td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
              </>
            )}
          </section>
        )}
      </div>
    </Dialog>
  );
}
