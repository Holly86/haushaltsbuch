// AP3 · System › Kategorien und Regeln (V6: Abschnitte, Automatik-Einstellungen im Dialog).
import { useCallback, useState } from 'react';
import { datenGeaendert, useAnsicht } from '../ansicht';
import { aufrufen, fehlertext } from '../api';
import '../buchungen/buchungen.css';
import { Angabe, FormDialog } from '../einstellungen/FormDialog';
import '../einstellungen/einstellungen.css';
import { Abschnitt } from '../teile/Abschnitt';
import { Hilfe } from '../teile/Hilfe';
import { KategoriePanel } from '../buchungen/KategoriePanel';
import { RegelPanel } from '../buchungen/RegelPanel';
import type { Aenderung, KategorienAnsicht } from '../vertrag/buchungen';

/** Hat dieser Teil schon Inhalt? Erst auf true setzen, wenn er fertig ist. */
export const VERFUEGBAR = true;

type Panel =
  | { art: 'kategorie'; id: number }
  | { art: 'neue_kategorie' }
  | { art: 'regel'; id: number }
  | { art: 'neue_regel' }
  | null;

export function KategorienUndRegeln() {
  const { daten, fehler, setzen } = useAnsicht('kategorien_ansicht');
  const [panel, setPanel] = useState<Panel>(null);
  const [meldung, setMeldung] = useState<string | null>(null);

  const schliessen = useCallback(() => setPanel(null), []);

  /** Nach einer Änderung im Panel: neue Ansicht übernehmen, alle Ansichten neu laden. */
  const geaendert = useCallback(
    (antwort: Aenderung<KategorienAnsicht>, schliessen = false) => {
      setzen(antwort.daten);
      setMeldung(antwort.meldung);
      datenGeaendert();
      if (schliessen) setPanel(null);
    },
    [setzen],
  );

  const kategorie = panel?.art === 'kategorie' ? (daten?.kategorien.find((k) => k.id === panel.id) ?? null) : null;
  const regel = panel?.art === 'regel' ? (daten?.regeln.find((r) => r.id === panel.id) ?? null) : null;

  return (
    <>
      {fehler && (
        <div className="hinweis hinweis--fehler" role="alert">
          {fehler}
        </div>
      )}
      {daten && (
        <>
          <div className="sy-kopfzeile">
            <p className="klein leise">
              Regeln ordnen neue Buchungen automatisch zu.{' '}
              <Hilfe titel="Wie Regeln wirken">{daten.erklaerung}</Hilfe>
            </p>
            <button type="button" className="knopf knopf--dunkel" onClick={() => setPanel({ art: 'neue_regel' })}>
              + Regel anlegen
            </button>
          </div>
          {meldung && (
            <div className="hinweis hinweis--gut" role="status" data-meldung="gut">
              {meldung}
            </div>
          )}

          <div className="spalten">
            <div className="spalten__breit">
              <Abschnitt
                titel="Kategorien"
                merken="kategorien.kategorien"
                offen
                kurz="Hauptkategorien mit ihren Unterkategorien"
                aktionen={
                  <button
                    type="button"
                    className="knopf knopf--klein"
                    onClick={() => setPanel({ art: 'neue_kategorie' })}
                  >
                    + Kategorie
                  </button>
                }
                merkmale={{ 'aria-label': 'Kategorien' }}
              >
                <p className="karte__inhalt karte__hinweis sy-zeilenhinweis">Zeile anklicken öffnet die Kategorie.</p>
                <div>
                  {daten.kategorien.map((k) => (
                    <button
                      key={k.id}
                      type="button"
                      className={`bu-kat-zeile sy-kat${k.aktiv ? '' : ' bu-ausgeblendet'}`}
                      data-kategorie-zeile={k.id}
                      aria-expanded={panel?.art === 'kategorie' && panel.id === k.id}
                      aria-haspopup="dialog"
                      onClick={() => setPanel({ art: 'kategorie', id: k.id })}
                    >
                      <span className="sy-kat__text">
                        <span className="bu-kat-zeile__name">{k.name}</span>
                        {!k.aktiv && <span className="leise"> · ausgeblendet</span>}
                        {k.unter.length > 0 && (
                          <span className="sy-kat__unter">
                            {k.unter.map((u) => u.name + (u.aktiv ? '' : ' (ausgeblendet)')).join(' · ')}
                          </span>
                        )}
                      </span>
                      <span className="reihe sy-kat__rechts">
                        <span className="leise klein">{k.buchungen_text}</span>
                        <span className={`pille ${k.richtung_text === 'Einnahme' ? 'pille--gut' : 'pille--neutral'}`}>
                          {k.richtung_text}
                        </span>
                      </span>
                    </button>
                  ))}
                </div>
              </Abschnitt>
            </div>

            <div className="spalten__schmal sy-stapel">
              <Abschnitt
                titel="Regeln"
                merken="kategorien.regeln"
                offen
                kurz="Wenn Text, Gegenpartei oder IBAN passt, dann diese Kategorie"
                merkmale={{ 'aria-label': 'Regeln' }}
              >
                {daten.regeln.length === 0 && (
                  <p className="karte__leer">
                    Noch keine Regeln. Beim Ändern einer Kategorie entsteht mit „künftig immer so“ eine.
                  </p>
                )}
                <div>
                  {daten.regeln.map((r) => (
                    <button
                      key={r.id}
                      type="button"
                      className="bu-regel-zeile sy-regel"
                      data-regel-zeile={r.id}
                      aria-expanded={panel?.art === 'regel' && panel.id === r.id}
                      aria-haspopup="dialog"
                      onClick={() => setPanel({ art: 'regel', id: r.id })}
                    >
                      <span className="bu-regel-zeile__wenn">
                        {r.art_text} „{r.muster}“
                      </span>
                      <span className="bu-regel-zeile__dann">
                        → {r.kategorie} · {r.treffer_text}
                        {r.vorrang !== 0 ? ` · Vorrang ${r.vorrang}` : ''}
                      </span>
                    </button>
                  ))}
                </div>
              </Abschnitt>

              <Automatik ansicht={daten} />
            </div>
          </div>

          {(panel?.art === 'neue_kategorie' || kategorie) && (
            <KategoriePanel
              key={kategorie?.id ?? 'neu'}
              kategorie={kategorie}
              onSchliessen={schliessen}
              onGeaendert={geaendert}
            />
          )}
          {(panel?.art === 'neue_regel' || regel) && (
            <RegelPanel
              key={regel?.id ?? 'neu'}
              regel={regel}
              ansicht={daten}
              onSchliessen={schliessen}
              onGeaendert={geaendert}
            />
          )}
        </>
      )}
    </>
  );
}

/** Einstellungen dieses Bereichs (Regelvorschlag ab, Tage für Umbuchungen); Ändern im Dialog. */
function Automatik({ ansicht }: { ansicht: KategorienAnsicht }) {
  const [offen, setOffen] = useState<string | null>(null);
  const [wert, setWert] = useState('');
  const [fehler, setFehler] = useState<string | null>(null);
  const [gespeichert, setGespeichert] = useState<string | null>(null);
  const e = ansicht.einstellungen.find((x) => x.schluessel === offen) ?? null;

  const speichern = async (schluessel: string) => {
    setFehler(null);
    setGespeichert(null);
    try {
      await aufrufen('einstellung_setzen', { schluessel, wert: wert.trim() });
      setGespeichert(schluessel);
      setOffen(null);
      datenGeaendert();
    } catch (grund) {
      setFehler(fehlertext(grund));
    }
  };

  return (
    <Abschnitt
      titel="Automatik"
      merken="kategorien.automatik"
      kurz={ansicht.einstellungen.map((x) => `${x.titel}: ${x.wert}`).join(' · ')}
      merkmale={{ 'aria-label': 'Automatik' }}
    >
      {ansicht.einstellungen.map((x) => (
        <Angabe
          key={x.schluessel}
          name={
            <>
              {x.titel}{' '}
              <Hilfe titel={x.titel}>
                {x.hinweis} Standard: {x.standard}.
              </Hilfe>
            </>
          }
          knopf={
            <button
              type="button"
              className="knopf"
              onClick={() => {
                setFehler(null);
                setWert(x.wert);
                setOffen(x.schluessel);
              }}
            >
              Ändern<span className="nur-vorlesen"> {x.titel}</span>
            </button>
          }
          merkmale={{ 'data-kategorien-einstellung': x.schluessel }}
        >
          <strong className="zahl">{x.wert}</strong>
          {gespeichert === x.schluessel && <span className="angabe__notiz">Gespeichert</span>}
        </Angabe>
      ))}
      {e && (
        <FormDialog
          titel={e.titel}
          onSchliessen={() => setOffen(null)}
          onSpeichern={() => void speichern(e.schluessel)}
          fehler={fehler}
        >
          <p className="es-panel__hinweis">
            {e.hinweis} Standard: {e.standard}.
          </p>
          <label className="feld">
            {e.titel}
            <input
              className="eingabe zahl"
              inputMode="numeric"
              value={wert}
              onChange={(ereignis) => setWert(ereignis.target.value)}
            />
          </label>
        </FormDialog>
      )}
    </Abschnitt>
  );
}
