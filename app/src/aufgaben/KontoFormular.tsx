// AP4 · Formular für ein Konto: im Dialog von System › Konten und Banken und im Dialog „+ Neu › Konto“.
// Gespeichert und geprüft wird nur im Kern.
//
// Schritt 6 (R1): Enter in einem Feld schickt das Formular nicht ab (man tippt z. B. gerade ein Datum);
// angelegt wird nur mit dem Knopf (oder Strg + Enter). Ein Fehler wird ins Bild geholt. Mit `rahmen`
// stellt der Aufrufer Felder und Knöpfe selbst in einen Dialog (Knöpfe in dessen Fußleiste).
import { useEffect, useId, useRef, useState, type FormEvent, type KeyboardEvent, type ReactNode } from 'react';
import { aufrufen, fehlertext } from '../api';
import { datenGeaendert } from '../ansicht';
import { DatumFeld } from '../teile/DatumFeld';
import type { KontenVerwaltung, KontoEingabe } from '../vertrag/aufgaben';
import './aufgaben.css';
import { Rueckfrage } from './Rueckfrage';

/** Zugänge, deren Abruf im Konto selbst eingerichtet wird. */
const MIT_EINRICHTUNG = new Set(['fints', 'psd2']);

interface Teile {
  /** Die Felder (mit Fehler und Rückfrage). */
  formular: ReactNode;
  /** „Abbrechen“ und der Hauptknopf, für die Fußleiste des Dialogs. */
  knoepfe: ReactNode;
  /** Die Werte, wie sie gerade im Formular stehen (z. B. der gewählte Zugang). */
  werte: KontoEingabe;
}

interface Eigenschaften {
  verwaltung: KontenVerwaltung;
  /** null = neues Konto */
  id: number | null;
  start: KontoEingabe;
  /** Nach erfolgreichem Speichern: fertiger Satz aus dem Kern und die Id des Kontos. */
  onGespeichert: (text: string, id: number | null, werte: KontoEingabe) => void;
  /** Beschriftung und Aktion des linken Knopfs („Abbrechen“ oder „Zurück“). */
  zurueckText?: string;
  onZurueck: () => void;
  /** Ohne Angabe stehen die Knöpfe unter den Feldern (im Dialog „+ Neu“ als Fußleiste angeheftet). */
  rahmen?: (teile: Teile) => ReactNode;
}

export function KontoFormular({
  verwaltung,
  id,
  start,
  onGespeichert,
  zurueckText = 'Abbrechen',
  onZurueck,
  rahmen,
}: Eigenschaften) {
  const k = useId();
  const formId = `${k}-formular`;
  const [werte, setWerte] = useState<KontoEingabe>(start);
  const [fehler, setFehler] = useState<string | null>(null);
  const [rueckfrage, setRueckfrage] = useState<string | null>(null);
  const [beschaeftigt, setBeschaeftigt] = useState(false);
  const fehlerFeld = useRef<HTMLDivElement>(null);

  // Ein Fehler steht unter den Feldern; liegt er außerhalb des Bildes, wird er hergeholt.
  useEffect(() => {
    if (fehler) fehlerFeld.current?.scrollIntoView({ block: 'nearest' });
  }, [fehler]);

  const setze = <F extends keyof KontoEingabe>(feld: F, wert: KontoEingabe[F]) =>
    setWerte((bisher) => ({ ...bisher, [feld]: wert }));

  const zugang = verwaltung.zugaenge.find((z) => z.wert === werte.zugang) ?? null;

  const speichern = (bestaetigt: boolean) => {
    if (beschaeftigt) return;
    setBeschaeftigt(true);
    setFehler(null);
    aufrufen('konto_speichern', { id, konto: werte, bestaetigt })
      .then((ergebnis) => {
        if (ergebnis.rueckfrage) {
          setRueckfrage(ergebnis.rueckfrage);
          return;
        }
        setRueckfrage(null);
        datenGeaendert();
        onGespeichert(ergebnis.text, ergebnis.id, werte);
      })
      .catch((grund: unknown) => {
        setRueckfrage(null);
        setFehler(fehlertext(grund));
      })
      .finally(() => setBeschaeftigt(false));
  };

  const absenden = (ereignis: FormEvent) => {
    ereignis.preventDefault();
    speichern(false);
  };

  // Enter in einem Eingabefeld schickt nicht ab – nur der Knopf oder Strg + Enter.
  const tasten = (ereignis: KeyboardEvent<HTMLFormElement>) => {
    if (ereignis.key !== 'Enter' || !(ereignis.target instanceof HTMLInputElement)) return;
    ereignis.preventDefault();
    if (ereignis.ctrlKey || ereignis.metaKey) ereignis.currentTarget.requestSubmit();
  };

  const feld = (name: keyof KontoEingabe, titel: string, extra: Record<string, string> = {}) => (
    <label className="feld" htmlFor={`${k}-${name}`}>
      {titel}
      <input
        id={`${k}-${name}`}
        className="eingabe"
        autoComplete="off"
        value={String(werte[name])}
        onChange={(e) => setze(name, e.target.value)}
        {...extra}
      />
    </label>
  );

  const auswahl = (name: keyof KontoEingabe, titel: string, wahlen: { wert: string; text: string }[]) => (
    <label className="feld" htmlFor={`${k}-${name}`}>
      {titel}
      <select
        id={`${k}-${name}`}
        className="auswahl"
        value={String(werte[name])}
        onChange={(e) => setze(name, e.target.value)}
      >
        {wahlen.map((w) => (
          <option key={w.wert} value={w.wert}>
            {w.text}
          </option>
        ))}
      </select>
    </label>
  );

  const formular = (
    <form id={formId} className="formular" onSubmit={absenden} onKeyDown={tasten} noValidate data-konto-formular>
      <div className="formular__reihe">
        {feld('name', 'Name', { placeholder: 'z. B. Girokonto Tom' })}
        {feld('bank', 'Bank', { placeholder: 'z. B. Sparkasse' })}
      </div>
      <label className="feld" htmlFor={`${k}-iban`}>
        IBAN
        <input
          id={`${k}-iban`}
          className="eingabe"
          autoComplete="off"
          spellCheck={false}
          placeholder="leer lassen, wenn es keine gibt"
          value={werte.iban}
          onChange={(e) => setze('iban', e.target.value)}
        />
        <span className="feld__hilfe">Über die IBAN findet der Eingang Kontoauszüge und Exporte zu diesem Konto.</span>
      </label>
      <div className="formular__reihe">
        {auswahl('art', 'Art', verwaltung.arten)}
        {auswahl('besitzer', 'Besitzer', verwaltung.besitzer)}
        {auswahl('waehrung', 'Währung', verwaltung.waehrungen)}
      </div>
      <label className="feld" htmlFor={`${k}-zugang`}>
        Zugang
        <select
          id={`${k}-zugang`}
          className="auswahl"
          value={werte.zugang}
          aria-describedby={`${k}-zugang-erklaerung`}
          onChange={(e) => setze('zugang', e.target.value)}
        >
          {verwaltung.zugaenge.map((z) => (
            <option key={z.wert} value={z.wert}>
              {z.text}
            </option>
          ))}
        </select>
        <span
          id={`${k}-zugang-erklaerung`}
          className={zugang?.folgt ? 'hinweis hinweis--info' : 'feld__hilfe'}
          data-hinweis={zugang?.folgt ? 'abruf-folgt' : undefined}
        >
          {zugang?.erklaerung}
          {id === null && MIT_EINRICHTUNG.has(werte.zugang) && (
            <> Eingerichtet wird der Abruf nach dem Anlegen im Konto selbst.</>
          )}
        </span>
      </label>
      <div className="formular__reihe">
        <label className="feld" htmlFor={`${k}-anfangsdatum`}>
          Anfangsdatum
          <DatumFeld id={`${k}-anfangsdatum`} wert={werte.anfangsdatum} onWert={(w) => setze('anfangsdatum', w)} />
        </label>
        <label className="feld" htmlFor={`${k}-anfangssaldo`}>
          Anfangssaldo
          <span className="betragsfeld">
            <input
              id={`${k}-anfangssaldo`}
              className="eingabe"
              inputMode="decimal"
              autoComplete="off"
              value={werte.anfangssaldo}
              onChange={(e) => setze('anfangssaldo', e.target.value)}
            />
            <span className="betragsfeld__einheit" aria-hidden="true">
              €
            </span>
          </span>
        </label>
      </div>
      <span className="feld__hilfe">
        Anfangssaldo = Kontostand am Ende des Anfangsdatums laut Bank. Alle späteren Stände bauen darauf auf.
      </span>
      <label className="haken">
        <input
          type="checkbox"
          checked={werte.haushaltskonto}
          onChange={(e) => setze('haushaltskonto', e.target.checked)}
        />
        <span>
          Haushaltskonto
          <span className="feld__hilfe haken__hilfe">
            Zählt zum Geld des Haushalts (nicht bei Konten, die nur durchgereicht werden).
          </span>
        </span>
      </label>

      {fehler && (
        <div className="hinweis hinweis--fehler" role="alert" ref={fehlerFeld}>
          {fehler}
        </div>
      )}

      {rueckfrage && (
        <Rueckfrage
          titel="Kontostände ändern sich"
          text={rueckfrage}
          ja="Trotzdem speichern"
          onJa={() => speichern(true)}
          onAbbrechen={() => setRueckfrage(null)}
        />
      )}
    </form>
  );

  const knoepfe = (
    <>
      <button type="button" className="knopf" onClick={onZurueck}>
        {zurueckText}
      </button>
      <button type="submit" form={formId} className="knopf knopf--haupt" disabled={beschaeftigt}>
        {id === null ? 'Konto anlegen' : 'Änderungen speichern'}
      </button>
    </>
  );

  if (rahmen) return <>{rahmen({ formular, knoepfe, werte })}</>;

  return (
    <div className="konto-formular">
      {formular}
      {/* Im Dialog „+ Neu“ als Fußleiste unten angeheftet (aufgaben.css). */}
      <div className="formular__knoepfe formular__knoepfe--fuss">{knoepfe}</div>
    </div>
  );
}
