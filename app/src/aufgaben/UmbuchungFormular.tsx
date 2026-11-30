// AP4 · „+ Neu › Umbuchung / Bargeld abheben“: Geld zwischen eigenen Konten.
// Der Kern legt zwei Buchungen an, die aufeinander zeigen und zusammen null ergeben.
import { useId, useState, type FormEvent } from 'react';
import { aufrufen, fehlertext } from '../api';
import { datenGeaendert } from '../ansicht';
import type { NeuAnsicht } from '../vertrag/aufgaben';
import './aufgaben.css';

interface Eigenschaften {
  ansicht: NeuAnsicht;
  onZurueck: () => void;
  onFertig: () => void;
}

export function UmbuchungFormular({ ansicht, onZurueck, onFertig }: Eigenschaften) {
  const k = useId();
  const konten = ansicht.konten;
  const erstesNichtBar = konten.find((x) => !x.bargeld) ?? konten[0];
  const bargeld = konten.find((x) => x.bargeld && x.id !== erstesNichtBar?.id);
  const zweites = bargeld ?? konten.find((x) => x.id !== erstesNichtBar?.id);
  const [von, setVon] = useState(String(erstesNichtBar?.id ?? ''));
  const [nach, setNach] = useState(String(zweites?.id ?? ''));
  const [betrag, setBetrag] = useState('');
  const [datum, setDatum] = useState(ansicht.heute);
  const [zweck, setZweck] = useState('');
  const [meldung, setMeldung] = useState<{ art: 'gut' | 'fehler'; text: string } | null>(null);
  const [beschaeftigt, setBeschaeftigt] = useState(false);

  const zielIstBargeld = konten.find((x) => String(x.id) === nach)?.bargeld ?? false;

  const speichern = (ereignis: FormEvent) => {
    ereignis.preventDefault();
    setBeschaeftigt(true);
    aufrufen('umbuchung_erfassen', {
      umbuchung: { von_konto_id: Number(von), nach_konto_id: Number(nach), datum, betrag, zweck },
    })
      .then((erfasst) => {
        setMeldung({ art: 'gut', text: erfasst.text });
        setBetrag('');
        setZweck('');
        datenGeaendert();
      })
      .catch((grund: unknown) => setMeldung({ art: 'fehler', text: fehlertext(grund) }))
      .finally(() => setBeschaeftigt(false));
  };

  if (konten.length < 2) {
    return (
      <div className="formular">
        <p className="leise">Für eine Umbuchung braucht es mindestens zwei Konten in Gebrauch.</p>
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
      <p className="feld__hilfe">
        Geld wechselt nur das Konto und zählt nicht als Ausgabe. Bargeld abheben: vom Girokonto auf das Bargeldkonto.
      </p>
      <div className="formular__reihe">
        <label className="feld" htmlFor={`${k}-von`}>
          Von Konto
          <select id={`${k}-von`} className="auswahl" value={von} onChange={(e) => setVon(e.target.value)}>
            {konten.map((x) => (
              <option key={x.id} value={x.id}>
                {x.text}
              </option>
            ))}
          </select>
        </label>
        <label className="feld" htmlFor={`${k}-nach`}>
          Auf Konto
          <select id={`${k}-nach`} className="auswahl" value={nach} onChange={(e) => setNach(e.target.value)}>
            {konten.map((x) => (
              <option key={x.id} value={x.id}>
                {x.text}
              </option>
            ))}
          </select>
        </label>
      </div>
      <div className="formular__reihe">
        <label className="feld" htmlFor={`${k}-betrag`}>
          Betrag
          <span className="betragsfeld">
            <input
              id={`${k}-betrag`}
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
      <label className="feld" htmlFor={`${k}-zweck`}>
        Zweck
        <input
          id={`${k}-zweck`}
          className="eingabe"
          autoComplete="off"
          placeholder={zielIstBargeld ? 'Bargeld abgehoben' : 'Umbuchung'}
          value={zweck}
          onChange={(e) => setZweck(e.target.value)}
        />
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
          Umbuchung speichern
        </button>
      </div>
    </form>
  );
}
