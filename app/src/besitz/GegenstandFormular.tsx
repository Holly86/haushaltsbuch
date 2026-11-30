// Gegenstand erfassen oder ändern. Alle Werte gehen als Text an den Kern; er prüft und liest sie.
import { useId, useState, type FormEvent, type ReactNode } from 'react';
import { aufrufen } from '../api';
import type { GegenstandEingabe } from '../vertrag/besitz';
import { useAktion } from './aktion';

export const LEERE_EINGABE: GegenstandEingabe = {
  id: null,
  name: '',
  haendler: '',
  kaufdatum: '',
  lieferdatum: '',
  preis: '',
  online: false,
  betrieb: false,
  seriennummer: '',
  garantie_monate: '',
  notiz: '',
};

function Feld({ titel, hinweis, children }: { titel: string; hinweis?: string; children: (id: string) => ReactNode }) {
  const id = useId();
  return (
    <div className="feld">
      <label htmlFor={id}>{titel}</label>
      {children(id)}
      {hinweis && <span className="klein leise">{hinweis}</span>}
    </div>
  );
}

interface Eigenschaften {
  start: GegenstandEingabe;
  onFertig: (id: number) => void;
  onAbbrechen: () => void;
}

export function GegenstandFormular({ start, onFertig, onAbbrechen }: Eigenschaften) {
  const [e, setE] = useState<GegenstandEingabe>(start);
  const aktion = useAktion();
  const setze = (teil: Partial<GegenstandEingabe>) => setE((alt) => ({ ...alt, ...teil }));

  const speichern = async (ereignis: FormEvent) => {
    ereignis.preventDefault();
    let id = 0;
    const ok = await aktion.ausfuehren(async () => {
      id = await aufrufen('besitz_gegenstand_speichern', { eingabe: e });
    });
    if (ok) onFertig(id);
  };

  return (
    <form className="bz-formular" onSubmit={(ereignis) => void speichern(ereignis)} aria-label="Gegenstand">
      <Feld titel="Gegenstand">
        {(id) => (
          <input id={id} className="eingabe" value={e.name} onChange={(x) => setze({ name: x.target.value })} required />
        )}
      </Feld>
      <Feld titel="Händler">
        {(id) => <input id={id} className="eingabe" value={e.haendler} onChange={(x) => setze({ haendler: x.target.value })} />}
      </Feld>
      <div className="bz-formular__zeile">
        <Feld titel="Kaufdatum">
          {(id) => (
            <input
              id={id}
              className="eingabe"
              placeholder="TT.MM.JJJJ"
              value={e.kaufdatum}
              onChange={(x) => setze({ kaufdatum: x.target.value })}
            />
          )}
        </Feld>
        <Feld titel="Geliefert am" hinweis="leer = Kaufdatum">
          {(id) => (
            <input
              id={id}
              className="eingabe"
              placeholder="TT.MM.JJJJ"
              value={e.lieferdatum}
              onChange={(x) => setze({ lieferdatum: x.target.value })}
            />
          )}
        </Feld>
      </div>
      <div className="bz-formular__zeile">
        <Feld titel="Preis in €">
          {(id) => (
            <input
              id={id}
              className="eingabe"
              inputMode="decimal"
              placeholder="z. B. 899,00"
              value={e.preis}
              onChange={(x) => setze({ preis: x.target.value })}
            />
          )}
        </Feld>
        <Feld titel="Herstellergarantie" hinweis="Monate, leer = keine">
          {(id) => (
            <input
              id={id}
              className="eingabe"
              inputMode="numeric"
              value={e.garantie_monate}
              onChange={(x) => setze({ garantie_monate: x.target.value })}
            />
          )}
        </Feld>
      </div>
      <Feld titel="Seriennummer">
        {(id) => (
          <input id={id} className="eingabe" value={e.seriennummer} onChange={(x) => setze({ seriennummer: x.target.value })} />
        )}
      </Feld>
      <label className="bz-haken">
        <input type="checkbox" checked={e.online} onChange={(x) => setze({ online: x.target.checked })} />
        Online, am Telefon oder per Katalog gekauft (14 Tage Rückgabe)
      </label>
      <label className="bz-haken">
        <input type="checkbox" checked={e.betrieb} onChange={(x) => setze({ betrieb: x.target.checked })} />
        Für den Betrieb gekauft
      </label>
      <Feld titel="Notiz">
        {(id) => <input id={id} className="eingabe" value={e.notiz} onChange={(x) => setze({ notiz: x.target.value })} />}
      </Feld>
      {aktion.fehler && (
        <div className="hinweis hinweis--fehler" role="alert">
          {aktion.fehler}
        </div>
      )}
      <div className="reihe">
        <button type="submit" className="knopf knopf--dunkel" disabled={aktion.laeuft}>
          Speichern
        </button>
        <button type="button" className="knopf" onClick={onAbbrechen}>
          Abbrechen
        </button>
      </div>
    </form>
  );
}
