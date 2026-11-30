import { useState } from 'react';
import { datenGeaendert } from '../ansicht';
import { aufrufen, fehlertext, imProgramm } from '../api';
import { Seitenpanel } from '../teile/Seitenpanel';
import type { Befehle } from '../vertrag';
import type { BuchungZeile } from '../vertrag/plan';
import { useGeladen } from './laden';

interface Eigenschaften {
  postenId: number;
  monat: string;
  onSchliessen: () => void;
}

/** Seitenpanel „Ist“: die Buchungen hinter einer Zeile des Monatsblatts, mit Zuordnen und Lösen von Hand. */
export function BuchungenPanel({ postenId, monat, onSchliessen }: Eigenschaften) {
  const { daten, fehler: ladefehler } = useGeladen(
    () => aufrufen('plan_buchungen', { id: postenId, monat }),
    `${postenId}:${monat}`,
  );
  const [fehler, setFehler] = useState<string | null>(null);
  const [meldung, setMeldung] = useState<string | null>(null);

  const ausfuehren = <K extends keyof Befehle>(befehl: K, args: Befehle[K]['args']) => {
    setFehler(null);
    aufrufen(befehl, args)
      .then(() => {
        datenGeaendert();
        if (!imProgramm) setMeldung('Vorschau: Hier würde jetzt gespeichert. Es wurde nichts geändert.');
      })
      .catch((grund: unknown) => setFehler(fehlertext(grund)));
  };

  const zeile = (b: BuchungZeile, knopf: string, beiKlick: () => void) => (
    <div key={b.umsatz_id} className="plan-buchung">
      <span>
        <strong>{b.gegenpartei || b.zweck || 'ohne Text'}</strong>
        <span className="plan-buchung__unter" style={{ display: 'block' }}>
          {b.datum} · {b.konto}
          {b.zweck && b.gegenpartei ? ` · ${b.zweck}` : ''}
          {b.von_hand ? ' · von Hand zugeordnet' : ''}
        </span>
      </span>
      <span className="plan-buchung__rechts">
        <span className="zahl fett">{b.betrag.text}</span>
        <button type="button" className="knopf knopf--klein" onClick={beiKlick}>
          {knopf}
        </button>
      </span>
    </div>
  );

  return (
    <Seitenpanel titel={daten?.titel ?? 'Buchungen'} onSchliessen={onSchliessen} schwebend>
      {(ladefehler || fehler) && (
        <div className="karte__inhalt">
          <div className="hinweis hinweis--fehler" role="alert">
            {fehler ?? ladefehler}
          </div>
        </div>
      )}
      {daten && (
        <>
          <ul className="rechenweg" style={{ paddingTop: 8 }}>
            <li>
              <span>Plan</span>
              <span className="zahl" data-kennzahl={`${daten.schluessel}:plan`}>
                {daten.plan.text}
              </span>
            </li>
            <li>
              <span>Ist (gebucht)</span>
              <span className="zahl" data-kennzahl={`${daten.schluessel}:ist`}>
                {daten.ist.text}
              </span>
            </li>
            <li className="rechenweg__ergebnis">
              <span>Noch offen</span>
              <span className="zahl" data-kennzahl={`${daten.schluessel}:offen`}>
                {daten.offen.text}
              </span>
            </li>
          </ul>
          <div className="karte__inhalt" style={{ paddingTop: 0 }}>
            <span className="pille pille--neutral">{daten.stand}</span>
          </div>
          {meldung && (
            <div className="karte__inhalt" style={{ paddingTop: 0 }}>
              <div className="hinweis hinweis--info" role="status">
                {meldung}
              </div>
            </div>
          )}

          <h3 className="abschnitt-titel">
            {daten.budget ? 'Ausgaben, die das Budget verbrauchen' : 'Zugeordnete Buchungen'}
          </h3>
          {daten.zugeordnet.length === 0 && <p className="karte__leer">Noch keine Buchung zugeordnet.</p>}
          {daten.zugeordnet.map((b) =>
            zeile(b, 'Lösen', () => ausfuehren('plan_loesen', { umsatzId: b.umsatz_id })),
          )}

          {daten.moeglich.length > 0 && (
            <>
              <h3 className="abschnitt-titel">Buchungen ohne Zuordnung im selben Zeitraum</h3>
              {daten.moeglich.map((b) =>
                zeile(b, 'Zuordnen', () =>
                  ausfuehren('plan_zuordnen', { id: postenId, monat, umsatzId: b.umsatz_id }),
                ),
              )}
            </>
          )}
          <p className="vorschau-fuss">
            {daten.budget
              ? 'Ein Budget zählt alle Ausgaben seiner Kategorie auf seinem Konto. Was schon einen festen Planposten erfüllt, zählt hier nicht noch einmal.'
              : 'Die Automatik ordnet zu, wenn Konto, Betrag und Datum passen. Von Hand Gelöstes ordnet sie nicht wieder zu.'}
          </p>
        </>
      )}
    </Seitenpanel>
  );
}
