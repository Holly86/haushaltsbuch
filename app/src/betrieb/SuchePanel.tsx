// „Buchung zuordnen“: Buchungen aller Konten suchen (auch privat bezahlte) und eine davon ins Journal nehmen.
import { useEffect, useId, useState } from 'react';
import { aufrufen, fehlertext } from '../api';
import { FussSpeichern } from '../besitz/Fuss';
import { Seitenpanel } from '../teile/Seitenpanel';
import type { Auswahl, BuchungZeile } from '../vertrag/betrieb';
import { PostenFormular } from './PostenFormular';
import { BuchungsListe, Fehler, TextFeld } from './teile';

interface Eigenschaften {
  betriebId: number;
  jahr: number;
  auswahl: Auswahl;
  /** Direkt mit dieser Buchung beginnen (aus „Noch nicht zugeordnet“). */
  start: BuchungZeile | null;
  onSchliessen: () => void;
}

export function SuchePanel({ betriebId, jahr, auswahl, start, onSchliessen }: Eigenschaften) {
  const [text, setText] = useState('');
  const [treffer, setTreffer] = useState<BuchungZeile[] | null>(null);
  const [fehler, setFehler] = useState<string | null>(null);
  const [gewaehlt, setGewaehlt] = useState<BuchungZeile | null>(start);
  const formId = useId();

  useEffect(() => {
    let aktuell = true;
    const warten = window.setTimeout(() => {
      aufrufen('betrieb_buchungen_suchen', { betriebId, jahr, text })
        .then((liste) => {
          if (aktuell) {
            setTreffer(liste);
            setFehler(null);
          }
        })
        .catch((grund: unknown) => aktuell && setFehler(fehlertext(grund)));
    }, 150);
    return () => {
      aktuell = false;
      window.clearTimeout(warten);
    };
  }, [betriebId, jahr, text]);

  if (gewaehlt) {
    return (
      <Seitenpanel
        titel="Buchung zuordnen"
        onSchliessen={onSchliessen}
        fuss={<FussSpeichern formId={formId} onAbbrechen={() => (start ? onSchliessen() : setGewaehlt(null))} />}
      >
        <div className="bt-kopfzeile">
          <span>
            <span className="tabellenzeile__name">{gewaehlt.titel}</span>
            <span className="tabellenzeile__unter">{gewaehlt.unter}</span>
          </span>
          <span className="zahl fett">{gewaehlt.betrag.text}</span>
        </div>
        <PostenFormular
          start={gewaehlt.eingabe}
          auswahl={auswahl}
          formId={formId}
          onFertig={onSchliessen}
          onAbbrechen={() => (start ? onSchliessen() : setGewaehlt(null))}
        />
      </Seitenpanel>
    );
  }

  return (
    <Seitenpanel titel="Buchung zuordnen" onSchliessen={onSchliessen}>
      <div className="bt-formular">
        <TextFeld
          titel="Buchung suchen"
          hinweis="Alle Konten, auch private: Händler, Zweck, Betrag oder Datum. Gezeigt wird, was steuerlich noch nirgends zählt."
          wert={text}
          onWert={setText}
        />
      </div>
      <Fehler text={fehler} />
      {treffer && treffer.length === 0 && <p className="karte__leer">Keine passende Buchung gefunden.</p>}
      {treffer && <BuchungsListe buchungen={treffer} knopf="Diese Buchung zuordnen" onWahl={setGewaehlt} />}
    </Seitenpanel>
  );
}
