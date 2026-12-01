// Seitenpanel „Betrieb“: Stammdaten, Konten, geplante Entnahme, Umsatzsteuer-Status mit Wirksamkeitsdatum.
import { useState, type FormEvent } from 'react';
import { aufrufen } from '../api';
import { useAktion } from '../besitz/aktion';
import { Seitenpanel } from '../teile/Seitenpanel';
import type { Auswahl, BetriebEingabe, UstZeile } from '../vertrag/betrieb';
import { Fehler, TextFeld, WahlFeld } from './teile';

export function leererBetrieb(auswahl: Auswahl): BetriebEingabe {
  return {
    id: null,
    name: '',
    person_id: auswahl.personen[0]?.id ?? 0,
    taetigkeit: '',
    steuernummer: '',
    wj_beginn: 1,
    konten: [],
    entnahme_konto_id: null,
    entnahme_tag: null,
    kredit_vertrag_id: null,
  };
}

const STATUS = [
  { wert: 'kleinunternehmer', text: 'Kleinunternehmer (ohne Umsatzsteuer)' },
  { wert: 'regel', text: 'Regelbesteuerung (mit Umsatzsteuer)' },
];

interface Eigenschaften {
  start: BetriebEingabe;
  ust: UstZeile[];
  auswahl: Auswahl;
  onFertig: (id: number) => void;
  onSchliessen: () => void;
}

export function BetriebPanel({ start, ust, auswahl, onFertig, onSchliessen }: Eigenschaften) {
  const [e, setE] = useState<BetriebEingabe>(start);
  const [ab, setAb] = useState('');
  const [status, setStatus] = useState('regel');
  const aktion = useAktion();
  const ustAktion = useAktion();
  const setze = (teil: Partial<BetriebEingabe>) => setE((alt) => ({ ...alt, ...teil }));
  const kontoWahl = [{ wert: '', text: 'keine geplante Entnahme' }, ...auswahl.konten.map((k) => ({ wert: String(k.id), text: k.name }))];

  const speichern = async (ereignis: FormEvent) => {
    ereignis.preventDefault();
    let id = 0;
    const ok = await aktion.ausfuehren(async () => {
      id = await aufrufen('betrieb_speichern', { eingabe: e });
    });
    if (ok) onFertig(id);
  };

  return (
    <Seitenpanel titel={start.id === null ? 'Betrieb anlegen' : 'Betrieb bearbeiten'} onSchliessen={onSchliessen}>
      <form className="bt-formular" onSubmit={(x) => void speichern(x)} aria-label="Betrieb">
        <TextFeld
          titel="Name des Betriebs"
          hinweis="So, wie er auf den eigenen Rechnungen steht – daran erkennt das Programm Ausgangsrechnungen."
          wert={e.name}
          onWert={(name) => setze({ name })}
        />
        <WahlFeld
          titel="Gehört"
          wert={String(e.person_id)}
          onWert={(id) => setze({ person_id: Number(id) })}
          punkte={auswahl.personen.map((p) => ({ wert: String(p.id), text: p.name }))}
        />
        <TextFeld titel="Tätigkeit" wert={e.taetigkeit} onWert={(taetigkeit) => setze({ taetigkeit })} />
        <div className="bt-formular__zeile">
          <TextFeld titel="Steuernummer" hinweis="freiwillig" wert={e.steuernummer} onWert={(steuernummer) => setze({ steuernummer })} />
          <WahlFeld
            titel="Wirtschaftsjahr beginnt im"
            wert={String(e.wj_beginn)}
            onWert={(monat) => setze({ wj_beginn: Number(monat) })}
            punkte={auswahl.monate}
          />
        </div>
        <fieldset className="bt-gruppe">
          <legend>Konten des Betriebs</legend>
          {auswahl.konten.map((k) => (
            <label key={k.id} className="bt-haken">
              <input
                type="checkbox"
                checked={e.konten.includes(k.id)}
                onChange={(x) => setze({ konten: x.target.checked ? [...e.konten, k.id] : e.konten.filter((id) => id !== k.id) })}
              />
              {k.name}
            </label>
          ))}
          <span className="klein leise">
            Auf dem ersten Betriebskonto erwartet die Vorschau die Kundenzahlungen. Ohne Konto zählt nur, was Sie zuordnen.
          </span>
        </fieldset>
        <div className="bt-formular__zeile">
          <WahlFeld
            titel="Entnahme geht auf"
            wert={e.entnahme_konto_id === null ? '' : String(e.entnahme_konto_id)}
            onWert={(id) =>
              setze(id === '' ? { entnahme_konto_id: null, entnahme_tag: null } : { entnahme_konto_id: Number(id), entnahme_tag: e.entnahme_tag ?? 1 })
            }
            punkte={kontoWahl}
          />
          {e.entnahme_konto_id !== null && (
            <TextFeld
              titel="Am Tag im Monat"
              wert={String(e.entnahme_tag ?? '')}
              onWert={(tag) => setze({ entnahme_tag: Number.parseInt(tag, 10) || null })}
              zahl
            />
          )}
        </div>
        {auswahl.kredite.length > 0 && (
          <WahlFeld
            titel="Kredit des Betriebs"
            hinweis="Sein Tilgungsplan trennt Zins und Tilgung einer Rate."
            wert={e.kredit_vertrag_id === null ? '' : String(e.kredit_vertrag_id)}
            onWert={(id) => setze({ kredit_vertrag_id: id === '' ? null : Number(id) })}
            punkte={[{ wert: '', text: 'keiner' }, ...auswahl.kredite.map((k) => ({ wert: String(k.id), text: k.name }))]}
          />
        )}
        <Fehler text={aktion.fehler} />
        <div className="reihe">
          <button type="submit" className="knopf knopf--dunkel" disabled={aktion.laeuft}>
            Speichern
          </button>
          <button type="button" className="knopf" onClick={onSchliessen}>
            Abbrechen
          </button>
        </div>
      </form>
      {start.id !== null && (
        <div className="bt-block">
          <h3 className="bt-titel">Umsatzsteuer</h3>
          {ust.length === 0 && <p className="bt-klein bt-klein--eng">Bisher Kleinunternehmer (ohne Umsatzsteuer).</p>}
          <ul className="bt-liste">
            {ust.map((u) => (
              <li key={u.ab}>
                <span>{u.text}</span>
                <button
                  type="button"
                  className="knopf knopf--klein"
                  disabled={ustAktion.laeuft}
                  onClick={() => void ustAktion.ausfuehren(() => aufrufen('betrieb_ust_entfernen', { betriebId: start.id ?? 0, ab: u.ab }))}
                >
                  Entfernen
                </button>
              </li>
            ))}
          </ul>
          <form
            className="bt-formular bt-formular--eng"
            aria-label="Umsatzsteuer-Status"
            onSubmit={(x) => {
              x.preventDefault();
              void ustAktion.ausfuehren(() => aufrufen('betrieb_ust_setzen', { betriebId: start.id ?? 0, ab, status }));
            }}
          >
            <div className="bt-formular__zeile">
              <TextFeld titel="Gilt ab" wert={ab} onWert={setAb} platzhalter="TT.MM.JJJJ" />
              <WahlFeld titel="Status" wert={status} onWert={setStatus} punkte={STATUS} />
            </div>
            <Fehler text={ustAktion.fehler} />
            <div className="reihe">
              <button type="submit" className="knopf knopf--klein" disabled={ustAktion.laeuft}>
                Wechsel eintragen
              </button>
            </div>
          </form>
        </div>
      )}
    </Seitenpanel>
  );
}
