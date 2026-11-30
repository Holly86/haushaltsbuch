import { useId, useState, type FormEvent } from 'react';
import { datenGeaendert } from '../ansicht';
import { aufrufen, fehlertext, imProgramm } from '../api';
import { Rechenweg } from '../teile/Rechenweg';
import type { LeistenEingabe, LeistenErgebnis, LeistenVariante, Wahl } from '../vertrag/plan';
import { Rueckfrage } from './Rueckfrage';

interface Eigenschaften {
  vorbelegung: LeistenEingabe;
  konten: Wahl[];
}

/** Auswahl „einmalig oder in Raten“. Die Zahl ist die Anzahl der Monatsraten. */
const RATEN = [
  { wert: 0, text: 'einmalig' },
  { wert: 3, text: 'oder in 3 Raten' },
  { wert: 6, text: 'oder in 6 Raten' },
  { wert: 12, text: 'oder in 12 Raten' },
  { wert: 24, text: 'oder in 24 Raten' },
  { wert: 36, text: 'oder in 36 Raten' },
];

/**
 * „Leisten wir uns das?“: Der Kern prüft eine Anschaffung gegen die Vorschau und antwortet mit einer Ampel
 * je Variante (einmalig, frühester tragbarer Tag, Raten). Übernommen wird nur ausdrücklich.
 */
export function Leisten({ vorbelegung, konten }: Eigenschaften) {
  const [eingabe, setEingabe] = useState<LeistenEingabe>(vorbelegung);
  const [ergebnis, setErgebnis] = useState<LeistenErgebnis | null>(null);
  const [geprueft, setGeprueft] = useState<LeistenEingabe | null>(null);
  const [offen, setOffen] = useState<string | null>(null);
  const [frage, setFrage] = useState<LeistenVariante | null>(null);
  const [fehler, setFehler] = useState<string | null>(null);
  const [meldung, setMeldung] = useState<string | null>(null);
  const feld = useId();

  const setze = (teil: Partial<LeistenEingabe>) => setEingabe({ ...eingabe, ...teil });

  const pruefen = (ereignis: FormEvent) => {
    ereignis.preventDefault();
    setFehler(null);
    setMeldung(null);
    aufrufen('plan_leisten', { eingabe })
      .then((antwort) => {
        setErgebnis(antwort);
        setGeprueft(eingabe);
        setOffen(null);
        if (!imProgramm) {
          setMeldung('Vorschau: Gezeigt wird das gerechnete Beispiel. Eigene Angaben rechnet nur das Programm.');
        }
      })
      .catch((grund: unknown) => {
        setErgebnis(null);
        setFehler(fehlertext(grund));
      });
  };

  const uebernehmen = (variante: LeistenVariante) => {
    if (!geprueft) return;
    setFrage(null);
    aufrufen('plan_leisten_uebernehmen', { eingabe: geprueft, variante: variante.kennung })
      .then(() => {
        datenGeaendert();
        setErgebnis(null);
        setMeldung(
          imProgramm
            ? 'Als Planposten übernommen. Bezahlt wird dadurch nichts – das tun Sie selbst.'
            : 'Vorschau: Hier würde ein Planposten angelegt. Es wurde nichts geändert.',
        );
      })
      .catch((grund: unknown) => setFehler(fehlertext(grund)));
  };

  return (
    <>
      <section className="karte" aria-label="Leisten wir uns das?">
        <div className="karte__kopf">
          <h2 className="karte__titel">Leisten wir uns das?</h2>
        </div>
        <form className="leisten-formular" onSubmit={pruefen}>
          <div className="feld leisten-formular__breit">
            <label htmlFor={`${feld}-was`}>Was</label>
            <input
              id={`${feld}-was`}
              className="eingabe"
              value={eingabe.was}
              placeholder="zum Beispiel Waschmaschine"
              onChange={(e) => setze({ was: e.target.value })}
            />
          </div>
          <div className="feld">
            <label htmlFor={`${feld}-betrag`}>Preis in €</label>
            <input
              id={`${feld}-betrag`}
              className="eingabe zahl"
              inputMode="decimal"
              placeholder="0,00"
              value={eingabe.betrag}
              onChange={(e) => setze({ betrag: e.target.value })}
              required
            />
          </div>
          <div className="feld">
            <label htmlFor={`${feld}-termin`}>Wunschtermin</label>
            <input
              id={`${feld}-termin`}
              className="eingabe"
              placeholder="TT.MM.JJJJ"
              value={eingabe.termin}
              onChange={(e) => setze({ termin: e.target.value })}
              required
            />
          </div>
          <div className="feld">
            <label htmlFor={`${feld}-konto`}>Von Konto</label>
            <select
              id={`${feld}-konto`}
              className="auswahl"
              value={eingabe.konto_id}
              onChange={(e) => setze({ konto_id: Number(e.target.value) })}
            >
              {konten.map((k) => (
                <option key={k.id} value={k.id}>
                  {k.name}
                </option>
              ))}
            </select>
          </div>
          <div className="feld">
            <label htmlFor={`${feld}-raten`}>Bezahlen</label>
            <select
              id={`${feld}-raten`}
              className="auswahl"
              value={eingabe.raten}
              onChange={(e) => setze({ raten: Number(e.target.value) })}
            >
              {RATEN.map((r) => (
                <option key={r.wert} value={r.wert}>
                  {r.text}
                </option>
              ))}
            </select>
          </div>
          <div className="leisten-formular__knopf">
            <button type="submit" className="knopf knopf--dunkel">
              Prüfen
            </button>
          </div>
        </form>
      </section>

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

      {ergebnis && (
        <>
          <h3 className="leisten-titel">{ergebnis.titel}</h3>
          {ergebnis.varianten.map((variante) => (
            <section key={variante.kennung} className="karte leisten-variante" data-ampel={variante.ampel}>
              <span className={`leisten-ampel leisten-ampel--${variante.ampel}`} aria-hidden="true" />
              <div className="leisten-variante__text">
                <h3>
                  {variante.titel}{' '}
                  <span className={`pille pille--${variante.ampel === 'nein' ? 'engpass' : variante.ampel}`}>
                    {variante.pille}
                  </span>
                </h3>
                <p>{variante.text}</p>
                {variante.spielraum && offen === variante.kennung && (
                  <Rechenweg
                    zeilen={variante.spielraum.rechenweg}
                    ergebnisTitel={`${variante.spielraum.titel} (${variante.spielraum.untertitel ?? ''})`}
                    ergebnis={variante.spielraum.betrag}
                    schluessel={variante.spielraum.schluessel}
                  />
                )}
              </div>
              <div className="leisten-variante__knoepfe">
                {variante.spielraum && (
                  <button
                    type="button"
                    className="knopf"
                    aria-expanded={offen === variante.kennung}
                    onClick={() => setOffen(offen === variante.kennung ? null : variante.kennung)}
                  >
                    Wie gerechnet?
                  </button>
                )}
                {variante.uebernehmbar && (
                  <button type="button" className="knopf" onClick={() => setFrage(variante)}>
                    Als Plan übernehmen
                  </button>
                )}
              </div>
            </section>
          ))}
          <p className="vorschau-fuss" style={{ borderTop: 0, padding: '0 2px' }}>
            {ergebnis.hinweis}
          </p>
        </>
      )}

      {frage && (
        <Rueckfrage
          titel="Als Planposten übernehmen?"
          text={`„${frage.titel}“ wird als Planposten eingetragen und zählt dann in Monatsblatt und Vorschau. Bezahlt wird dadurch nichts.`}
          ja="Übernehmen"
          onJa={() => uebernehmen(frage)}
          onNein={() => setFrage(null)}
        />
      )}
    </>
  );
}
