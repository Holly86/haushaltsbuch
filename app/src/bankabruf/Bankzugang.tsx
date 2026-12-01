// S3 · Bankabruf (FinTS) (docs/PLAN-SCHRITT-3.md). Nur dieses Arbeitspaket ändert diese Datei.
// Abschnitt im Seitenpanel eines Kontos (Einstellungen › Konten und Banken): Bankzugang einrichten,
// FinTS-Produktnummer eintragen (gilt für alle Konten), „Verbindung prüfen“. Geprüft wird nur im Kern.
import { useCallback, useEffect, useId, useState, type FormEvent } from 'react';
import { aufrufen, fehlertext } from '../api';
import { datenGeaendert } from '../ansicht';
import '../aufgaben/aufgaben.css';
import type { BankzugangAnsicht, BankzugangEingabe, BankzugangGespeichert } from '../vertrag/bankabruf';
import { AbrufDialog } from './AbrufDialog';
import './bankabruf.css';

/** Hat dieser Teil schon Inhalt? Erst auf true setzen, wenn er fertig ist. */
export const VERFUEGBAR = true;

type Meldung = { art: 'gut' | 'fehler' | 'achtung'; text: string };

export function Bankzugang({ kontoId }: { kontoId: number }) {
  const k = useId();
  const [ansicht, setAnsicht] = useState<BankzugangAnsicht | null>(null);
  const [werte, setWerte] = useState<BankzugangEingabe | null>(null);
  const [offen, setOffen] = useState(false);
  const [nummer, setNummer] = useState('');
  const [nummerAendern, setNummerAendern] = useState(false);
  const [meldung, setMeldung] = useState<Meldung | null>(null);
  const [pruefen, setPruefen] = useState(false);
  const [beschaeftigt, setBeschaeftigt] = useState(false);

  const uebernehmen = useCallback((a: BankzugangAnsicht) => {
    setAnsicht(a);
    setWerte(a.eingabe);
  }, []);

  useEffect(() => {
    let aktuell = true;
    setMeldung(null);
    setOffen(false);
    aufrufen('bankzugang_ansicht', { kontoId })
      .then((a) => {
        if (aktuell) uebernehmen(a);
      })
      .catch((grund: unknown) => {
        if (aktuell) setMeldung({ art: 'fehler', text: fehlertext(grund) });
      });
    return () => {
      aktuell = false;
    };
  }, [kontoId, uebernehmen]);

  if (!ansicht || !werte) {
    return meldung ? (
      <div className="hinweis hinweis--fehler" role="alert">
        {meldung.text}
      </div>
    ) : null;
  }

  const ausfuehren = (aufruf: Promise<BankzugangGespeichert>, danach?: () => void) => {
    setBeschaeftigt(true);
    setMeldung(null);
    aufruf
      .then((g) => {
        uebernehmen(g.ansicht);
        setMeldung({ art: 'gut', text: g.text });
        datenGeaendert();
        danach?.();
      })
      .catch((grund: unknown) => setMeldung({ art: 'fehler', text: fehlertext(grund) }))
      .finally(() => setBeschaeftigt(false));
  };

  const setze = <F extends keyof BankzugangEingabe>(feld: F, wert: string) =>
    setWerte((bisher) => (bisher ? { ...bisher, [feld]: wert } : bisher));

  const speichern = (ereignis: FormEvent) => {
    ereignis.preventDefault();
    ausfuehren(aufrufen('bankzugang_speichern', { kontoId, zugang: werte }), () => setOffen(false));
  };

  const nummerSpeichern = (ereignis: FormEvent) => {
    ereignis.preventDefault();
    const wert = nummer;
    setNummer('');
    ausfuehren(aufrufen('bankabruf_produktnummer_setzen', { kontoId, wert }), () => setNummerAendern(false));
  };

  const gewaehlt = ansicht.verfahren.find((v) => v.wert === werte.tan_verfahren) ?? null;
  const gesperrt = beschaeftigt || ansicht.nur_lesen;
  const bearbeiten = offen || !ansicht.eingerichtet;
  const feld = (name: keyof BankzugangEingabe, titel: string, hilfe: string, extra: Record<string, string> = {}) => (
    <label className="feld" htmlFor={`${k}-${name}`}>
      {titel}
      <input
        id={`${k}-${name}`}
        className="eingabe"
        autoComplete="off"
        spellCheck={false}
        value={werte[name]}
        onChange={(e) => setze(name, e.target.value)}
        aria-describedby={hilfe ? `${k}-${name}-hilfe` : undefined}
        {...extra}
      />
      {hilfe && (
        <span id={`${k}-${name}-hilfe`} className="feld__hilfe">
          {hilfe}
        </span>
      )}
    </label>
  );

  return (
    <section className="ba-zugang" aria-labelledby={`${k}-titel`} data-bankzugang={kontoId}>
      <h3 id={`${k}-titel`}>Bankzugang (FinTS)</h3>
      <p className="feld__hilfe" data-bankzugang-stand>
        {ansicht.stand}
        {ansicht.eingerichtet && <> · {ansicht.zuletzt}</>}
      </p>

      {/* Produktnummer: einmal je Haushalt, gilt für alle Konten. */}
      {!ansicht.produktnummer_eingetragen || nummerAendern ? (
        <form className="ba-zugang__nummer" onSubmit={nummerSpeichern} noValidate data-produktnummer>
          {!ansicht.produktnummer_eingetragen && (
            <p className="hinweis hinweis--info">{ansicht.produktnummer_erklaerung}</p>
          )}
          <label className="feld" htmlFor={`${k}-nummer`}>
            FinTS-Produktnummer (für alle Konten)
            <input
              id={`${k}-nummer`}
              className="eingabe"
              type="password"
              autoComplete="off"
              spellCheck={false}
              value={nummer}
              onChange={(e) => setNummer(e.target.value)}
            />
          </label>
          <div className="formular__knoepfe">
            {nummerAendern && (
              <button type="button" className="knopf" onClick={() => setNummerAendern(false)}>
                Abbrechen
              </button>
            )}
            <button type="submit" className="knopf knopf--dunkel" disabled={gesperrt}>
              Produktnummer speichern
            </button>
          </div>
        </form>
      ) : (
        <div className="ba-zugang__zeile">
          <span>
            FinTS-Produktnummer: <span className="pille pille--gut">eingetragen</span>
          </span>
          <button type="button" className="knopf knopf--klein" disabled={gesperrt} onClick={() => setNummerAendern(true)}>
            Ändern
          </button>
        </div>
      )}

      {bearbeiten ? (
        <form className="formular" onSubmit={speichern} noValidate data-bankzugang-formular>
          <div className="formular__reihe">
            {feld('blz', 'Bankleitzahl', '', { inputMode: 'numeric', placeholder: '8 Ziffern' })}
            {feld('benutzerkennung', 'Benutzerkennung', '', { placeholder: 'Anmeldename fürs Online-Banking' })}
          </div>
          {feld(
            'adresse',
            'FinTS-Adresse der Bank',
            'Steht auf den Seiten der Bank zum Online-Banking mit Finanzsoftware (HBCI/FinTS, PIN/TAN). Beginnt mit https://',
            { placeholder: 'https://…' },
          )}
          <label className="feld" htmlFor={`${k}-verfahren`}>
            TAN-Verfahren
            <select
              id={`${k}-verfahren`}
              className="auswahl"
              value={werte.tan_verfahren}
              disabled={ansicht.verfahren.length === 0}
              onChange={(e) => setze('tan_verfahren', e.target.value)}
            >
              <option value="">
                {ansicht.verfahren.length === 0 ? 'erst nach „Verbindung prüfen“' : 'bitte wählen'}
              </option>
              {ansicht.verfahren.map((v) => (
                <option key={v.wert} value={v.wert}>
                  {v.text}
                </option>
              ))}
            </select>
          </label>
          {gewaehlt?.medium_noetig &&
            feld('tan_medium', 'Name des TAN-Geräts', 'Die Bank will wissen, welches Gerät die TAN bekommt – so, wie es in der Banking-App heißt.')}
          <label className="feld" htmlFor={`${k}-konto`}>
            Konto bei der Bank
            <select
              id={`${k}-konto`}
              className="auswahl"
              value={werte.bank_iban}
              disabled={ansicht.bank_konten.length === 0}
              onChange={(e) => setze('bank_iban', e.target.value)}
            >
              <option value="">IBAN dieses Kontos</option>
              {ansicht.bank_konten.map((b) => (
                <option key={b.wert} value={b.wert}>
                  {b.text}
                </option>
              ))}
            </select>
          </label>
          <div className="formular__knoepfe">
            {ansicht.eingerichtet && (
              <button
                type="button"
                className="knopf"
                onClick={() => {
                  setWerte(ansicht.eingabe);
                  setOffen(false);
                }}
              >
                Abbrechen
              </button>
            )}
            <button type="submit" className="knopf knopf--dunkel" disabled={gesperrt}>
              Bankzugang speichern
            </button>
          </div>
        </form>
      ) : (
        <div className="ba-zugang__kurz">
          <dl className="ba-zugang__liste">
            <dt>Bankleitzahl</dt>
            <dd>{ansicht.eingabe.blz}</dd>
            <dt>FinTS-Adresse</dt>
            <dd>{ansicht.eingabe.adresse}</dd>
            <dt>Benutzerkennung</dt>
            <dd>{ansicht.eingabe.benutzerkennung}</dd>
            <dt>TAN-Verfahren</dt>
            <dd>{gewaehlt?.text ?? 'noch nicht gewählt'}</dd>
          </dl>
          <div className="formular__knoepfe formular__knoepfe--links">
            <button
              type="button"
              className="knopf"
              disabled={gesperrt || !ansicht.produktnummer_eingetragen}
              onClick={() => setPruefen(true)}
            >
              Verbindung prüfen
            </button>
            <button type="button" className="knopf" disabled={gesperrt} onClick={() => setOffen(true)}>
              Ändern
            </button>
            <button
              type="button"
              className="knopf"
              disabled={gesperrt}
              onClick={() => ausfuehren(aufrufen('bankzugang_entfernen', { kontoId }))}
            >
              Bankzugang entfernen
            </button>
          </div>
        </div>
      )}

      <p className="feld__hilfe">{ansicht.hinweis}</p>

      <div role="status" aria-live="polite">
        {meldung && (
          <div className={`hinweis hinweis--${meldung.art}`} data-meldung={meldung.art}>
            {meldung.text}
          </div>
        )}
      </div>

      {pruefen && (
        <AbrufDialog
          anmeldungen={[{ kontoId, titel: 'Verbindung prüfen', text: `PIN für ${ansicht.eingabe.benutzerkennung}` }]}
          nurPruefen
          onFertig={([bericht]) => {
            setPruefen(false);
            if (bericht) setMeldung({ art: bericht.erfolg ? 'gut' : 'achtung', text: bericht.text });
            aufrufen('bankzugang_ansicht', { kontoId })
              .then((a) => {
                uebernehmen(a);
                setOffen(a.verfahren.length > 0 && a.eingabe.tan_verfahren === '');
              })
              .catch((grund: unknown) => setMeldung({ art: 'fehler', text: fehlertext(grund) }));
            datenGeaendert();
          }}
          onAbbruch={() => setPruefen(false)}
        />
      )}
    </section>
  );
}
