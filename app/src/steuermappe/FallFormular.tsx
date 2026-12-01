// Fall anlegen oder ändern. Alle Werte gehen als Text an den Kern; er prüft und liest sie.
import { useId, useState, type FormEvent, type ReactNode } from 'react';
import { aufrufen } from '../api';
import { useAktion } from '../besitz/aktion';
import type { FallEingabe, MappeArt, MappePerson } from '../vertrag/steuermappe';

function Feld({ titel, hilfe, children }: { titel: string; hilfe?: string; children: (id: string) => ReactNode }) {
  const id = useId();
  return (
    <div className="feld">
      <label htmlFor={id}>{titel}</label>
      {children(id)}
      {hilfe && <span className="sm-hilfe">{hilfe}</span>}
    </div>
  );
}

interface Eigenschaften {
  start: FallEingabe;
  personen: MappePerson[];
  arten: MappeArt[];
  onFertig: (id: number) => void;
  onAbbrechen: () => void;
}

export function FallFormular({ start, personen, arten, onFertig, onAbbrechen }: Eigenschaften) {
  const [e, setE] = useState<FallEingabe>(start);
  const aktion = useAktion();
  const setze = (teil: Partial<FallEingabe>) => setE((alt) => ({ ...alt, ...teil }));
  const art = arten.find((a) => a.kennung === e.art);

  const speichern = async (ereignis: FormEvent) => {
    ereignis.preventDefault();
    let id = 0;
    const ok = await aktion.ausfuehren(async () => {
      id = await aufrufen('steuermappe_fall_speichern', { eingabe: e });
    });
    if (ok) onFertig(id);
  };

  return (
    <form className="sm-formular" onSubmit={(ereignis) => void speichern(ereignis)} aria-label="Fall">
      <Feld titel="Art" hilfe={art ? `${art.ort}. ${art.hinweis}` : undefined}>
        {(id) => (
          <select id={id} className="auswahl" value={e.art} onChange={(x) => setze({ art: x.target.value })}>
            {arten.map((a) => (
              <option key={a.kennung} value={a.kennung}>
                {a.name}
              </option>
            ))}
          </select>
        )}
      </Feld>
      <div className="sm-formular__zeile">
        <Feld titel="Steuermappe von">
          {(id) => (
            <select
              id={id}
              className="auswahl"
              value={String(e.person_id)}
              onChange={(x) => setze({ person_id: Number(x.target.value) })}
            >
              {personen.map((p) => (
                <option key={p.id} value={String(p.id)}>
                  {p.name}
                </option>
              ))}
            </select>
          )}
        </Feld>
        <Feld titel="Jahr" hilfe="leer = Jahr des Datums">
          {(id) => (
            <input id={id} className="eingabe" inputMode="numeric" value={e.jahr} onChange={(x) => setze({ jahr: x.target.value })} />
          )}
        </Feld>
      </div>
      <div className="sm-formular__zeile">
        <Feld titel="Datum">
          {(id) => (
            <input
              id={id}
              className="eingabe"
              placeholder="TT.MM.JJJJ"
              value={e.datum}
              onChange={(x) => setze({ datum: x.target.value })}
            />
          )}
        </Feld>
        <Feld titel="Aussteller">
          {(id) => <input id={id} className="eingabe" value={e.aussteller} onChange={(x) => setze({ aussteller: x.target.value })} />}
        </Feld>
      </div>
      <Feld titel="Beschreibung">
        {(id) => (
          <input id={id} className="eingabe" value={e.beschreibung} onChange={(x) => setze({ beschreibung: x.target.value })} />
        )}
      </Feld>
      <div className="sm-formular__zeile">
        <Feld titel="Rechnungsbetrag in €" hilfe="ganzer Betrag, leer = unbekannt">
          {(id) => (
            <input
              id={id}
              className="eingabe"
              inputMode="decimal"
              placeholder="z. B. 480,00"
              value={e.rechnung}
              onChange={(x) => setze({ rechnung: x.target.value })}
            />
          )}
        </Feld>
        <Feld
          titel={art?.nur_arbeitskosten ? 'Davon Arbeitskosten in €' : 'Zählt in €'}
          hilfe={art?.nur_arbeitskosten ? 'laut Rechnung; leer = fehlt noch' : 'leer = fehlt noch'}
        >
          {(id) => (
            <input
              id={id}
              className="eingabe"
              inputMode="decimal"
              placeholder="z. B. 180,00"
              value={e.betrag}
              onChange={(x) => setze({ betrag: x.target.value })}
            />
          )}
        </Feld>
      </div>
      {e.zahlung !== 'bank' && (
        <Feld titel="Zahlung">
          {(id) => (
            <select id={id} className="auswahl" value={e.zahlung || 'offen'} onChange={(x) => setze({ zahlung: x.target.value })}>
              <option value="offen">Überweisung, wird zugeordnet</option>
              <option value="bar">Bar bezahlt</option>
              <option value="ohne">Ohne Bankbewegung (Bescheinigung)</option>
            </select>
          )}
        </Feld>
      )}
      {aktion.fehler && (
        <div className="hinweis hinweis--fehler" role="alert">
          {aktion.fehler}
        </div>
      )}
      <div className="reihe">
        <button type="submit" className="knopf knopf--haupt" disabled={aktion.laeuft}>
          Speichern
        </button>
        <button type="button" className="knopf" onClick={onAbbrechen}>
          Abbrechen
        </button>
      </div>
    </form>
  );
}
