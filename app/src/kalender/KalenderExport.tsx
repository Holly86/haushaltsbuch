// Schritt 10 · V · „Als Kalender-Datei …“: Fristen und Termine als ICS-Datei speichern.
// Welche Termine es gibt, ihre Texte und die Datei selbst kommen aus dem Kern
// (`kern::kalender_export`); der Dialog wählt nur aus (Arten, Zeitraum, Erinnerung, ohne Beträge).
// Das Programm trägt nichts in einen Kalender ein – es schreibt nur die Datei.
import { Schimmer } from '../teile/Laden';
import { useEffect, useId, useRef, useState } from 'react';
import { aufrufen, fehlertext } from '../api';
import { useAnsicht } from '../ansicht';
import { DatumFeld } from '../teile/DatumFeld';
import { Dialog } from '../teile/Dialog';
import { Hilfe } from '../teile/Hilfe';
import { melden } from '../teile/Meldungen';
import type { KalenderAnsicht, KalenderVorschau, KalenderWunsch } from '../vertrag/kalender';
import './kalender.css';
import { Hinweis } from '../teile/Hinweis';

function Formular({ ansicht, onSchliessen }: { ansicht: KalenderAnsicht; onSchliessen: () => void }) {
  const id = useId();
  const [wunsch, setWunsch] = useState<KalenderWunsch>(ansicht.wunsch);
  const [vorschau, setVorschau] = useState<KalenderVorschau>(ansicht.vorschau);
  const [fehler, setFehler] = useState<string | null>(null);
  const [laeuft, setLaeuft] = useState(false);
  const erste = useRef(true);

  // Jede Änderung der Auswahl fragt den Kern, was in die Datei käme (kurz gewartet, falls getippt wird).
  const wunschText = JSON.stringify(wunsch);
  useEffect(() => {
    if (erste.current) {
      erste.current = false;
      return;
    }
    let aktuell = true;
    const warten = window.setTimeout(() => {
      aufrufen('kalender_vorschau', { wunsch: JSON.parse(wunschText) as KalenderWunsch })
        .then((v) => {
          if (!aktuell) return;
          setVorschau(v);
          setFehler(null);
        })
        .catch((g: unknown) => aktuell && setFehler(fehlertext(g)));
    }, 250);
    return () => {
      aktuell = false;
      window.clearTimeout(warten);
    };
  }, [wunschText]);

  const artUmschalten = (kennung: string, an: boolean) =>
    setWunsch((w) => ({ ...w, arten: an ? [...w.arten, kennung] : w.arten.filter((a) => a !== kennung) }));

  const speichern = () => {
    setLaeuft(true);
    setFehler(null);
    aufrufen('kalender_speichern', { wunsch })
      .then((m) => {
        // null = im Speichern-Dialog abgebrochen: Der Dialog bleibt offen.
        if (m === null) return;
        onSchliessen();
        melden(m);
      })
      .catch((g: unknown) => setFehler(fehlertext(g)))
      .finally(() => setLaeuft(false));
  };

  return (
    <Dialog
      titel="Als Kalender-Datei speichern"
      untertitel="Fristen und Termine für Outlook, Google Kalender, Apple Kalender"
      breite="mittel"
      onSchliessen={onSchliessen}
      merkmale={{ 'data-kalender-export': '' }}
      fuss={
        <>
          <button type="button" className="knopf" onClick={onSchliessen}>
            Abbrechen
          </button>
          <button type="button" className="knopf knopf--haupt" disabled={laeuft || vorschau.leer || fehler !== null} onClick={speichern} data-kalender-speichern>
            Kalender-Datei speichern …
          </button>
        </>
      }
    >
      <form
        className="kx"
        onSubmit={(e) => {
          e.preventDefault();
          speichern();
        }}
      >
        <fieldset className="kx-arten">
          <legend>
            Was soll in die Datei? <Hilfe titel="Kalender-Datei">{ansicht.erklaerung}</Hilfe>
          </legend>
          {vorschau.arten.map((a) => (
            <label key={a.kennung} className="kx-art">
              <input type="checkbox" checked={wunsch.arten.includes(a.kennung)} onChange={(e) => artUmschalten(a.kennung, e.target.checked)} data-kalender-art={a.kennung} />
              <span className="kx-art__titel">{a.titel}</span>
              <span className="kx-art__anzahl">{a.anzahl}</span>
            </label>
          ))}
        </fieldset>

        <div className="kx-reihe">
          <label className="feld" htmlFor={`${id}-von`}>
            <span>Von</span>
            <DatumFeld id={`${id}-von`} wert={wunsch.von} onWert={(von) => setWunsch((w) => ({ ...w, von }))} />
          </label>
          <label className="feld" htmlFor={`${id}-bis`}>
            <span>Bis</span>
            <DatumFeld id={`${id}-bis`} wert={wunsch.bis} onWert={(bis) => setWunsch((w) => ({ ...w, bis }))} />
          </label>
          <label className="feld" htmlFor={`${id}-er`}>
            <span>Erinnerung</span>
            <select id={`${id}-er`} className="auswahl kx-auswahl" value={wunsch.erinnerung} onChange={(e) => setWunsch((w) => ({ ...w, erinnerung: e.target.value }))} data-kalender-erinnerung>
              {ansicht.erinnerungen.map((e) => (
                <option key={e.wert} value={e.wert}>
                  {e.text}
                </option>
              ))}
            </select>
          </label>
        </div>

        <label className="kx-art">
          <input type="checkbox" checked={wunsch.ohne_betraege} onChange={(e) => setWunsch((w) => ({ ...w, ohne_betraege: e.target.checked }))} data-kalender-ohne-betraege />
          <span className="kx-art__titel">ohne Beträge</span>
        </label>
        <Hinweis kennung="kalender.geteilt">{ansicht.hinweis_betraege}</Hinweis>

        {fehler && (
          <p className="hinweis hinweis--fehler" role="alert">
            {fehler}
          </p>
        )}

        <section className="kx-vorschau" aria-labelledby={`${id}-v`}>
          <h3 id={`${id}-v`} className="kx-vorschau__titel" data-kalender-zusammenfassung>
            {vorschau.zusammenfassung}
          </h3>
          {vorschau.leer ? (
            <p className="leise">Mit dieser Auswahl gibt es nichts zu speichern.</p>
          ) : (
            <ul className="kx-termine" data-kalender-termine>
              {vorschau.zeilen.map((z, nr) => (
                <li key={`${z.tag}-${nr}`}>
                  <span className="kx-termine__tag zahl">{z.tag}</span>
                  <span className="kx-termine__titel">{z.titel}</span>
                </li>
              ))}
            </ul>
          )}
        </section>
      </form>
    </Dialog>
  );
}

export function KalenderExport({ onSchliessen }: { onSchliessen: () => void }) {
  const { daten, fehler } = useAnsicht('kalender_ansicht');
  if (daten) return <Formular ansicht={daten} onSchliessen={onSchliessen} />;
  return (
    <Dialog titel="Als Kalender-Datei speichern" breite="mittel" onSchliessen={onSchliessen} merkmale={{ 'data-kalender-export': '' }}>
      <div className="kx-rand">
        {fehler ? (
          <p className="hinweis hinweis--fehler" role="alert">
            {fehler}
          </p>
        ) : (
          <Schimmer zeilen={4} />
        )}
      </div>
    </Dialog>
  );
}
