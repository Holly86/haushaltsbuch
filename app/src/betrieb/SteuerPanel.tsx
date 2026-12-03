// Seitenpanel der Steuerrücklage: eine eingetragene Steuer (ändern, Zahlung zuordnen) oder die Rücklage einrichten.
import { useId, useState, type FormEvent } from 'react';
import { aufrufen } from '../api';
import { useAktion } from '../besitz/aktion';
import { FussSpeichern } from '../besitz/Fuss';
import { Seitenpanel } from '../teile/Seitenpanel';
import type { SteuerEingabe, SteuerZeile, Wahl } from '../vertrag/betrieb';
import { BuchungsListe, Fehler, TextFeld, WahlFeld } from './teile';
import { melden } from '../teile/Meldungen';

export function leereSteuer(betriebId: number): SteuerEingabe {
  return { id: null, betrieb_id: betriebId, bezeichnung: '', betrag: '', faellig: '', festgesetzt: false, notiz: '' };
}

function SteuerFormular({
  start,
  onFertig,
  onAbbrechen,
  formId,
}: {
  start: SteuerEingabe;
  onFertig: () => void;
  onAbbrechen: () => void;
  formId?: string;
}) {
  const [e, setE] = useState<SteuerEingabe>(start);
  const aktion = useAktion();
  const setze = (teil: Partial<SteuerEingabe>) => setE((alt) => ({ ...alt, ...teil }));

  const speichern = async (ereignis: FormEvent) => {
    ereignis.preventDefault();
    const ok = await aktion.ausfuehren(() => aufrufen('betrieb_steuer_speichern', { eingabe: e }));
    if (ok) {
      melden(`„${e.bezeichnung}“ gespeichert.`);
      onFertig();
    }
  };

  return (
    <form id={formId} className="bt-formular" onSubmit={(x) => void speichern(x)} aria-label="Steuerzahlung">
      <TextFeld
        titel="Welche Steuer"
        hinweis="zum Beispiel „Einkommensteuer-Vorauszahlung 1. Quartal 2027“"
        wert={e.bezeichnung}
        onWert={(bezeichnung) => setze({ bezeichnung })}
      />
      <div className="bt-formular__zeile">
        <TextFeld titel="Betrag in €" wert={e.betrag} onWert={(betrag) => setze({ betrag })} zahl />
        <TextFeld titel="Fällig am" wert={e.faellig} onWert={(faellig) => setze({ faellig })} datum />
      </div>
      <label className="bt-haken">
        <input type="checkbox" checked={e.festgesetzt} onChange={(x) => setze({ festgesetzt: x.target.checked })} />
        Steht so im Bescheid (sonst: eigene Schätzung)
      </label>
      <TextFeld titel="Notiz" wert={e.notiz} onWert={(notiz) => setze({ notiz })} />
      <Fehler text={aktion.fehler} />
      {!formId && (
        <div className="reihe">
          <button type="submit" className="knopf knopf--dunkel" disabled={aktion.laeuft}>
            Speichern
          </button>
          <button type="button" className="knopf" onClick={onAbbrechen}>
            Abbrechen
          </button>
        </div>
      )}
    </form>
  );
}

interface Eigenschaften {
  zeile: SteuerZeile | null;
  neu: SteuerEingabe | null;
  nurLesen: boolean;
  onSchliessen: () => void;
}

export function SteuerPanel({ zeile, neu, nurLesen, onSchliessen }: Eigenschaften) {
  const [aendern, setAendern] = useState(false);
  const formId = useId();
  const aktion = useAktion();

  if (!zeile) {
    if (!neu) return null;
    return (
      <Seitenpanel titel="Steuerzahlung eintragen" onSchliessen={onSchliessen} fuss={<FussSpeichern formId={formId} onAbbrechen={onSchliessen} />}>
        <p className="bt-klein">
          Das Programm berechnet keine Steuer. Eingetragen wird, was im Bescheid steht oder was Sie selbst schätzen.
        </p>
        <SteuerFormular start={neu} formId={formId} onFertig={onSchliessen} onAbbrechen={onSchliessen} />
      </Seitenpanel>
    );
  }

  return (
    <Seitenpanel
      titel={zeile.titel}
      onSchliessen={onSchliessen}
      fuss={aendern ? <FussSpeichern formId={formId} onAbbrechen={() => setAendern(false)} /> : undefined}
    >
      <div className="bt-kopfzeile">
        <span className={`pille pille--${zeile.status.ton}`}>{zeile.status.text}</span>
        <span className="zahl fett">{zeile.betrag.text}</span>
      </div>
      {aendern ? (
        <SteuerFormular start={zeile.eingabe} formId={formId} onFertig={onSchliessen} onAbbrechen={() => setAendern(false)} />
      ) : (
        <>
          <p className="bt-klein">{zeile.unter}</p>
          {!zeile.bezahlt && !nurLesen && (
            <div className="bt-block">
              <h3 className="bt-titel">Gezahlt mit</h3>
              {zeile.kandidaten.length === 0 && (
                <p className="bt-klein bt-klein--eng">
                  Noch keine Abbuchung über diesen Betrag. Das Programm überweist nichts. Ist gezahlt, löst die Buchung die
                  Rücklage – genau einmal.
                </p>
              )}
              <BuchungsListe
                buchungen={zeile.kandidaten}
                knopf="Mit dieser Buchung gezahlt"
                gesperrt={aktion.laeuft}
                onWahl={(b) =>
                  void aktion.ausfuehren(() => aufrufen('betrieb_steuer_zahlung', { steuerId: zeile.id, umsatzId: b.umsatz_id }))
                }
              />
            </div>
          )}
          <Fehler text={aktion.fehler} />
          {!nurLesen && (
            <div className="bt-knoepfe">
              <button type="button" className="knopf knopf--dunkel" onClick={() => setAendern(true)}>
                Ändern
              </button>
              <button
                type="button"
                className="knopf"
                disabled={aktion.laeuft}
                onClick={() =>
                  void aktion.ausfuehren(() => aufrufen('betrieb_steuer_loeschen', { id: zeile.id })).then((ok) => ok && (onSchliessen(), melden('Steuerzahlung gelöscht.')))
                }
              >
                Löschen
              </button>
            </div>
          )}
        </>
      )}
    </Seitenpanel>
  );
}

/** Rücklage einrichten: ein Topf der Art „Steuern“ auf einem Konto. Es wird nichts umgebucht. */
export function TopfPanel({ betriebId, konten, onSchliessen }: { betriebId: number; konten: Wahl[]; onSchliessen: () => void }) {
  const [konto, setKonto] = useState(String(konten[0]?.id ?? ''));
  const [reserviert, setReserviert] = useState('');
  const [zufuehrung, setZufuehrung] = useState('');
  const aktion = useAktion();
  const topfFormId = useId();

  const speichern = async (ereignis: FormEvent) => {
    ereignis.preventDefault();
    const ok = await aktion.ausfuehren(() =>
      aufrufen('betrieb_ruecklage_einrichten', { betriebId, kontoId: Number(konto), reserviert, zufuehrung }),
    );
    if (ok) {
      melden('Rücklage eingerichtet.');
      onSchliessen();
    }
  };

  return (
    <Seitenpanel
      titel="Steuerrücklage einrichten"
      onSchliessen={onSchliessen}
      fuss={<FussSpeichern formId={topfFormId} onAbbrechen={onSchliessen} text="Einrichten" aus={aktion.laeuft || konto === ''} />}
    >
      <p className="bt-klein">
        Die Rücklage merkt vor, wie viel Geld auf einem Konto für Steuern gedacht ist. Es wird nichts umgebucht; das Geld gilt
        dort nur nicht mehr als frei.
      </p>
      <form id={topfFormId} className="bt-formular" onSubmit={(x) => void speichern(x)} aria-label="Steuerrücklage">
        <WahlFeld
          titel="Auf welchem Konto liegt das Geld?"
          wert={konto}
          onWert={setKonto}
          punkte={konten.map((k) => ({ wert: String(k.id), text: k.name }))}
        />
        <div className="bt-formular__zeile">
          <TextFeld titel="Heute schon reserviert in €" wert={reserviert} onWert={setReserviert} zahl />
          <TextFeld titel="Jeden Monat dazu in €" wert={zufuehrung} onWert={setZufuehrung} zahl />
        </div>
        <Fehler text={aktion.fehler} />
      </form>
    </Seitenpanel>
  );
}
