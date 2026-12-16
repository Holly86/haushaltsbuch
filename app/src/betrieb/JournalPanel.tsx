// Seitenpanel einer Journalzeile: Fakten, Prüffall am Jahreswechsel, Ändern, Entfernen.
import { useId, useState } from 'react';
import { aufrufen } from '../api';
import { useAktion } from '../besitz/aktion';
import { FussSpeichern } from '../besitz/Fuss';
import { Seitenpanel } from '../teile/Seitenpanel';
import type { Auswahl, JournalZeile } from '../vertrag/betrieb';
import { PostenFormular } from './PostenFormular';
import { Fakten, Fehler } from './teile';
import { melden } from '../teile/Meldungen';

interface Eigenschaften {
  zeile: JournalZeile;
  auswahl: Auswahl;
  nurLesen: boolean;
  onSchliessen: () => void;
}

export function JournalPanel({ zeile, auswahl, nurLesen, onSchliessen }: Eigenschaften) {
  const [aendern, setAendern] = useState(false);
  const formId = useId();
  const aktion = useAktion();

  return (
    <Seitenpanel
      titel={zeile.titel}
      onSchliessen={onSchliessen}
      fuss={aendern ? <FussSpeichern formId={formId} onAbbrechen={() => setAendern(false)} /> : undefined}
    >
      <div className="bt-kopfzeile">
        <span className={`pille pille--${zeile.art.ton}`}>{zeile.art.text}</span>
        <span className="zahl fett">{zeile.betrag.text}</span>
      </div>
      {zeile.pruefen && (
        <div data-hinweis-stufe="achtung" className="hw hw--achtung hw--kasten bt-hinweis" data-pruefall>
          <p>{zeile.pruefen.text}</p>
          {!nurLesen && (
            <div className="reihe">
              {zeile.pruefen.jahre.map((j) => (
                <button
                  key={j.jahr}
                  type="button"
                  className="knopf knopf--klein"
                  disabled={aktion.laeuft}
                  onClick={() =>
                    void aktion.ausfuehren(() => aufrufen('betrieb_jahreswechsel', { postenId: zeile.id, jahr: j.jahr }))
                  }
                >
                  {j.text}
                </button>
              ))}
            </div>
          )}
        </div>
      )}
      {!aendern && <Fakten fakten={zeile.fakten} />}
      {aendern && (
        <PostenFormular
          start={zeile.eingabe}
          auswahl={auswahl}
          formId={formId}
          onFertig={onSchliessen}
          onAbbrechen={() => setAendern(false)}
        />
      )}
      <Fehler text={aktion.fehler} />
      {!nurLesen && !aendern && (
        <div className="bt-knoepfe">
          <button type="button" className="knopf knopf--dunkel" onClick={() => setAendern(true)}>
            Ändern
          </button>
          <button
            type="button"
            className="knopf"
            disabled={aktion.laeuft}
            onClick={() =>
              void aktion.ausfuehren(() => aufrufen('betrieb_posten_entfernen', { id: zeile.id })).then((ok) => ok && (onSchliessen(), melden('Aus dem Journal genommen.')))
            }
          >
            Aus dem Journal nehmen
          </button>
        </div>
      )}
      {!nurLesen && !aendern && (
        <p className="bt-klein">Die Buchung selbst bleibt bestehen; sie zählt dann nur nicht mehr für den Betrieb.</p>
      )}
    </Seitenpanel>
  );
}
