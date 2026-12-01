// V6 · System › Anbindungen › Bank: Grundeinstellung für den Bankabruf, die für alle Konten gilt
// (FinTS-Produktnummer). Der Zugang je Konto (Bankleitzahl, Benutzerkennung, PSD2-Dienst) bleibt
// im Konto-Dialog unter System › Konten und Banken. Die Nummer wird nur hingeschickt, nie angezeigt.
import { useCallback, useEffect, useState } from 'react';
import { aufrufen, fehlertext } from '../api';
import { datenGeaendert, useAnsicht } from '../ansicht';
import { Angabe, FormDialog } from '../einstellungen/FormDialog';
import '../einstellungen/einstellungen.css';
import { springen } from '../springen';
import { Abschnitt } from '../teile/Abschnitt';
import { Hilfe } from '../teile/Hilfe';
import type { BankzugangAnsicht } from '../vertrag/bankabruf';

export function BankAnbindung({ offen = false }: { offen?: boolean }) {
  const konten = useAnsicht('konten_verwaltung');
  // Die Befehle zur Produktnummer antworten mit der Ansicht eines Kontos; die Nummer selbst gilt für alle.
  const kontoId = konten.daten?.konten.find((k) => k.aktiv)?.id ?? konten.daten?.konten[0]?.id ?? null;
  const [ansicht, setAnsicht] = useState<BankzugangAnsicht | null>(null);
  const [fehler, setFehler] = useState<string | null>(null);
  const [meldung, setMeldung] = useState<string | null>(null);
  const [dialog, setDialog] = useState(false);
  const [beschaeftigt, setBeschaeftigt] = useState(false);

  const laden = useCallback(() => {
    if (kontoId === null) return;
    aufrufen('bankzugang_ansicht', { kontoId }).then(setAnsicht, (grund: unknown) => setFehler(fehlertext(grund)));
  }, [kontoId]);

  useEffect(laden, [laden]);

  const setzen = (wert: string) => {
    if (kontoId === null) return;
    setBeschaeftigt(true);
    setFehler(null);
    setMeldung(null);
    aufrufen('bankabruf_produktnummer_setzen', { kontoId, wert })
      .then((g) => {
        setAnsicht(g.ansicht);
        setMeldung(g.text);
        setDialog(false);
        datenGeaendert();
      })
      .catch((grund: unknown) => setFehler(fehlertext(grund)))
      .finally(() => setBeschaeftigt(false));
  };

  const eingetragen = ansicht?.produktnummer_eingetragen ?? false;
  const gesperrt = beschaeftigt || (ansicht?.nur_lesen ?? true);

  return (
    <Abschnitt
      titel="Bank"
      merken={offen ? undefined : 'anbindungen.bank'}
      offen={offen}
      status={
        ansicht && (
          <span className={`pille pille--${eingetragen ? 'gut' : 'neutral'}`} data-produktnummer-zustand>
            {eingetragen ? 'Produktnummer eingetragen' : 'Produktnummer fehlt'}
          </span>
        )
      }
      kurz="Grundeinstellung für den Bankabruf per FinTS; der Zugang je Konto steht im Konto"
      merkmale={{ 'aria-label': 'Bank', 'data-anbindung': 'bank' }}
    >
      {konten.daten && kontoId === null && (
        <p className="karte__inhalt klein">
          Noch kein Konto angelegt. Die Produktnummer lässt sich eintragen, sobald es ein Konto gibt (System › Konten
          und Banken).
        </p>
      )}
      {ansicht && (
        <>
          {!eingetragen && (
            <div className="karte__inhalt" style={{ paddingBottom: 0 }}>
              <p className="hinweis hinweis--info">{ansicht.produktnummer_erklaerung}</p>
            </div>
          )}
          <Angabe
            name={
              <>
                FinTS-Produktnummer{' '}
                <Hilfe titel="FinTS-Produktnummer">{ansicht.produktnummer_erklaerung}</Hilfe>
              </>
            }
            knopf={
              <button type="button" className="knopf" disabled={gesperrt} onClick={() => setDialog(true)}>
                {eingetragen ? 'Ändern' : 'Eintragen'}
                <span className="nur-vorlesen"> FinTS-Produktnummer</span>
              </button>
            }
            merkmale={{ 'data-produktnummer': '' }}
          >
            <span className={`pille pille--${eingetragen ? 'gut' : 'neutral'}`}>
              {eingetragen ? 'eingetragen' : 'nicht eingetragen'}
            </span>
            <span className="angabe__notiz">Gilt für alle Konten. Ohne sie ist kein Bankabruf per FinTS möglich.</span>
          </Angabe>
        </>
      )}
      <Angabe
        name="Zugang je Konto"
        knopf={
          <button
            type="button"
            className="knopf"
            onClick={() => springen({ seite: 'einstellungen', reiter: 'konten-und-banken', id: null })}
          >
            Zu Konten und Banken →
          </button>
        }
      >
        <strong>Im Konto</strong>
        <span className="angabe__notiz">
          Bankleitzahl, FinTS-Adresse, Benutzerkennung und der Abruf über einen PSD2-Dienst stehen je Konto im
          Konto-Dialog.
        </span>
      </Angabe>
      <div role="status" aria-live="polite">
        {(meldung || (fehler && !dialog)) && (
          <div className="karte__inhalt" style={{ paddingTop: 0 }}>
            {meldung && (
              <div className="hinweis hinweis--gut" data-meldung="gut">
                {meldung}
              </div>
            )}
            {fehler && !dialog && (
              <div className="hinweis hinweis--fehler" role="alert">
                {fehler}
              </div>
            )}
          </div>
        )}
      </div>
      {dialog && (
        <NummerDialog
          eingetragen={eingetragen}
          gesperrt={gesperrt}
          fehler={fehler}
          onSetzen={setzen}
          onSchliessen={() => {
            setFehler(null);
            setDialog(false);
          }}
        />
      )}
    </Abschnitt>
  );
}

interface DialogEigenschaften {
  eingetragen: boolean;
  gesperrt: boolean;
  fehler: string | null;
  onSetzen: (wert: string) => void;
  onSchliessen: () => void;
}

function NummerDialog({ eingetragen, gesperrt, fehler, onSetzen, onSchliessen }: DialogEigenschaften) {
  const [nummer, setNummer] = useState('');
  return (
    <FormDialog
      titel="FinTS-Produktnummer"
      untertitel="gilt für alle Konten"
      onSchliessen={onSchliessen}
      onSpeichern={() => onSetzen(nummer)}
      speichernText="Produktnummer speichern"
      gesperrt={gesperrt || nummer.trim() === ''}
      fehler={fehler}
      weitere={
        eingetragen && (
          <button type="button" className="knopf" disabled={gesperrt} onClick={() => onSetzen('')}>
            Entfernen
          </button>
        )
      }
    >
      <div className="feld">
        <label htmlFor="fints-produktnummer">FinTS-Produktnummer (für alle Konten)</label>
        <input
          id="fints-produktnummer"
          className="eingabe"
          type="password"
          autoComplete="off"
          spellCheck={false}
          value={nummer}
          onChange={(e) => setNummer(e.target.value)}
        />
        <small className="sy-hinweis">Liegt nur verschlüsselt in der Haushaltsdatei und wird nirgends angezeigt.</small>
      </div>
    </FormDialog>
  );
}
