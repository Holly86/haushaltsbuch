// AP4 · Formular für ein Konto: im Dialog von System › Konten und Banken und im Dialog „+ Neu › Konto“.
// Gespeichert und geprüft wird nur im Kern.
//
// Schritt 6 (R1): Enter in einem Feld schickt das Formular nicht ab (man tippt z. B. gerade ein Datum);
// angelegt wird nur mit dem Knopf (oder Strg + Enter). Ein Fehler wird ins Bild geholt. Mit `rahmen`
// stellt der Aufrufer Felder und Knöpfe selbst in einen Dialog (Knöpfe in dessen Fußleiste).
//
// Schritt 7 · B: Bei Art „Kreditkarte“ steht statt der IBAN die Kartennummer im Formular (der Kern
// prüft und speichert sie nur maskiert). Ein eigenes Bild je Konto wird hier gewählt, auf 96 px
// verkleinert und mit „Konto anlegen“/„Änderungen speichern“ gespeichert.
import { useEffect, useId, useRef, useState, type FormEvent, type KeyboardEvent, type ReactNode } from 'react';
import { aufrufen, fehlertext } from '../api';
import { datenGeaendert } from '../ansicht';
import { Bankzeichen } from '../teile/Bankzeichen';
import { DatumFeld } from '../teile/DatumFeld';
import { Hilfe } from '../teile/Hilfe';
import type { KontenVerwaltung, KontoEingabe } from '../vertrag/aufgaben';
import './aufgaben.css';
import { Rueckfrage } from './Rueckfrage';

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

/** Kantenlänge, auf die ein eigenes Bild verkleinert wird. */
const BILD_PX = 96;

/** Verkleinert ein Bild auf 96 × 96 px (Mitte, quadratisch) und liefert es als PNG-`data:`-Adresse. */
function bildVerkleinern(datei: File): Promise<string> {
  return new Promise((fertig, fehler) => {
    const adresse = URL.createObjectURL(datei);
    const bild = new Image();
    bild.onload = () => {
      URL.revokeObjectURL(adresse);
      const seite = Math.min(bild.naturalWidth, bild.naturalHeight);
      const leinwand = document.createElement('canvas');
      leinwand.width = BILD_PX;
      leinwand.height = BILD_PX;
      const zeichnen = leinwand.getContext('2d');
      if (!zeichnen || seite === 0) {
        fehler(new Error('leer'));
        return;
      }
      zeichnen.imageSmoothingQuality = 'high';
      zeichnen.drawImage(
        bild,
        (bild.naturalWidth - seite) / 2,
        (bild.naturalHeight - seite) / 2,
        seite,
        seite,
        0,
        0,
        BILD_PX,
        BILD_PX,
      );
      fertig(leinwand.toDataURL('image/png'));
    };
    bild.onerror = () => {
      URL.revokeObjectURL(adresse);
      fehler(new Error('kein Bild'));
    };
    bild.src = adresse;
  });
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
  // Schritt 10 · C: Ein neues Konto beginnt am einfachsten mit dem Stand von heute laut Bank
  // (zugleich erster Abgleich); der Anfangssaldo zu einem früheren Tag bleibt als zweiter Weg.
  const [beginn, setBeginn] = useState<'heute' | 'frueher'>('heute');
  const [standHeute, setStandHeute] = useState('');
  const mitStandHeute = id === null && beginn === 'heute';

  // Ein Fehler steht unter den Feldern; liegt er außerhalb des Bildes, wird er hergeholt.
  useEffect(() => {
    if (fehler) fehlerFeld.current?.scrollIntoView({ block: 'nearest' });
  }, [fehler]);

  const setze = <F extends keyof KontoEingabe>(feld: F, wert: KontoEingabe[F]) =>
    setWerte((bisher) => ({ ...bisher, [feld]: wert }));

  const zugang = verwaltung.zugaenge.find((z) => z.wert === werte.zugang) ?? null;
  const kreditkarte = werte.art === 'kreditkarte';
  const bildWahl = useRef<HTMLInputElement>(null);

  const bildGewaehlt = (datei: File | undefined) => {
    if (!datei) return;
    setFehler(null);
    bildVerkleinern(datei)
      .then((adresse) => setze('bild', adresse))
      .catch(() => setFehler('Dieses Bild ließ sich nicht öffnen. Bitte ein PNG-, JPEG- oder WebP-Bild wählen.'));
  };

  const speichern = (bestaetigt: boolean) => {
    if (beschaeftigt) return;
    setBeschaeftigt(true);
    setFehler(null);
    // Ohne Stand (noch unbekannt) beginnt das Konto wie bisher heute mit 0,00 €; der Abgleich folgt später.
    const auftrag = mitStandHeute && standHeute.trim() !== ''
      ? aufrufen('konto_anlegen_mit_stand', { konto: werte, stand: standHeute })
      : aufrufen('konto_speichern', { id, konto: werte, bestaetigt });
    auftrag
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
      <div className="formular__reihe">
        {auswahl('art', 'Art', verwaltung.arten)}
        {auswahl('besitzer', 'Besitzer', verwaltung.besitzer)}
        {auswahl('waehrung', 'Währung', verwaltung.waehrungen)}
      </div>
      {kreditkarte && (
        <label className="feld" htmlFor={`${k}-kartennummer`}>
          Kartennummer
          <input
            id={`${k}-kartennummer`}
            className="eingabe"
            autoComplete="off"
            spellCheck={false}
            inputMode="numeric"
            placeholder="z. B. 5100 00XX XXXX 4711 wie auf der Abrechnung"
            value={werte.kartennummer}
            onChange={(e) => setze('kartennummer', e.target.value)}
            data-feld="kartennummer"
          />
          <span className="feld__hilfe">
            Gespeichert werden nur die ersten sechs und die letzten vier Ziffern. Über die Endziffern findet der Eingang
            Abrechnungen und Exporte dieser Karte.
          </span>
        </label>
      )}
      <label className="feld" htmlFor={`${k}-iban`}>
        {kreditkarte ? 'IBAN (nur, wenn die Karte ein eigenes Konto hat)' : 'IBAN'}
        <input
          id={`${k}-iban`}
          className="eingabe"
          autoComplete="off"
          spellCheck={false}
          placeholder="leer lassen, wenn es keine gibt"
          value={werte.iban}
          onChange={(e) => setze('iban', e.target.value)}
          data-feld="iban"
        />
        {!kreditkarte && (
          <span className="feld__hilfe">Über die IBAN findet der Eingang Kontoauszüge und Exporte zu diesem Konto.</span>
        )}
      </label>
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
      {id === null && (
        <fieldset className="umschalter" data-konto-beginn={beginn}>
          <legend>Womit beginnt das Konto?</legend>
          <div className="umschalter__flaeche">
            <label className="umschalter__wahl">
              <input
                type="radio"
                name={`${k}-beginn`}
                checked={beginn === 'heute'}
                onChange={() => setBeginn('heute')}
              />
              <span>Stand heute laut Bank</span>
            </label>
            <label className="umschalter__wahl">
              <input
                type="radio"
                name={`${k}-beginn`}
                checked={beginn === 'frueher'}
                onChange={() => setBeginn('frueher')}
              />
              <span>Anfangsstand an einem früheren Tag</span>
            </label>
          </div>
        </fieldset>
      )}
      {mitStandHeute ? (
        <label className="feld" htmlFor={`${k}-stand-heute`}>
          <span>
            Kontostand heute{' '}
            <Hilfe titel="Kontostand heute">
              Der Stand, den Banking-App oder Online-Banking gerade zeigen. Er gilt als erster Nachweis. Lesen Sie
              danach ältere Umsätze ein, rechnet das Programm den Anfangsstand so zurück, dass der Stand von heute
              stimmt.
            </Hilfe>
          </span>
          <span className="betragsfeld">
            <input
              id={`${k}-stand-heute`}
              className="eingabe"
              inputMode="decimal"
              autoComplete="off"
              placeholder="z. B. 1.250,00"
              aria-describedby={`${k}-stand-heute-hilfe`}
              value={standHeute}
              onChange={(e) => setStandHeute(e.target.value)}
              data-feld="stand-heute"
            />
            <span className="betragsfeld__einheit" aria-hidden="true">
              €
            </span>
          </span>
        </label>
      ) : (
        <>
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
        </>
      )}
      {mitStandHeute && (
        // Außerhalb der Beschriftung, damit der Name des Feldes kurz bleibt.
        <span id={`${k}-stand-heute-hilfe`} className="feld__hilfe">
          Wie in der App oder im Online-Zugang abgelesen. Noch unbekannt? Leer lassen – dann beginnt das Konto mit
          0,00 €, und der Stand wird später im Konto abgeglichen.
        </span>
      )}
      <div className="feld konto-bild" data-konto-bild>
        <span className="konto-bild__titel">
          Bild{' '}
          <Hilfe titel="Bild des Kontos">
            Ohne eigenes Bild zeigt das Programm das Kürzel der Bank im farbigen Kreis. Echte Logos von Banken liefert es
            nicht mit (Marken- und Urheberrecht). Ein eigenes Bild wird auf 96 × 96 Pixel verkleinert und liegt
            verschlüsselt in der Haushaltsdatei.
          </Hilfe>
        </span>
        <span className="konto-bild__reihe">
          <Bankzeichen konto={id ?? -1} groesse="gross" bild={werte.bild || null} platzhalter />
          <input
            ref={bildWahl}
            type="file"
            accept="image/png,image/jpeg,image/webp"
            className="nur-vorlesen"
            tabIndex={-1}
            aria-hidden="true"
            onChange={(e) => {
              bildGewaehlt(e.target.files?.[0]);
              e.target.value = '';
            }}
            data-bild-datei
          />
          <button type="button" className="knopf knopf--klein" onClick={() => bildWahl.current?.click()}>
            {werte.bild ? 'Anderes Bild …' : 'Eigenes Bild wählen …'}
          </button>
          {werte.bild && (
            <button type="button" className="knopf knopf--klein" onClick={() => setze('bild', '')} data-bild-entfernen>
              Bild entfernen
            </button>
          )}
        </span>
      </div>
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
