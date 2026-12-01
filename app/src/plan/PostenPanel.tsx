import { useEffect, useId, useState, type FormEvent, type ReactNode } from 'react';
import { datenGeaendert } from '../ansicht';
import { aufrufen, fehlertext, imProgramm } from '../api';
import { Seitenpanel } from '../teile/Seitenpanel';
import type { Befehle } from '../vertrag';
import type { Monatsblatt, PlanArt, PostenAngaben, PostenEingabe, Rhythmus, Richtung } from '../vertrag/plan';
import { Rueckfrage } from './Rueckfrage';

interface Eigenschaften {
  blatt: Monatsblatt;
  /** null = neuer Planposten */
  postenId: number | null;
  onSchliessen: () => void;
}

type Sorte = 'einnahme' | 'ausgabe' | 'budget' | 'umbuchung';

const SORTEN: { wert: Sorte; text: string }[] = [
  { wert: 'einnahme', text: 'Einnahme' },
  { wert: 'ausgabe', text: 'Feste Ausgabe' },
  { wert: 'budget', text: 'Budget für wechselnde Ausgaben' },
  { wert: 'umbuchung', text: 'Umbuchung zwischen eigenen Konten' },
];

const RHYTHMEN: { wert: Rhythmus; text: string }[] = [
  { wert: 'monatlich', text: 'jeden Monat' },
  { wert: 'vierteljaehrlich', text: 'alle 3 Monate' },
  { wert: 'halbjaehrlich', text: 'alle 6 Monate' },
  { wert: 'jaehrlich', text: 'einmal im Jahr' },
  { wert: 'einmalig', text: 'nur einmal' },
];

function sorteVon(e: PostenEingabe): Sorte {
  if (e.richtung === 'umbuchung') return 'umbuchung';
  if (e.richtung === 'einnahme') return 'einnahme';
  return e.art === 'budget' ? 'budget' : 'ausgabe';
}

function mitSorte(e: PostenEingabe, sorte: Sorte): PostenEingabe {
  const richtung: Richtung = sorte === 'budget' ? 'ausgabe' : sorte;
  const art: PlanArt = sorte === 'budget' ? 'budget' : 'fest';
  return {
    ...e,
    richtung,
    art,
    rhythmus: sorte === 'budget' ? 'monatlich' : e.rhythmus,
    gehalt: sorte === 'einnahme' ? e.gehalt : false,
    gegenkonto_id: sorte === 'umbuchung' ? e.gegenkonto_id : null,
  };
}

/** Beschriftetes Feld: Die Beschriftung gehört über `id` zum Eingabefeld. */
function Feld({ titel, children }: { titel: string; children: (id: string) => ReactNode }) {
  const id = useId();
  return (
    <div className="feld">
      <label htmlFor={id}>{titel}</label>
      {children(id)}
    </div>
  );
}

function nummer(wert: string): number | null {
  return wert === '' ? null : Number(wert);
}

/** Seitenpanel zum Anlegen und Ändern eines Planpostens. Betrag und Daten liest der Kern. */
export function PostenPanel({ blatt, postenId, onSchliessen }: Eigenschaften) {
  const formId = useId();
  const [angaben, setAngaben] = useState<PostenAngaben | null>(null);
  const [eingabe, setEingabe] = useState<PostenEingabe | null>(null);
  const [fehler, setFehler] = useState<string | null>(null);
  const [meldung, setMeldung] = useState<string | null>(null);
  const [verschieben, setVerschieben] = useState('');
  const [loeschen, setLoeschen] = useState(false);
  const [stand, setStand] = useState(0);

  useEffect(() => {
    let aktuell = true;
    if (postenId === null) {
      setAngaben(null);
      setEingabe({
        id: null,
        name: '',
        konto_id: blatt.auswahl.konten[0]?.id ?? 0,
        gegenkonto_id: null,
        kategorie_id: null,
        richtung: 'ausgabe',
        art: 'fest',
        betrag: '',
        rhythmus: 'monatlich',
        faelligkeitstag: 1,
        ab: blatt.erster_tag,
        bis: '',
        gehalt: false,
        person_id: null,
        suchtext: '',
      });
      return;
    }
    aufrufen('plan_posten', { id: postenId, monat: blatt.monat })
      .then((antwort) => {
        if (!aktuell) return;
        setAngaben(antwort);
        setEingabe(antwort.eingabe);
        setFehler(null);
      })
      .catch((grund: unknown) => {
        if (aktuell) setFehler(fehlertext(grund));
      });
    return () => {
      aktuell = false;
    };
    // Die Auswahl im Blatt ändert sich beim Neuladen nicht; neu geladen wird bei anderem Posten, Monat oder nach einer Ausnahme.
  }, [postenId, blatt.monat, stand]);

  const fertig = (text: string | null) => {
    datenGeaendert();
    if (!imProgramm) {
      setMeldung('Vorschau: Hier würde jetzt gespeichert. Es wurde nichts geändert.');
    } else if (text) {
      setMeldung(text);
    }
  };

  const ausfuehren = <K extends keyof Befehle>(
    befehl: K,
    args: Befehle[K]['args'],
    danach: () => void,
  ) => {
    setFehler(null);
    setMeldung(null);
    aufrufen(befehl, args)
      .then(danach)
      .catch((grund: unknown) => setFehler(fehlertext(grund)));
  };

  const speichern = (ereignis: FormEvent) => {
    ereignis.preventDefault();
    if (!eingabe) return;
    ausfuehren('plan_posten_speichern', { posten: eingabe }, () => {
      fertig(null);
      if (imProgramm) onSchliessen();
    });
  };

  const ausnahme = (art: 'entfaellt' | 'verschoben') => {
    if (postenId === null) return;
    ausfuehren(
      'plan_ausnahme_setzen',
      { id: postenId, monat: blatt.monat, art, datum: art === 'verschoben' ? verschieben : null },
      () => {
        fertig(null);
        setStand((n) => n + 1);
      },
    );
  };

  if (!eingabe) {
    return (
      <Seitenpanel titel="Planposten" onSchliessen={onSchliessen} schwebend>
        {fehler && (
          <div className="karte__inhalt">
            <div className="hinweis hinweis--fehler" role="alert">
              {fehler}
            </div>
          </div>
        )}
      </Seitenpanel>
    );
  }

  const sorte = sorteVon(eingabe);
  const setze = (teil: Partial<PostenEingabe>) => setEingabe({ ...eingabe, ...teil });
  const titel = postenId === null ? 'Neuer Planposten' : eingabe.name || 'Planposten';

  const fuss = (
    <>
      {postenId !== null && (
        <button type="button" className="knopf" onClick={() => setLoeschen(true)}>
          Löschen
        </button>
      )}
      <button type="button" className="knopf" onClick={onSchliessen}>
        Abbrechen
      </button>
      <button type="submit" form={formId} className="knopf knopf--haupt">
        Speichern
      </button>
    </>
  );

  return (
    <Seitenpanel titel={titel} untertitel="Planposten" onSchliessen={onSchliessen} fuss={fuss}>
      <form id={formId} className="plan-formular" onSubmit={speichern}>
        <Feld titel="Name">
          {(id) => (
          <>
          <input id={id}
            className="eingabe"
            value={eingabe.name}
            onChange={(e) => setze({ name: e.target.value })}
            required
            data-plan-feld="name"
          />
                  </>
          )}
        </Feld>
        <Feld titel="Art">
          {(id) => (
          <>
          <select id={id}
            className="auswahl"
            value={sorte}
            onChange={(e) => setEingabe(mitSorte(eingabe, e.target.value as Sorte))}
          >
            {SORTEN.map((s) => (
              <option key={s.wert} value={s.wert}>
                {s.text}
              </option>
            ))}
          </select>
                  </>
          )}
        </Feld>
        <div className="plan-formular__paar">
          <Feld titel={sorte === 'umbuchung' ? 'Von Konto' : 'Konto'}>
            {(id) => (
            <>
            <select id={id}
              className="auswahl"
              value={eingabe.konto_id}
              onChange={(e) => setze({ konto_id: Number(e.target.value) })}
            >
              {blatt.auswahl.konten.map((k) => (
                <option key={k.id} value={k.id}>
                  {k.name}
                </option>
              ))}
            </select>
                      </>
            )}
          </Feld>
          {sorte === 'umbuchung' ? (
            <Feld titel="Auf Konto">
              {(id) => (
              <>
              <select id={id}
                className="auswahl"
                value={eingabe.gegenkonto_id ?? ''}
                onChange={(e) => setze({ gegenkonto_id: nummer(e.target.value) })}
              >
                <option value="">bitte wählen</option>
                {blatt.auswahl.konten
                  .filter((k) => k.id !== eingabe.konto_id)
                  .map((k) => (
                    <option key={k.id} value={k.id}>
                      {k.name}
                    </option>
                  ))}
              </select>
                          </>
              )}
            </Feld>
          ) : (
            <Feld titel="Kategorie">
              {(id) => (
              <>
              <select id={id}
                className="auswahl"
                value={eingabe.kategorie_id ?? ''}
                onChange={(e) => setze({ kategorie_id: nummer(e.target.value) })}
              >
                <option value="">{sorte === 'budget' ? 'bitte wählen' : 'keine'}</option>
                {blatt.auswahl.kategorien.map((k) => (
                  <option key={k.id} value={k.id}>
                    {k.name}
                  </option>
                ))}
              </select>
                          </>
              )}
            </Feld>
          )}
        </div>
        <div className="plan-formular__paar">
          <Feld titel={sorte === 'budget' ? 'Betrag je Monat in €' : 'Betrag in €'}>
            {(id) => (
            <>
            <input id={id}
              className="eingabe zahl"
              inputMode="decimal"
              value={eingabe.betrag}
              placeholder="0,00"
              onChange={(e) => setze({ betrag: e.target.value })}
              required
            />
                      </>
            )}
          </Feld>
          {sorte !== 'budget' && (
            <Feld titel="Wie oft">
              {(id) => (
              <>
              <select id={id}
                className="auswahl"
                value={eingabe.rhythmus}
                onChange={(e) => setze({ rhythmus: e.target.value as Rhythmus })}
              >
                {RHYTHMEN.map((r) => (
                  <option key={r.wert} value={r.wert}>
                    {r.text}
                  </option>
                ))}
              </select>
                          </>
              )}
            </Feld>
          )}
        </div>
        {sorte === 'budget' && (
          <span className="plan-formular__hilfe">
            Ein Budget zählt alle Ausgaben seiner Kategorie auf diesem Konto. In der Vorschau wird der Rest
            gleichmäßig auf die übrigen Tage des Monats verteilt.
          </span>
        )}
        <div className="plan-formular__paar">
          <Feld titel={eingabe.rhythmus === 'einmalig' ? 'Am (Datum)' : 'Gilt ab (Datum)'}>
            {(id) => (
            <>
            <input id={id}
              className="eingabe"
              value={eingabe.ab}
              placeholder="TT.MM.JJJJ"
              onChange={(e) => setze({ ab: e.target.value })}
              required
            />
                      </>
            )}
          </Feld>
          {eingabe.rhythmus !== 'einmalig' && (
            <Feld titel="Gilt bis (leer = ohne Ende)">
              {(id) => (
              <>
              <input id={id}
                className="eingabe"
                value={eingabe.bis}
                placeholder="TT.MM.JJJJ"
                onChange={(e) => setze({ bis: e.target.value })}
              />
                          </>
              )}
            </Feld>
          )}
        </div>
        {sorte !== 'budget' && eingabe.rhythmus !== 'einmalig' && (
          <Feld titel="Fällig am Tag des Monats">
            {(id) => (
            <>
            <input id={id}
              className="eingabe"
              type="number"
              min={1}
              max={31}
              value={eingabe.faelligkeitstag}
              onChange={(e) => setze({ faelligkeitstag: Number(e.target.value) })}
              required
            />
            <span className="plan-formular__hilfe">31 heißt: immer der letzte Tag des Monats.</span>
                      </>
            )}
          </Feld>
        )}
        {sorte !== 'budget' && (
          <Feld titel="Erkennen an (Teil von Empfänger oder Verwendungszweck)">
            {(id) => (
            <>
            <input id={id} className="eingabe" value={eingabe.suchtext} onChange={(e) => setze({ suchtext: e.target.value })} />
            <span className="plan-formular__hilfe">
              Leer heißt: Eine Buchung passt, wenn Konto, Betrag (±10 %) und Datum (±7 Tage) stimmen.
            </span>
                      </>
            )}
          </Feld>
        )}
        {sorte === 'einnahme' && (
          <>
            <label className="plan-haken">
              <input type="checkbox" checked={eingabe.gehalt} onChange={(e) => setze({ gehalt: e.target.checked })} />
              Das ist ein Gehalt
            </label>
            {eingabe.gehalt && (
              <Feld titel="Gehalt von">
                {(id) => (
                <>
                <select id={id}
                  className="auswahl"
                  value={eingabe.person_id ?? ''}
                  onChange={(e) => setze({ person_id: nummer(e.target.value) })}
                >
                  <option value="">keine Angabe</option>
                  {blatt.auswahl.personen.map((p) => (
                    <option key={p.id} value={p.id}>
                      {p.name}
                    </option>
                  ))}
                </select>
                <span className="plan-formular__hilfe">
                  Erwartete Gehälter zählen in der Vorschau „mit Sicherheit“ nur anteilig.
                </span>
                              </>
                )}
              </Feld>
            )}
          </>
        )}

        {fehler && (
          <div className="hinweis hinweis--fehler" role="alert">
            {fehler}
          </div>
        )}
        {meldung && (
          <div className="hinweis hinweis--info" role="status">
            {meldung}
          </div>
        )}
      </form>

      {angaben && angaben.aenderungen.length > 0 && (
        <section className="plan-abschnitt" aria-label="Betragsänderungen">
          <h3>Betragsänderungen</h3>
          <ul>
            {angaben.aenderungen.map((satz) => (
              <li key={satz}>{satz}</li>
            ))}
          </ul>
        </section>
      )}

      {angaben && postenId !== null && angaben.termin_im_monat && (
        <section className="plan-abschnitt" aria-label={`Nur im ${angaben.monat_titel}`}>
          <h3>Nur im {angaben.monat_titel}</h3>
          {angaben.ausnahme ? (
            <>
              <span>{angaben.ausnahme}</span>
              <div className="reihe">
                <button
                  type="button"
                  className="knopf knopf--klein"
                  onClick={() =>
                    ausfuehren('plan_ausnahme_entfernen', { id: postenId, monat: blatt.monat }, () => {
                      fertig(null);
                      setStand((n) => n + 1);
                    })
                  }
                >
                  Ausnahme aufheben
                </button>
                {angaben.ausnahme_uebernehmbar && (
                  <button
                    type="button"
                    className="knopf knopf--klein"
                    onClick={() =>
                      ausfuehren('plan_ausnahme_uebernehmen', { id: postenId, monat: blatt.monat }, () => {
                        fertig(null);
                        setStand((n) => n + 1);
                      })
                    }
                  >
                    Ab jetzt immer so
                  </button>
                )}
              </div>
            </>
          ) : (
            <span className="plan-formular__hilfe">
              Eine Ausnahme gilt nur für diesen Monat. Die Folgemonate bleiben, wie sie sind.
            </span>
          )}
          <div className="reihe">
            <button type="button" className="knopf knopf--klein" onClick={() => ausnahme('entfaellt')}>
              Entfällt in diesem Monat
            </button>
          </div>
          <div className="reihe">
            <label className="nur-vorlesen" htmlFor="plan-verschieben">
              Verschieben auf (Datum)
            </label>
            <input
              id="plan-verschieben"
              className="eingabe reihe__dehnen"
              style={{ height: 30, fontSize: 13, minWidth: 120 }}
              placeholder="TT.MM.JJJJ"
              value={verschieben}
              onChange={(e) => setVerschieben(e.target.value)}
            />
            <button type="button" className="knopf knopf--klein" onClick={() => ausnahme('verschoben')}>
              Auf dieses Datum verschieben
            </button>
          </div>
        </section>
      )}

      {loeschen && postenId !== null && (
        <Rueckfrage
          titel={`„${eingabe.name}“ löschen?`}
          text="Der Planposten verschwindet aus allen Monaten. Die Buchungen selbst bleiben erhalten."
          ja="Löschen"
          onNein={() => setLoeschen(false)}
          onJa={() => {
            setLoeschen(false);
            ausfuehren('plan_posten_loeschen', { id: postenId }, () => {
              fertig(null);
              if (imProgramm) onSchliessen();
            });
          }}
        />
      )}
    </Seitenpanel>
  );
}
