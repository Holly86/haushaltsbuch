// T3 · Seitenpanel „Angaben korrigieren“: Dokumentart, Betrag, Datum oder Betrieb einer erkannten
// Angabe. Die Korrektur gilt als bestätigt; die abhängigen Schritte laufen im Kern neu.
import { useState } from 'react';
import { aufrufen } from '../api';
import { datenGeaendert } from '../ansicht';
import type { KiTeil } from '../seiten/Ki';
import { Seitenpanel } from '../teile/Seitenpanel';
import type { KiMeldung, KiSchrittZeile } from '../vertrag/ki';

interface Eigenschaften {
  zeile: KiSchrittZeile;
  gesperrt: boolean;
  aendern: KiTeil['aendern'];
  onFertig: (meldung: KiMeldung) => void;
  onSchliessen: () => void;
}

export function KorrekturPanel({ zeile, gesperrt, aendern, onFertig, onSchliessen }: Eigenschaften) {
  const k = zeile.korrektur!;
  const [art, setArt] = useState(k.arten.find((a) => a.gewaehlt)?.kennung ?? '');
  const [betrag, setBetrag] = useState(k.betrag ?? '');
  const [datum, setDatum] = useState(k.datum ?? '');
  const [betrieb, setBetrieb] = useState(k.betriebe.find((b) => b.gewaehlt)?.kennung ?? '');

  const unveraendert =
    art === (k.arten.find((a) => a.gewaehlt)?.kennung ?? '') &&
    betrag === (k.betrag ?? '') &&
    datum === (k.datum ?? '') &&
    betrieb === (k.betriebe.find((b) => b.gewaehlt)?.kennung ?? '');

  const speichern = () =>
    aendern(async () => {
      const antwort = await aufrufen('ki_korrigieren', {
        eingabe: {
          schluessel: zeile.schluessel,
          art: k.arten.length > 0 ? art : null,
          betrag: k.betrag !== null && betrag !== k.betrag ? betrag : null,
          datum: k.datum !== null && datum !== k.datum ? datum : null,
          betrieb_id: k.betriebe.length > 0 && betrieb !== '' ? Number(betrieb) : null,
        },
      });
      onFertig(antwort.ergebnis);
      datenGeaendert();
      return antwort.ansicht;
    });

  return (
    <Seitenpanel titel="Angaben korrigieren" onSchliessen={onSchliessen} schwebend>
      <div className="karte__inhalt ki-felder" data-ki-korrektur>
        <p className="klein">{zeile.was}</p>
        {k.arten.length > 0 && (
          <label className="feld">
            Dokumentart
            <select className="auswahl" value={art} disabled={gesperrt} onChange={(e) => setArt(e.target.value)}>
              {k.arten.map((a) => (
                <option key={a.kennung} value={a.kennung}>
                  {a.titel}
                </option>
              ))}
            </select>
          </label>
        )}
        {k.betrag !== null && (
          <label className="feld">
            Betrag
            <input
              className="eingabe zahl"
              inputMode="decimal"
              value={betrag}
              disabled={gesperrt}
              onChange={(e) => setBetrag(e.target.value)}
            />
          </label>
        )}
        {k.datum !== null && (
          <label className="feld">
            Datum
            <input
              className="eingabe zahl"
              value={datum}
              placeholder="TT.MM.JJJJ"
              disabled={gesperrt}
              onChange={(e) => setDatum(e.target.value)}
            />
          </label>
        )}
        {k.betriebe.length > 0 && (
          <label className="feld">
            Betrieb
            <select className="auswahl" value={betrieb} disabled={gesperrt} onChange={(e) => setBetrieb(e.target.value)}>
              {betrieb === '' && <option value="">bitte wählen</option>}
              {k.betriebe.map((b) => (
                <option key={b.kennung} value={b.kennung}>
                  {b.titel}
                </option>
              ))}
            </select>
          </label>
        )}
        <p className="klein leise">{k.hinweis}</p>
        <div className="ki-zeile">
          <button type="button" className="knopf knopf--dunkel" disabled={gesperrt || unveraendert} onClick={() => void speichern()}>
            Korrektur speichern
          </button>
          <button type="button" className="knopf" onClick={onSchliessen}>
            Abbrechen
          </button>
        </div>
      </div>
    </Seitenpanel>
  );
}
