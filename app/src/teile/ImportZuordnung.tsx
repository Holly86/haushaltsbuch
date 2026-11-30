// AP1 · Spalten eines unbekannten Exports zuordnen (docs/PLAN-SCHRITT-1.md). Nur AP1 ändert diese Datei.
// Wird von AP2 im Eingang gezeigt, wenn ein Export nicht von selbst verstanden wurde.
// Alle Texte, Daten und Beträge kommen fertig aus dem Kern; hier wird nichts gerechnet.

import { useEffect, useState } from 'react';
import { aufrufen, fehlertext } from '../api';
import { datenGeaendert } from '../ansicht';
import type {
  ImportErgebnis,
  Rolle,
  Rollenname,
  Spaltenprobe,
  Spaltenvorschlag,
  Zuordnung,
} from '../vertrag/import';
import '../import/import.css';

interface Eigenschaften {
  dokumentId: number;
  /** Nach dem Einlesen, mit dem Ergebnis (gebucht, Rückfragen, fertiger Satz). */
  onFertig: (ergebnis: ImportErgebnis) => void;
}

/** Diese Bedeutungen stehen immer da; die übrigen nur, wenn belegt oder ausgeklappt. */
const IMMER: Rollenname[] = ['datum', 'betrag', 'soll', 'haben', 'gegenpartei', 'verwendungszweck', 'konto'];

export function ImportZuordnung({ dokumentId, onFertig }: Eigenschaften) {
  const [vorschlag, setVorschlag] = useState<Spaltenvorschlag | null>(null);
  const [zuordnung, setZuordnung] = useState<Zuordnung | null>(null);
  const [probe, setProbe] = useState<Spaltenprobe | null>(null);
  const [alleZeigen, setAlleZeigen] = useState(false);
  const [fehler, setFehler] = useState<string | null>(null);
  const [beschaeftigt, setBeschaeftigt] = useState(false);
  const [ergebnis, setErgebnis] = useState<ImportErgebnis | null>(null);

  useEffect(() => {
    let aktuell = true;
    aufrufen('import_spalten_vorschlag', { dokumentId })
      .then((v) => {
        if (!aktuell) return;
        setVorschlag(v);
        setZuordnung(v.zuordnung);
        setProbe(v.probe);
      })
      .catch((grund: unknown) => {
        if (aktuell) setFehler(fehlertext(grund));
      });
    return () => {
      aktuell = false;
    };
  }, [dokumentId]);

  const aendern = (rolle: Rollenname, wert: string) => {
    if (!zuordnung) return;
    const neu: Zuordnung = { ...zuordnung, [rolle]: wert === '' ? null : Number(wert) };
    setZuordnung(neu);
    aufrufen('import_spalten_probe', { dokumentId, zuordnung: neu })
      .then((p) => {
        setProbe(p);
        setFehler(null);
      })
      .catch((grund: unknown) => setFehler(fehlertext(grund)));
  };

  const bestaetigen = async () => {
    if (!zuordnung) return;
    setBeschaeftigt(true);
    try {
      const e = await aufrufen('import_spalten_bestaetigen', { dokumentId, zuordnung });
      setErgebnis(e);
      setFehler(null);
      datenGeaendert();
      onFertig(e);
    } catch (grund) {
      setFehler(fehlertext(grund));
    } finally {
      setBeschaeftigt(false);
    }
  };

  if (!vorschlag || !zuordnung || !probe) {
    return (
      <section className="karte import-zuordnung" data-import-zuordnung={dokumentId} aria-busy={!fehler}>
        {fehler && (
          <div className="hinweis hinweis--fehler import-zuordnung__meldung" role="alert">
            {fehler}
          </div>
        )}
      </section>
    );
  }

  const sichtbar = (r: Rolle) => alleZeigen || IMMER.includes(r.kennung) || zuordnung[r.kennung] !== null;
  const verborgen = vorschlag.rollen.filter((r) => !sichtbar(r)).length;

  return (
    <section className="karte import-zuordnung" data-import-zuordnung={dokumentId} aria-labelledby={`import-titel-${dokumentId}`}>
      <div className="karte__kopf">
        <h2 className="karte__titel" id={`import-titel-${dokumentId}`}>
          Spalten zuordnen
        </h2>
        <span className="leise klein">{vorschlag.dateiname}</span>
      </div>
      <div className="karte__inhalt import-zuordnung__inhalt">
        <p className="klein import-zuordnung__erklaerung">
          Diese Datei kennt das Programm noch nicht. Bitte prüfen, welche Spalte was enthält. Die Zuordnung wird für
          Dateien mit denselben Spalten gemerkt.
        </p>
        <div className="import-zuordnung__felder">
          {vorschlag.rollen.filter(sichtbar).map((r) => {
            const feld = `import-${dokumentId}-${r.kennung}`;
            return (
              <div key={r.kennung} className="feld">
                <label htmlFor={feld}>{r.titel}</label>
                <select
                  id={feld}
                  className="auswahl import-zuordnung__auswahl"
                  value={zuordnung[r.kennung] ?? ''}
                  disabled={ergebnis !== null}
                  aria-describedby={r.hinweis ? `${feld}-hinweis` : undefined}
                  onChange={(ereignis) => aendern(r.kennung, ereignis.target.value)}
                >
                  <option value="">nicht in der Datei</option>
                  {vorschlag.spalten.map((name, i) => (
                    <option key={i} value={i}>
                      {`Spalte ${i + 1}: ${name}`}
                    </option>
                  ))}
                </select>
                {r.hinweis && (
                  <span id={`${feld}-hinweis`} className="leise klein import-zuordnung__hinweis">
                    {r.hinweis}
                  </span>
                )}
              </div>
            );
          })}
        </div>
        {verborgen > 0 && (
          <button type="button" className="knopf knopf--klein" onClick={() => setAlleZeigen(true)}>
            Weitere Spalten zuordnen ({verborgen})
          </button>
        )}

        <h3 className="abschnitt-titel import-zuordnung__probe-titel">So wird gelesen</h3>
        <div className="import-probe" role="table" aria-label="Probe der ersten Zeilen">
          <div className="import-probe__zeile import-probe__kopf" role="row">
            <span role="columnheader">Buchungstag</span>
            <span role="columnheader">Empfänger oder Auftraggeber</span>
            <span role="columnheader">Verwendungszweck</span>
            <span role="columnheader" className="rechts">
              Betrag
            </span>
          </div>
          {probe.zeilen.map((z, i) => (
            <div key={i} className="import-probe__zeile" role="row" data-fehler={z.fehler ? 'ja' : undefined}>
              <span role="cell" className="zahl">
                {z.datum}
              </span>
              <span role="cell" className="import-probe__text">
                {z.gegenpartei}
              </span>
              <span role="cell" className="import-probe__text">
                {z.fehler ? <span className="leise">{z.fehler}</span> : z.verwendungszweck}
                {z.stand && <span className="pille pille--neutral import-probe__stand">{z.stand}</span>}
              </span>
              <span role="cell" className="zahl rechts">
                {z.betrag?.text ?? ''}
              </span>
            </div>
          ))}
        </div>
        <p
          className={`hinweis ${probe.bereit ? 'hinweis--info' : 'hinweis--achtung'} import-zuordnung__meldung`}
          role="status"
        >
          {probe.text}
        </p>
        {fehler && (
          <div className="hinweis hinweis--fehler import-zuordnung__meldung" role="alert">
            {fehler}
          </div>
        )}
        {ergebnis && (
          <div className="hinweis hinweis--gut import-zuordnung__meldung" role="status">
            {ergebnis.text}
          </div>
        )}
      </div>
      {!ergebnis && (
        <div className="knopfreihe import-zuordnung__knoepfe">
          <button
            type="button"
            className="knopf knopf--dunkel"
            disabled={!probe.bereit || beschaeftigt}
            onClick={() => void bestaetigen()}
          >
            Übernehmen und einlesen
          </button>
        </div>
      )}
    </section>
  );
}
