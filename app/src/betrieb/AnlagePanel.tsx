// Seitenpanel einer Anlage: Abschreibung und Buchwert mit Rechenweg, Verlauf über die Jahre, Ändern.
import { useId, useState, type FormEvent } from 'react';
import { aufrufen } from '../api';
import { useAktion } from '../besitz/aktion';
import { FussSpeichern } from '../besitz/Fuss';
import { Seitenpanel } from '../teile/Seitenpanel';
import type { AnlageEingabe, AnlageZeile } from '../vertrag/betrieb';
import { Fehler, KennzahlBlock, TextFeld, WahlFeld } from './teile';
import { melden } from '../teile/Meldungen';

export function leereAnlage(betriebId: number): AnlageEingabe {
  return {
    id: null,
    betrieb_id: betriebId,
    name: '',
    angeschafft: '',
    kosten: '',
    nutzungsjahre: 3,
    sofort: null,
    abgang: '',
    dokument_id: null,
    notiz: '',
  };
}

const SOFORT = [
  { wert: '', text: 'nach der Grenze für geringwertige Wirtschaftsgüter' },
  { wert: 'ja', text: 'sofort ganz abziehen' },
  { wert: 'nein', text: 'über die Nutzungsdauer abschreiben' },
];

function AnlageFormular({
  start,
  gwgText,
  onFertig,
  onAbbrechen,
  formId,
}: {
  start: AnlageEingabe;
  gwgText: string;
  onFertig: () => void;
  onAbbrechen: () => void;
  formId?: string;
}) {
  const [e, setE] = useState<AnlageEingabe>(start);
  const aktion = useAktion();
  const setze = (teil: Partial<AnlageEingabe>) => setE((alt) => ({ ...alt, ...teil }));

  const speichern = async (ereignis: FormEvent) => {
    ereignis.preventDefault();
    const ok = await aktion.ausfuehren(() => aufrufen('betrieb_anlage_speichern', { eingabe: e }));
    if (ok) {
      melden(`Anlage „${e.name}“ gespeichert.`);
      onFertig();
    }
  };

  return (
    <form id={formId} className="bt-formular" onSubmit={(x) => void speichern(x)} aria-label="Anlage">
      <TextFeld titel="Anlage" wert={e.name} onWert={(name) => setze({ name })} />
      <div className="bt-formular__zeile">
        <TextFeld titel="Gekauft am" wert={e.angeschafft} onWert={(angeschafft) => setze({ angeschafft })} datum />
        <TextFeld
          titel="Anschaffungskosten in €"
          hinweis="bei Regelbesteuerung ohne Umsatzsteuer"
          wert={e.kosten}
          onWert={(kosten) => setze({ kosten })}
          zahl
        />
      </div>
      <div className="bt-formular__zeile">
        <TextFeld
          titel="Nutzungsdauer in Jahren"
          wert={String(e.nutzungsjahre || '')}
          onWert={(jahre) => setze({ nutzungsjahre: Number.parseInt(jahre, 10) || 0 })}
          zahl
        />
        <TextFeld titel="Abgang am" hinweis="verkauft, verloren, entsorgt" wert={e.abgang} onWert={(abgang) => setze({ abgang })} datum />
      </div>
      <WahlFeld
        titel="Abziehen"
        hinweis={gwgText}
        wert={e.sofort === null ? '' : e.sofort ? 'ja' : 'nein'}
        onWert={(wahl) => setze({ sofort: wahl === '' ? null : wahl === 'ja' })}
        punkte={SOFORT}
      />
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
  zeile: AnlageZeile | null;
  neu: AnlageEingabe | null;
  gwgText: string;
  nurLesen: boolean;
  onSchliessen: () => void;
}

export function AnlagePanel({ zeile, neu, gwgText, nurLesen, onSchliessen }: Eigenschaften) {
  const [aendern, setAendern] = useState(false);
  const formId = useId();
  const aktion = useAktion();

  if (!zeile) {
    if (!neu) return null;
    return (
      <Seitenpanel titel="Anlage erfassen" onSchliessen={onSchliessen} fuss={<FussSpeichern formId={formId} onAbbrechen={onSchliessen} />}>
        <AnlageFormular start={neu} gwgText={gwgText} formId={formId} onFertig={onSchliessen} onAbbrechen={onSchliessen} />
      </Seitenpanel>
    );
  }

  return (
    <Seitenpanel
      titel={zeile.name}
      onSchliessen={onSchliessen}
      fuss={aendern ? <FussSpeichern formId={formId} onAbbrechen={() => setAendern(false)} /> : undefined}
    >
      {aendern ? (
        <AnlageFormular
          start={zeile.eingabe}
          gwgText={gwgText}
          formId={formId}
          onFertig={onSchliessen}
          onAbbrechen={() => setAendern(false)}
        />
      ) : (
        <>
          <p className="bt-klein">{zeile.unter}</p>
          <KennzahlBlock kennzahl={zeile.afa} />
          <KennzahlBlock kennzahl={zeile.buchwert} />
          <div className="bt-block">
            <h3 className="bt-titel">Verlauf</h3>
            <div className="bt-verlauf" role="table" aria-label="Abschreibung je Jahr">
              <div className="bt-verlauf__zeile bt-verlauf__kopf" role="row">
                <span role="columnheader">Jahr</span>
                <span role="columnheader" className="rechts">
                  Abzug
                </span>
                <span role="columnheader" className="rechts">
                  Buchwert am Ende
                </span>
              </div>
              {zeile.verlauf.map((j) => (
                <div key={j.jahr} className="bt-verlauf__zeile" role="row">
                  <span role="cell">{j.jahr}</span>
                  <span role="cell" className="zahl rechts">
                    {j.afa.text}
                  </span>
                  <span role="cell" className="zahl rechts">
                    {j.buchwert.text}
                  </span>
                </div>
              ))}
            </div>
          </div>
          <Fehler text={aktion.fehler} />
          {!nurLesen && (
            <div className="bt-knoepfe">
              <button type="button" className="knopf knopf--dunkel" onClick={() => setAendern(true)}>
                Ändern oder Abgang eintragen
              </button>
              <button
                type="button"
                className="knopf"
                disabled={aktion.laeuft}
                onClick={() =>
                  void aktion.ausfuehren(() => aufrufen('betrieb_anlage_entfernen', { id: zeile.id })).then((ok) => ok && (onSchliessen(), melden(`Anlage „${zeile.name}“ entfernt.`)))
                }
              >
                Entfernen
              </button>
            </div>
          )}
        </>
      )}
    </Seitenpanel>
  );
}
