// S3 · Bankabruf (FinTS) (docs/PLAN-SCHRITT-3.md). Nur dieses Arbeitspaket ändert diese Datei.
// Abschnitt im Konto-Dialog (System › Konten und Banken): Bankzugang einrichten, „Verbindung prüfen“.
// Schritt 6 (R1): aufklappbarer Abschnitt, nur wenn der Zugang „FinTS direkt“ gewählt ist – oder schon ein
// Bankzugang eingerichtet ist (der Abruf benutzt ihn sonst weiter; hier lässt er sich entfernen).
// Offen, solange noch etwas einzurichten ist.
// Die FinTS-Produktnummer (gilt für alle Konten) steht unter System › Anbindungen › Bank; hier nur ihr Stand.
// Geprüft wird nur im Kern.
import { useCallback, useEffect, useId, useState, type FormEvent } from 'react';
import { aufrufen, fehlertext } from '../api';
import { datenGeaendert } from '../ansicht';
import '../aufgaben/aufgaben.css';
import type { BankzugangAnsicht, BankzugangEingabe, BankzugangGespeichert } from '../vertrag/bankabruf';
import { springen } from '../springen';
import { Abschnitt } from '../teile/Abschnitt';
import { AbrufDialog } from './AbrufDialog';
import './bankabruf.css';

/** Hat dieser Teil schon Inhalt? Erst auf true setzen, wenn er fertig ist. */
export const VERFUEGBAR = true;

type Meldung = { art: 'gut' | 'fehler' | 'achtung'; text: string };

interface Eigenschaften {
  kontoId: number;
  /** Ist im Konto gerade der Zugang „FinTS direkt“ gewählt? Ohne Angabe: ja. */
  gewaehlt?: boolean;
}

export function Bankzugang({ kontoId, gewaehlt: zugangGewaehlt = true }: Eigenschaften) {
  const k = useId();
  const [ansicht, setAnsicht] = useState<BankzugangAnsicht | null>(null);
  const [werte, setWerte] = useState<BankzugangEingabe | null>(null);
  const [offen, setOffen] = useState(false);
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
    return meldung && zugangGewaehlt ? (
      <div className="hinweis hinweis--fehler" role="alert">
        {meldung.text}
      </div>
    ) : null;
  }
  if (!zugangGewaehlt && !ansicht.eingerichtet) return null;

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
    <Abschnitt
      titel="Bankzugang (FinTS)"
      flach
      offen={!ansicht.eingerichtet || !ansicht.produktnummer_eingetragen}
      status={
        <span className={`pille pille--${ansicht.eingerichtet ? 'gut' : 'neutral'}`} data-bankzugang-zustand>
          {ansicht.eingerichtet ? 'eingerichtet' : 'nicht eingerichtet'}
        </span>
      }
      kurz={ansicht.stand}
      merkmale={{ 'data-bankzugang': String(kontoId) }}
    >
    <div className="ba-zugang">
      {!zugangGewaehlt && (
        <div className="hinweis hinweis--info" data-hinweis="bankzugang-ohne-fints">
          Als Zugang ist nicht „FinTS direkt“ gewählt, der Bankzugang ist aber noch eingerichtet und wird beim
          Abruf weiter benutzt. Wird er nicht mehr gebraucht: „Bankzugang entfernen“.
        </div>
      )}
      <p className="feld__hilfe" data-bankzugang-stand>
        {ansicht.stand}
        {ansicht.eingerichtet && <> · {ansicht.zuletzt}</>}
      </p>

      {/* V6: Die Produktnummer gilt für alle Konten und wird unter System › Anbindungen › Bank eingetragen. */}
      <div className="ba-zugang__zeile" data-produktnummer>
        <span>
          FinTS-Produktnummer:{' '}
          <span className={`pille pille--${ansicht.produktnummer_eingetragen ? 'gut' : 'neutral'}`}>
            {ansicht.produktnummer_eingetragen ? 'eingetragen' : 'fehlt'}
          </span>
        </span>
        <button
          type="button"
          className="knopf knopf--klein"
          onClick={() => springen({ seite: 'ki', reiter: 'bank', id: null })}
        >
          {ansicht.produktnummer_eingetragen ? 'Anbindungen › Bank →' : 'Eintragen unter Anbindungen › Bank →'}
        </button>
      </div>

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
            feld(
              'tan_medium',
              'Name des TAN-Geräts',
              'Die Bank will wissen, welches Gerät die TAN bekommt – so, wie es in der Banking-App heißt.',
            )}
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
    </div>
    </Abschnitt>
  );
}
