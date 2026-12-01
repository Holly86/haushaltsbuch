// T1 · Einstellungen › Darstellung: Thema und Schriftgröße. Gilt sofort und nur auf diesem PC
// (nicht in der Haushaltsdatei), siehe darstellung.ts.
import { useState } from 'react';
import '../aufgaben/aufgaben.css';
import {
  darstellungLesen,
  darstellungSpeichern,
  SCHRIFTEN,
  STANDARD,
  THEMEN,
  type Darstellung as Wahl,
} from './darstellungWahl';
import './einstellungen.css';

export function Darstellung() {
  const [wahl, setWahl] = useState<Wahl>(darstellungLesen);
  const [nichtGemerkt, setNichtGemerkt] = useState(false);

  const aendern = (neu: Wahl) => {
    setWahl(neu);
    setNichtGemerkt(!darstellungSpeichern(neu));
  };

  const thema = THEMEN.find((t) => t.wert === wahl.thema) ?? THEMEN[0];
  const schrift = SCHRIFTEN.find((s) => s.wert === wahl.schrift) ?? SCHRIFTEN[0];

  return (
    <div className="spalten">
      <section className="karte spalten__breit es-darstellung" aria-labelledby="es-darstellung">
        <div className="karte__kopf">
          <h2 id="es-darstellung" className="karte__titel">
            Darstellung auf diesem PC
          </h2>
        </div>
        <div className="karte__inhalt es-panel">
          <fieldset className="umschalter" data-darstellung="thema">
            <legend>Farben</legend>
            <div className="umschalter__flaeche">
              {THEMEN.map((t) => (
                <label key={t.wert} className="umschalter__wahl">
                  <input
                    type="radio"
                    name="es-thema"
                    value={t.wert}
                    checked={wahl.thema === t.wert}
                    onChange={() => aendern({ ...wahl, thema: t.wert })}
                  />
                  <span>{t.text}</span>
                </label>
              ))}
            </div>
            <span className="klein leise">{thema?.hilfe}</span>
          </fieldset>

          <fieldset className="umschalter" data-darstellung="schrift">
            <legend>Schriftgröße</legend>
            <div className="umschalter__flaeche">
              {SCHRIFTEN.map((s) => (
                <label key={s.wert} className="umschalter__wahl">
                  <input
                    type="radio"
                    name="es-schrift"
                    value={s.wert}
                    checked={wahl.schrift === s.wert}
                    onChange={() => aendern({ ...wahl, schrift: s.wert })}
                  />
                  <span>{s.text}</span>
                </label>
              ))}
            </div>
            <span className="klein leise">{schrift?.hilfe}</span>
          </fieldset>

          {nichtGemerkt && (
            <div className="hinweis hinweis--achtung" role="alert">
              Die Wahl gilt jetzt, ließ sich auf diesem PC aber nicht merken. Beim nächsten Start gilt wieder der Standard.
            </div>
          )}
        </div>
        <div className="knopfreihe">
          <button
            type="button"
            className="knopf"
            disabled={wahl.thema === STANDARD.thema && wahl.schrift === STANDARD.schrift}
            onClick={() => aendern({ ...STANDARD })}
          >
            Standard wiederherstellen (wie Windows, normal)
          </button>
          <span className="klein leise">
            Gilt sofort und nur auf diesem PC. Die Haushaltsdatei bleibt unverändert – ein anderer PC darf anders aussehen.
          </span>
        </div>
      </section>
    </div>
  );
}
