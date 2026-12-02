// AP4 · Formular für ein Konto: im Seitenpanel von Einstellungen › Konten und Banken
// und im Dialog „+ Neu › Konto“. Gespeichert und geprüft wird nur im Kern.
import { useId, useState, type FormEvent } from 'react';
import { aufrufen, fehlertext } from '../api';
import { datenGeaendert } from '../ansicht';
import type { KontenVerwaltung, KontoEingabe } from '../vertrag/aufgaben';
import './aufgaben.css';
import { Rueckfrage } from './Rueckfrage';

interface Eigenschaften {
  verwaltung: KontenVerwaltung;
  /** null = neues Konto */
  id: number | null;
  start: KontoEingabe;
  onGespeichert: (text: string, id: number | null) => void;
  /** Beschriftung und Aktion des linken Knopfs („Abbrechen“ oder „Zurück“). */
  zurueckText?: string;
  onZurueck: () => void;
}

export function KontoFormular({ verwaltung, id, start, onGespeichert, zurueckText = 'Abbrechen', onZurueck }: Eigenschaften) {
  const k = useId();
  const [werte, setWerte] = useState<KontoEingabe>(start);
  const [fehler, setFehler] = useState<string | null>(null);
  const [rueckfrage, setRueckfrage] = useState<string | null>(null);
  const [beschaeftigt, setBeschaeftigt] = useState(false);

  const setze = <F extends keyof KontoEingabe>(feld: F, wert: KontoEingabe[F]) =>
    setWerte((bisher) => ({ ...bisher, [feld]: wert }));

  const zugang = verwaltung.zugaenge.find((z) => z.wert === werte.zugang) ?? null;

  const speichern = (bestaetigt: boolean) => {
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
        onGespeichert(ergebnis.text, ergebnis.id);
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

  return (
    <form className="formular" onSubmit={absenden} noValidate data-konto-formular>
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
        </span>
      </label>
      <div className="formular__reihe">
        <label className="feld" htmlFor={`${k}-anfangsdatum`}>
          Anfangsdatum
          <input
            id={`${k}-anfangsdatum`}
            className="eingabe"
            autoComplete="off"
            placeholder="TT.MM.JJJJ"
            value={werte.anfangsdatum}
            onChange={(e) => setze('anfangsdatum', e.target.value)}
          />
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
        <div className="hinweis hinweis--fehler" role="alert">
          {fehler}
        </div>
      )}

      {/* Im Dialog als Fußleiste unten angeheftet (aufgaben.css). */}
      <div className="formular__knoepfe formular__knoepfe--fuss">
        <button type="button" className="knopf" onClick={onZurueck}>
          {zurueckText}
        </button>
        <button type="submit" className="knopf knopf--haupt" disabled={beschaeftigt}>
          {id === null ? 'Konto anlegen' : 'Änderungen speichern'}
        </button>
      </div>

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
}
