// T1 · Darstellung: Thema und Schriftgröße. Gilt sofort und nur auf diesem PC (nicht in der
// Haushaltsdatei), siehe darstellungWahl.ts. V6: steht im Haushaltsmenü als Dialog – darum ohne
// eigene Karte und Spalten; der Dialog bringt Titel und Rahmen mit.
// Schritt 6 (R4): dazu „Seitenleiste: nur die Gruppe der offenen Seite aufgeklappt“ (Standard an).
import { useState } from 'react';
import '../aufgaben/aufgaben.css';
import { nurEineGruppeLesen, nurEineGruppeSetzen } from '../teile/Seitenleiste';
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
  const [eineGruppe, setEineGruppe] = useState(nurEineGruppeLesen);

  const leisteAendern = (an: boolean) => {
    setEineGruppe(an);
    if (!nurEineGruppeSetzen(an)) setNichtGemerkt(true);
  };

  const aendern = (neu: Wahl) => {
    setWahl(neu);
    setNichtGemerkt(!darstellungSpeichern(neu));
  };

  const thema = THEMEN.find((t) => t.wert === wahl.thema) ?? THEMEN[0];
  const schrift = SCHRIFTEN.find((s) => s.wert === wahl.schrift) ?? SCHRIFTEN[0];

  return (
    <div className="karte__inhalt es-panel es-darstellung">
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

      <fieldset className="umschalter" data-darstellung="leiste">
        <legend>Seitenleiste</legend>
        <div className="umschalter__flaeche">
          {[
            { an: true, text: 'Nur die offene Gruppe' },
            { an: false, text: 'Gruppen offen lassen' },
          ].map((w) => (
            <label key={w.text} className="umschalter__wahl">
              <input
                type="radio"
                name="es-leiste"
                value={w.an ? 'eine' : 'alle'}
                checked={eineGruppe === w.an}
                onChange={() => leisteAendern(w.an)}
              />
              <span>{w.text}</span>
            </label>
          ))}
        </div>
        <span className="klein leise">
          {eineGruppe
            ? 'Nur die Gruppe der offenen Seite ist aufgeklappt – die Leiste bleibt kurz.'
            : 'Aufgeklappte Gruppen bleiben offen, bis Sie sie zuklappen.'}
        </span>
      </fieldset>

      {nichtGemerkt && (
        <div data-hinweis-stufe="achtung" className="hw hw--achtung hw--kasten" role="alert">
          Die Wahl gilt jetzt, ließ sich auf diesem PC aber nicht merken. Beim nächsten Start gilt wieder der Standard.
        </div>
      )}
      <div className="es-darstellung__fuss">
        <button
          type="button"
          className="knopf"
          disabled={wahl.thema === STANDARD.thema && wahl.schrift === STANDARD.schrift && eineGruppe}
          onClick={() => {
            aendern({ ...STANDARD });
            if (!eineGruppe) leisteAendern(true);
          }}
        >
          Standard wiederherstellen (wie Windows, normal)
        </button>
        <span className="klein leise">
          Gilt sofort und nur auf diesem PC. Die Haushaltsdatei bleibt unverändert – ein anderer PC darf anders
          aussehen.
        </span>
      </div>
    </div>
  );
}
