// AP4 · „+ Neu › Buchung“: Ein- oder Ausgabe von Hand, auch bar.
// Betrag und Datum gehen als Text an den Kern; er liest und prüft sie.
import { useId, useRef, useState, type FormEvent } from 'react';
import { aufrufen, fehlertext } from '../api';
import { datenGeaendert } from '../ansicht';
import type { NeuAnsicht } from '../vertrag/aufgaben';
import './aufgaben.css';

interface Eigenschaften {
  ansicht: NeuAnsicht;
  onZurueck: () => void;
  onFertig: () => void;
}

export function BuchungFormular({ ansicht, onZurueck, onFertig }: Eigenschaften) {
  const k = useId();
  const [konto, setKonto] = useState(String(ansicht.konten[0]?.id ?? ''));
  const [richtung, setRichtung] = useState<'ausgabe' | 'einnahme'>('ausgabe');
  const [betrag, setBetrag] = useState('');
  const [datum, setDatum] = useState(ansicht.heute);
  const [gegenpartei, setGegenpartei] = useState('');
  const [zweck, setZweck] = useState('');
  const [kategorie, setKategorie] = useState('');
  const [notiz, setNotiz] = useState('');
  const [meldung, setMeldung] = useState<{ art: 'gut' | 'fehler'; text: string } | null>(null);
  const [beschaeftigt, setBeschaeftigt] = useState(false);
  const betragFeld = useRef<HTMLInputElement>(null);

  const kategorien = ansicht.kategorien.filter((x) => x.richtung === richtung || x.richtung === 'neutral');

  const speichern = (ereignis: FormEvent) => {
    ereignis.preventDefault();
    setBeschaeftigt(true);
    aufrufen('buchung_erfassen', {
      buchung: {
        konto_id: Number(konto),
        datum,
        betrag,
        richtung,
        gegenpartei,
        zweck,
        kategorie_id: kategorie === '' ? null : Number(kategorie),
        notiz,
      },
    })
      .then((erfasst) => {
        setMeldung({ art: 'gut', text: erfasst.text });
        setBetrag('');
        setGegenpartei('');
        setZweck('');
        setNotiz('');
        datenGeaendert();
        betragFeld.current?.focus();
      })
      .catch((grund: unknown) => setMeldung({ art: 'fehler', text: fehlertext(grund) }))
      .finally(() => setBeschaeftigt(false));
  };

  if (ansicht.konten.length === 0) {
    return (
      <div className="formular">
        <p className="leise">Noch kein Konto in Gebrauch. Bitte zuerst ein Konto anlegen.</p>
        <div className="formular__knoepfe">
          <button type="button" className="knopf" onClick={onZurueck}>
            Zurück
          </button>
        </div>
      </div>
    );
  }

  return (
    <form className="formular" onSubmit={speichern} noValidate>
      <div className="formular__reihe">
        <label className="feld" htmlFor={`${k}-konto`}>
          Konto
          <select id={`${k}-konto`} className="auswahl" value={konto} onChange={(e) => setKonto(e.target.value)}>
            {ansicht.konten.map((x) => (
              <option key={x.id} value={x.id}>
                {x.text}
              </option>
            ))}
          </select>
        </label>
        <fieldset className="umschalter">
          <legend>Art</legend>
          <div className="umschalter__flaeche">
            {(['ausgabe', 'einnahme'] as const).map((wert) => (
              <label key={wert} className="umschalter__wahl">
                <input
                  type="radio"
                  name={`${k}-richtung`}
                  value={wert}
                  checked={richtung === wert}
                  onChange={() => {
                    setRichtung(wert);
                    setKategorie('');
                  }}
                />
                <span>{wert === 'ausgabe' ? 'Ausgabe' : 'Einnahme'}</span>
              </label>
            ))}
          </div>
        </fieldset>
      </div>

      <div className="formular__reihe">
        <label className="feld" htmlFor={`${k}-betrag`}>
          Betrag
          <span className="betragsfeld">
            <input
              id={`${k}-betrag`}
              ref={betragFeld}
              className="eingabe"
              inputMode="decimal"
              autoComplete="off"
              placeholder="0,00"
              value={betrag}
              onChange={(e) => setBetrag(e.target.value)}
              autoFocus
            />
            <span className="betragsfeld__einheit" aria-hidden="true">
              €
            </span>
          </span>
        </label>
        <label className="feld" htmlFor={`${k}-datum`}>
          Datum
          <input
            id={`${k}-datum`}
            className="eingabe"
            autoComplete="off"
            placeholder="TT.MM.JJJJ"
            value={datum}
            onChange={(e) => setDatum(e.target.value)}
          />
        </label>
      </div>

      <div className="formular__reihe">
        <label className="feld" htmlFor={`${k}-gegenpartei`}>
          Gegenpartei
          <input
            id={`${k}-gegenpartei`}
            className="eingabe"
            autoComplete="off"
            placeholder={richtung === 'ausgabe' ? 'z. B. Bäckerei' : 'z. B. Arbeitgeber'}
            value={gegenpartei}
            onChange={(e) => setGegenpartei(e.target.value)}
          />
        </label>
        <label className="feld" htmlFor={`${k}-zweck`}>
          Zweck
          <input
            id={`${k}-zweck`}
            className="eingabe"
            autoComplete="off"
            value={zweck}
            onChange={(e) => setZweck(e.target.value)}
          />
        </label>
      </div>

      <label className="feld" htmlFor={`${k}-kategorie`}>
        Kategorie
        <select
          id={`${k}-kategorie`}
          className="auswahl"
          value={kategorie}
          onChange={(e) => setKategorie(e.target.value)}
        >
          <option value="">ohne Kategorie</option>
          {kategorien.map((x) => (
            <option key={x.id} value={x.id}>
              {x.text}
            </option>
          ))}
        </select>
        {ansicht.kategorien.length === 0 && (
          <span className="feld__hilfe">Kategorien kommen mit „Kategorien und Regeln“. Bis dahin bleibt sie leer.</span>
        )}
      </label>

      <label className="feld" htmlFor={`${k}-notiz`}>
        Notiz
        <textarea id={`${k}-notiz`} className="eingabe" value={notiz} onChange={(e) => setNotiz(e.target.value)} />
      </label>

      <div role="status" aria-live="polite">
        {meldung && (
          <div className={`hinweis hinweis--${meldung.art}`} data-meldung={meldung.art}>
            {meldung.text}
          </div>
        )}
      </div>

      <div className="formular__knoepfe">
        <button type="button" className="knopf" onClick={onZurueck}>
          Zurück
        </button>
        {meldung?.art === 'gut' && (
          <button type="button" className="knopf" onClick={onFertig}>
            Fertig
          </button>
        )}
        <button type="submit" className="knopf knopf--dunkel" disabled={beschaeftigt}>
          Buchung speichern
        </button>
      </div>
    </form>
  );
}
