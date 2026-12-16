// T1 · Einstellungen › Haushalt: Name des Haushalts, Personen (anlegen, umbenennen, entfernen nur
// ohne Bezüge) und Bundesland für die Feiertage. Alle Texte und Prüfungen kommen aus dem Kern.
// Schritt 10 · A: dazu die Haushaltsgröße (für den Vergleich mit Durchschnittshaushalten), die
// Module zum Ein- und Ausblenden und „Hinweise und Erklärungen“ (Modus, Ausgeblendetes wieder zeigen).
import { useCallback, useEffect, useState } from 'react';
import { aufrufen, fehlertext } from '../api';
import { datenGeaendert, useAnsicht } from '../ansicht';
import '../aufgaben/aufgaben.css';
import { Rueckfrage } from '../aufgaben/Rueckfrage';
import { Abschnitt } from '../teile/Abschnitt';
import { Hilfe } from '../teile/Hilfe';
import { Seitenpanel } from '../teile/Seitenpanel';
import type { EinstellungZeile, PersonZeile } from '../vertrag/einstellungen';
import './einstellungen.css';

type Meldung = { art: 'gut' | 'fehler'; text: string } | null;

const NUR_ANSEHEN = 'Nur zum Ansehen geöffnet – hier lässt sich nichts ändern.';

function MeldungZeigen({ meldung }: { meldung: Meldung }) {
  return (
    <div role="status" aria-live="polite">
      {meldung && (
        <div
          className={`hinweis hinweis--${meldung.art}`}
          role={meldung.art === 'fehler' ? 'alert' : undefined}
          data-meldung={meldung.art}
        >
          {meldung.text}
        </div>
      )}
    </div>
  );
}

interface Eigenschaften {
  /** Der Name des Haushalts steht auch in der Seitenleiste: danach den Zustand neu holen. */
  onGeaendert: () => void;
}

export function Haushalt({ onGeaendert }: Eigenschaften) {
  const { daten, fehler } = useAnsicht('haushalt_ansicht');
  const [gewaehlt, setGewaehlt] = useState<number | 'neu' | null>(null);
  const [name, setName] = useState<string | null>(null);
  const [nameMeldung, setNameMeldung] = useState<Meldung>(null);
  const [landMeldung, setLandMeldung] = useState<Meldung>(null);
  const [personMeldung, setPersonMeldung] = useState<Meldung>(null);
  const [modulMeldung, setModulMeldung] = useState<Meldung>(null);
  const [hinweisMeldung, setHinweisMeldung] = useState<Meldung>(null);
  const [beschaeftigt, setBeschaeftigt] = useState(false);

  const nurLesen = daten?.nur_lesen ?? false;
  const person = typeof gewaehlt === 'number' ? (daten?.personen.find((p) => p.id === gewaehlt) ?? null) : null;

  const schliessen = useCallback(() => {
    setGewaehlt((bisher) => {
      requestAnimationFrame(() =>
        document
          .querySelector<HTMLElement>(bisher === 'neu' ? '[data-person-neu]' : `[data-person="${bisher ?? ''}"]`)
          ?.focus(),
      );
      return null;
    });
  }, []);

  const personFertig = (text: string) => {
    setPersonMeldung({ art: 'gut', text });
    setGewaehlt(null);
    requestAnimationFrame(() => document.querySelector<HTMLElement>('[data-person-neu]')?.focus());
  };

  const ausfuehren = (aufruf: () => Promise<string>, melden: (m: Meldung) => void, nachher?: () => void) => {
    setBeschaeftigt(true);
    melden(null);
    aufruf()
      .then((text) => {
        melden({ art: 'gut', text });
        nachher?.();
        datenGeaendert();
      })
      .catch((grund: unknown) => melden({ art: 'fehler', text: fehlertext(grund) }))
      .finally(() => setBeschaeftigt(false));
  };

  return (
    <>
      {fehler && (
        <div className="hinweis hinweis--fehler" role="alert">
          {fehler}
        </div>
      )}
      {daten && (
        <div className="spalten">
          <div className="spalten__breit">
            <section className="karte" aria-labelledby="es-haushalt">
              <div className="karte__kopf">
                <h2 id="es-haushalt" className="karte__titel">
                  Haushalt
                </h2>
              </div>
              <form
                className="karte__inhalt es-reihe"
                noValidate
                onSubmit={(ereignis) => {
                  ereignis.preventDefault();
                  ausfuehren(
                    () => aufrufen('haushalt_name_setzen', { name: name ?? daten.name }),
                    setNameMeldung,
                    () => {
                      setName(null);
                      onGeaendert();
                    },
                  );
                }}
              >
                <label className="feld es-reihe__feld" htmlFor="es-haushaltsname">
                  Name des Haushalts
                  <input
                    id="es-haushaltsname"
                    className="eingabe"
                    autoComplete="off"
                    value={name ?? daten.name}
                    disabled={nurLesen || beschaeftigt}
                    onChange={(ereignis) => setName(ereignis.target.value)}
                  />
                </label>
                <button type="submit" className="knopf" disabled={nurLesen || beschaeftigt || name === null}>
                  Namen speichern
                </button>
              </form>
              {nameMeldung && (
                <div className="karte__inhalt es-ohne-oben">
                  <MeldungZeigen meldung={nameMeldung} />
                </div>
              )}
            </section>

            <section className="karte" aria-labelledby="es-personen">
              <div className="karte__kopf">
                <h2 id="es-personen" className="karte__titel">
                  Personen{' '}
                  <Hilfe titel="Personen">
                    Personen besitzen Konten, Betriebe und Steuermappen. Konten ohne Person gehören allen gemeinsam.
                  </Hilfe>
                </h2>
                <button
                  type="button"
                  className="knopf"
                  data-person-neu
                  aria-expanded={gewaehlt === 'neu'}
                  disabled={nurLesen}
                  onClick={() => {
                    setPersonMeldung(null);
                    setGewaehlt('neu');
                  }}
                >
                  Person hinzufügen
                </button>
              </div>
              <div className="es-liste">
                {daten.personen.length === 0 && <p className="karte__leer">Noch keine Personen angelegt.</p>}
                {daten.personen.map((p) => (
                  <button
                    key={p.id}
                    type="button"
                    className="es-zeile"
                    data-person={p.id}
                    aria-expanded={p.id === gewaehlt}
                    onClick={() => {
                      setPersonMeldung(null);
                      setGewaehlt(p.id);
                    }}
                  >
                    <span>
                      <span className="es-zeile__titel">{p.name}</span>
                      <span className="es-zeile__unter">{p.bezuege_text}</span>
                    </span>
                  </button>
                ))}
              </div>
              {personMeldung && (
                <div className="karte__inhalt es-ohne-oben">
                  <MeldungZeigen meldung={personMeldung} />
                </div>
              )}
              {/* Schritt 10 · A: Haushaltsgröße – auch Kinder zählen, deshalb eine eigene Angabe. */}
              <div className="karte__inhalt es-panel es-wahl">
                <WahlFeld
                  id="es-haushaltsgroesse"
                  zeile={daten.haushaltsgroesse}
                  gesperrt={nurLesen || beschaeftigt}
                  onWahl={(wert) =>
                    ausfuehren(
                      () => aufrufen('einstellung_eingeben', { schluessel: daten.haushaltsgroesse.schluessel, eingabe: wert }),
                      setPersonMeldung,
                    )
                  }
                />
              </div>
            </section>

            <section className="karte" aria-labelledby="es-bundesland">
              <div className="karte__kopf">
                <h2 id="es-bundesland" className="karte__titel">
                  Bundesland{' '}
                  <Hilfe titel={daten.bundesland.titel}>
                    {daten.bundesland.hinweis} Standard: {daten.bundesland.standard_text}.
                  </Hilfe>
                </h2>
                {daten.bundesland.geaendert && <span className="pille pille--info">geändert</span>}
              </div>
              <div className="karte__inhalt es-panel">
                <label className="feld" htmlFor="es-land">
                  {daten.bundesland.titel}
                  <select
                    id="es-land"
                    className="eingabe"
                    value={daten.bundesland.eingabe.wert}
                    disabled={nurLesen || beschaeftigt}
                    onChange={(ereignis) =>
                      ausfuehren(
                        () =>
                          aufrufen('einstellung_eingeben', {
                            schluessel: daten.bundesland.schluessel,
                            eingabe: ereignis.target.value,
                          }),
                        setLandMeldung,
                      )
                    }
                  >
                    {daten.bundesland.eingabe.wahl.map((p) => (
                      <option key={p.wert} value={p.wert}>
                        {p.text}
                      </option>
                    ))}
                  </select>
                </label>
                <MeldungZeigen meldung={landMeldung} />
              </div>
            </section>

            {/* Schritt 10 · A: Module ein- und ausblenden. Liste, Texte und Wirkung kommen aus dem Kern. */}
            <Abschnitt
              titel="Module"
              merken="haushalt.module"
              sprungKennung="module"
              offen
              status={<span className={`pille ${daten.module.aus.length > 0 ? 'pille--info' : 'pille--neutral'}`}>{daten.module.kurz}</span>}
              merkmale={{ 'data-module': '', 'aria-label': 'Module' }}
            >
              <p className="karte__inhalt karte__hinweis es-modul-hinweis">
                Ausgeblendetes verschwindet aus Menü, „+ Neu“ und „Zu erledigen“.{' '}
                <Hilfe titel="Module ausblenden">
                  Nicht jeder Haushalt braucht alles. Ein ausgeblendetes Modul fehlt in der Seitenleiste, im Dialog „+ Neu“ und in
                  „Zu erledigen“ (auch im Zähler und bei „Offene Fristen“). Die Daten bleiben erhalten; nach dem Einblenden ist alles
                  wieder da, auch die offenen Punkte.
                </Hilfe>
              </p>
              <ul className="es-module">
                {daten.module.zeilen.map((m) => (
                  <li key={m.kennung} className="es-modul" data-modul={m.kennung}>
                    <label className="es-modul__zeile">
                      <input
                        type="checkbox"
                        role="switch"
                        className="es-modul__schalter"
                        checked={m.an}
                        disabled={nurLesen || beschaeftigt}
                        onChange={(ereignis) =>
                          ausfuehren(() => aufrufen('modul_setzen', { kennung: m.kennung, an: ereignis.target.checked }), setModulMeldung)
                        }
                      />
                      <span className="es-modul__text">
                        <span className="es-zeile__titel">{m.titel}</span>
                        <span className="es-zeile__unter">{m.text}</span>
                      </span>
                      <span className={`pille ${m.an ? 'pille--neutral' : 'pille--info'}`}>{m.zustand}</span>
                    </label>
                  </li>
                ))}
              </ul>
              {modulMeldung && (
                <div className="karte__inhalt es-ohne-oben">
                  <MeldungZeigen meldung={modulMeldung} />
                </div>
              )}
            </Abschnitt>

            {/* Schritt 10 · A: Hinweise – Modus für alle Seiten und was mit „Verstanden“ ausgeblendet ist. */}
            <Abschnitt
              titel="Hinweise und Erklärungen"
              merken="haushalt.hinweise"
              sprungKennung="hinweise"
              status={<span className="pille pille--neutral">{daten.hinweise.ausgeblendet_text}</span>}
              kurz={daten.erklaerungen.wert_text}
              merkmale={{ 'data-hinweise-einstellung': '', 'aria-label': 'Hinweise und Erklärungen' }}
            >
              <div className="karte__inhalt es-panel es-wahl">
                <WahlFeld
                  id="es-erklaerungen"
                  zeile={daten.erklaerungen}
                  gesperrt={nurLesen || beschaeftigt}
                  onWahl={(wert) =>
                    ausfuehren(
                      () => aufrufen('einstellung_eingeben', { schluessel: daten.erklaerungen.schluessel, eingabe: wert }),
                      setHinweisMeldung,
                    )
                  }
                />
              </div>
              {daten.hinweise.ausgeblendet.length > 0 && (
                <ul className="es-liste es-ausgeblendet" aria-label="Ausgeblendete Hinweise">
                  {daten.hinweise.ausgeblendet.map((a) => (
                    <li key={a.schluessel} className="es-zeile es-zeile--fest" data-ausgeblendet={a.schluessel}>
                      <span>
                        <span className="es-zeile__titel">{a.text}</span>
                        <span className="es-zeile__unter">{a.seit}</span>
                      </span>
                      <button
                        type="button"
                        className="knopf knopf--klein"
                        disabled={nurLesen || beschaeftigt}
                        onClick={() => ausfuehren(() => aufrufen('hinweis_wieder_zeigen', { kennung: a.schluessel }), setHinweisMeldung)}
                      >
                        Wieder zeigen
                      </button>
                    </li>
                  ))}
                </ul>
              )}
              <div className="karte__inhalt formular__knoepfe formular__knoepfe--links">
                <button
                  type="button"
                  className="knopf"
                  disabled={nurLesen || beschaeftigt || daten.hinweise.ausgeblendet.length === 0}
                  onClick={() => ausfuehren(() => aufrufen('hinweise_zuruecksetzen'), setHinweisMeldung)}
                  data-hinweise-zuruecksetzen
                >
                  Ausgeblendete Hinweise wieder zeigen
                </button>
              </div>
              {hinweisMeldung && (
                <div className="karte__inhalt es-ohne-oben">
                  <MeldungZeigen meldung={hinweisMeldung} />
                </div>
              )}
            </Abschnitt>
            {nurLesen && <p className="klein leise">{NUR_ANSEHEN}</p>}
          </div>

          {gewaehlt === 'neu' && (
            <Seitenpanel titel="Neue Person" onSchliessen={schliessen}>
              <PersonPanel key="neu" person={null} nurLesen={nurLesen} onFertig={personFertig} />
            </Seitenpanel>
          )}
          {person && (
            <Seitenpanel titel={person.name} onSchliessen={schliessen}>
              <PersonPanel key={person.id} person={person} nurLesen={nurLesen} onFertig={personFertig} />
            </Seitenpanel>
          )}
        </div>
      )}
    </>
  );
}

/** Schritt 10 · A: Eine Einstellung mit fester Auswahl als Feld; die Erklärung steht hinter „?“. */
function WahlFeld({ id, zeile, gesperrt, onWahl }: { id: string; zeile: EinstellungZeile; gesperrt: boolean; onWahl: (wert: string) => void }) {
  return (
    <div className="feld">
      <span className="es-wahl__titel">
        <label htmlFor={id}>{zeile.titel}</label>{' '}
        <Hilfe titel={zeile.titel}>
          {zeile.hinweis} Standard: {zeile.standard_text}.
        </Hilfe>
        {zeile.geaendert && <span className="pille pille--info">geändert</span>}
      </span>
      <select id={id} className="eingabe" value={zeile.eingabe.wert} disabled={gesperrt} data-einstellung={zeile.schluessel} onChange={(e) => onWahl(e.target.value)}>
        {zeile.eingabe.wahl.map((p) => (
          <option key={p.wert} value={p.wert}>
            {p.text}
          </option>
        ))}
      </select>
    </div>
  );
}

interface PanelEigenschaften {
  person: PersonZeile | null;
  nurLesen: boolean;
  /** Nach dem Anlegen oder Entfernen schließt das Panel; die Meldung steht dann unter der Liste. */
  onFertig?: (text: string) => void;
}

function PersonPanel({ person, nurLesen, onFertig }: PanelEigenschaften) {
  const [name, setName] = useState(person?.name ?? '');
  const [meldung, setMeldung] = useState<Meldung>(null);
  const [frage, setFrage] = useState(false);
  const [beschaeftigt, setBeschaeftigt] = useState(false);

  useEffect(() => {
    if (person) setName(person.name);
  }, [person]);

  const ausfuehren = (aufruf: () => Promise<string>, nachher?: (text: string) => void) => {
    setBeschaeftigt(true);
    setMeldung(null);
    aufruf()
      .then((text) => {
        if (nachher) nachher(text);
        else setMeldung({ art: 'gut', text });
        datenGeaendert();
      })
      .catch((grund: unknown) => setMeldung({ art: 'fehler', text: fehlertext(grund) }))
      .finally(() => setBeschaeftigt(false));
  };

  return (
    <>
      <form
        className="karte__inhalt es-panel"
        noValidate
        onSubmit={(ereignis) => {
          ereignis.preventDefault();
          if (person) {
            ausfuehren(() => aufrufen('haushalt_person_umbenennen', { id: person.id, name }));
          } else {
            ausfuehren(() => aufrufen('haushalt_person_anlegen', { name }), onFertig);
          }
        }}
      >
        <label className="feld" htmlFor="es-person-name">
          Name
          <input
            id="es-person-name"
            className="eingabe"
            autoComplete="off"
            value={name}
            disabled={nurLesen || beschaeftigt}
            onChange={(ereignis) => setName(ereignis.target.value)}
          />
        </label>
        <MeldungZeigen meldung={meldung} />
        <div className="formular__knoepfe formular__knoepfe--links">
          <button type="submit" className="knopf knopf--haupt" disabled={nurLesen || beschaeftigt}>
            {person ? 'Umbenennen' : 'Hinzufügen'}
          </button>
        </div>
      </form>

      {person && (
        <div className="karte__inhalt es-panel es-panel--verwalten">
          <h3 className="es-panel__titel">Zugeordnet</h3>
          <p className="klein" data-bezuege>
            {person.bezuege_text}
          </p>
          {person.entfernbar ? (
            <div className="formular__knoepfe formular__knoepfe--links">
              <button type="button" className="knopf" disabled={nurLesen || beschaeftigt} onClick={() => setFrage(true)}>
                Person entfernen
              </button>
            </div>
          ) : (
            <p className="klein leise" data-warum-nicht>
              {person.entfernen_hinweis}
            </p>
          )}
        </div>
      )}

      {frage && person && (
        <Rueckfrage
          titel={`${person.name} entfernen?`}
          text={person.entfernen_hinweis}
          ja="Entfernen"
          onAbbrechen={() => setFrage(false)}
          onJa={() => {
            setFrage(false);
            ausfuehren(() => aufrufen('haushalt_person_entfernen', { id: person.id }), onFertig);
          }}
        />
      )}
    </>
  );
}
