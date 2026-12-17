// Schritt 10 · V · Überblick › Auswertungen › „Vergleich mit Durchschnitt“: eigene Konsumausgaben
// je Monat gegen den Durchschnitt der Haushalte gleicher Größe (Statistisches Bundesamt).
// Jede Zahl, jeder Satz und die Längen der Balken (in Cent) kommen aus dem Kern
// (`kern::vergleich`); hier wird nur aufgetragen. Ein Wert öffnet seinen Rechenweg.
import { useId, useState } from 'react';
import { aufrufen, fehlertext } from '../api';
import { datenGeaendert, useAnsicht } from '../ansicht';
import { Dialog } from '../teile/Dialog';
import { Hilfe } from '../teile/Hilfe';
import { melden } from '../teile/Meldungen';
import { Rechenweg } from '../teile/Rechenweg';
import type { Kennzahl } from '../vertrag';
import type { DurchschnittAnsicht, VergleichZeile } from '../vertrag/vergleich';
import './vergleich.css';
import { Hinweis, Hinweise } from '../teile/Hinweis';

/** Breite eines Balkens in Prozent der größten Länge (nur Auftragen, kein Betrag). */
function breite(hoehe: number, max: number): string {
  return `${max > 0 ? Math.min(100, (hoehe / max) * 100) : 0}%`;
}

function Wert({ k, onRechenweg, vorsatz }: { k: Kennzahl; onRechenweg: (k: Kennzahl) => void; vorsatz?: string }) {
  return (
    <button type="button" className="vg-wert" aria-label={`${k.titel}: ${k.betrag.text} – Wie gerechnet?`} title="Wie gerechnet?" onClick={() => onRechenweg(k)}>
      {vorsatz && <span className="vg-wert__vorsatz">{vorsatz}</span>}
      <span className="zahl" data-kennzahl={k.schluessel}>
        {k.betrag.text}
      </span>
    </button>
  );
}

function Zeile({ z, max, onRechenweg, gesamt }: { z: VergleichZeile; max: number; onRechenweg: (k: Kennzahl) => void; gesamt?: boolean }) {
  return (
    <li className={`vg-zeile${gesamt ? ' vg-zeile--gesamt' : ''}`} data-vergleich-zeile={z.kennung}>
      <div className="vg-zeile__name">
        <span className="vg-zeile__titel">{z.titel}</span>
        {z.kategorien && (
          <Hilfe titel={z.titel}>
            In der Statistik: {z.amtlich}. Bei Ihnen zählen hier: {z.kategorien}.
          </Hilfe>
        )}
      </div>
      {!gesamt && (
        <div className="vg-zeile__balken" aria-hidden="true">
          <span className="dg-balken vg-balken vg-balken--eigen" style={{ width: breite(z.eigen_hoehe, max) }} />
          <span className="dg-balken vg-balken vg-balken--schnitt" style={{ width: breite(z.durchschnitt_hoehe, max) }} />
        </div>
      )}
      <div className="vg-zeile__zahlen">
        <span className="vg-zelle" data-spalte="eigen">
          <span className="vg-zelle__kopf">Sie</span>
          {z.eigen ? <Wert k={z.eigen} onRechenweg={onRechenweg} /> : <span className="vg-leer">– {z.leer}</span>}
        </span>
        <span className="vg-zelle" data-spalte="durchschnitt">
          <span className="vg-zelle__kopf">Durchschnitt</span>
          <Wert k={z.durchschnitt} onRechenweg={onRechenweg} />
        </span>
        <span className="vg-zelle vg-zelle--unterschied" data-spalte="unterschied">
          <span className="vg-zelle__kopf">Unterschied</span>
          {z.unterschied ? (
            <>
              <Wert k={z.unterschied} onRechenweg={onRechenweg} />
              {z.prozent && <span className="vg-prozent">{z.prozent}</span>}
            </>
          ) : (
            <span className="vg-leer">–</span>
          )}
        </span>
      </div>
    </li>
  );
}

function Inhalt({ a, onAnsicht }: { a: DurchschnittAnsicht; onAnsicht: (a: DurchschnittAnsicht) => void }) {
  const id = useId();
  const [rechenweg, setRechenweg] = useState<Kennzahl | null>(null);
  const [fehler, setFehler] = useState<string | null>(null);
  const [laeuft, setLaeuft] = useState(false);

  const groesseSetzen = (wert: string) => {
    setLaeuft(true);
    setFehler(null);
    aufrufen('durchschnitt_groesse_setzen', { wert })
      .then((r) => {
        onAnsicht(r.daten);
        melden(r.meldung);
        datenGeaendert();
      })
      .catch((g: unknown) => setFehler(fehlertext(g)))
      .finally(() => setLaeuft(false));
  };

  return (
    <div className="vg">
      {fehler && (
        <p className="hinweis hinweis--fehler" role="alert">
          {fehler}
        </p>
      )}

      {a.frage ? (
        <section className="vg-frage" aria-labelledby={`${id}-frage`} data-vergleich-frage>
          <h3 id={`${id}-frage`} className="vg-frage__titel">
            {a.frage}
          </h3>
          <p className="leise">{a.personen_hinweis}</p>
          <div className="knopfreihe" role="group" aria-label="Personen im Haushalt">
            {a.groessen
              .filter((g) => g.wert !== '0')
              .map((g) => (
                <button key={g.wert} type="button" className="knopf" disabled={laeuft || a.nur_lesen} data-groesse={g.wert} onClick={() => groesseSetzen(g.wert)}>
                  {g.text}
                </button>
              ))}
          </div>
        </section>
      ) : (
        <div className="vg-kopf">
          <label className="vg-kopf__wahl" htmlFor={`${id}-g`}>
            <span>Personen im Haushalt</span>
            <select id={`${id}-g`} className="auswahl" value={a.groesse} disabled={laeuft || a.nur_lesen} onChange={(e) => groesseSetzen(e.target.value)} data-vergleich-groesse>
              {a.groessen.map((g) => (
                <option key={g.wert} value={g.wert}>
                  {g.text}
                </option>
              ))}
            </select>
          </label>
          <p className="vg-kopf__text">
            {a.zeitraum && <span data-vergleich-zeitraum>{a.zeitraum}</span>}
            <span>{a.vergleichsgruppe}</span>
          </p>
        </div>
      )}

      {a.leer && (
        <Hinweis merkmale={{ 'data-vergleich-leer': '' }}>{a.leer}</Hinweis>
      )}

      {a.hinweise.length > 0 && (
        <div className="vg-hinweise">
          <Hinweise>
            {a.hinweise.map((h) => (
              <Hinweis key={h.text} stufe={h.ton === 'achtung' ? 'achtung' : 'hinweis'}>
                {h.text}
              </Hinweis>
            ))}
          </Hinweise>
        </div>
      )}

      {a.gesamt && (
        <>
          <div className="vg-legende" aria-hidden="true">
            <span className="dg-balken vg-legende__punkt vg-balken--eigen" /> Sie
            <span className="dg-balken vg-legende__punkt vg-balken--schnitt" /> Durchschnitt
          </div>
          <ul className="vg-liste" aria-label="Vergleich je Bereich, Beträge je Monat">
            <Zeile z={a.gesamt} max={a.skala_max} onRechenweg={setRechenweg} gesamt />
            {a.zeilen.map((z) => (
              <Zeile key={z.kennung} z={z} max={a.skala_max} onRechenweg={setRechenweg} />
            ))}
          </ul>
          <p className="vg-fuss">
            <span>
              Beträge je Monat. Kein Ratschlag – nur ein Vergleich.{' '}
              <Hilfe titel="Was der Vergleich sagt – und was nicht">
                {a.erklaerung.map((e) => (
                  <span key={e} className="vg-erklaerung">
                    {e}
                  </span>
                ))}
              </Hilfe>
            </span>
            <span data-vergleich-nicht>{a.nicht_verglichen}</span>
          </p>
        </>
      )}

      <p className="vg-quelle" data-vergleich-quelle>
        Vergleichswerte: {a.quelle}. {a.lizenz}.
      </p>

      {rechenweg && (
        <Dialog titel={rechenweg.titel} untertitel="Wie gerechnet?" breite="schmal" onSchliessen={() => setRechenweg(null)} merkmale={{ 'data-vergleich-rechenweg': '' }}>
          <div className="vg-rand">
            <Rechenweg zeilen={rechenweg.rechenweg} ergebnisTitel="Ergebnis" ergebnis={rechenweg.betrag} schluessel={rechenweg.schluessel} titel={rechenweg.titel} />
          </div>
        </Dialog>
      )}
    </div>
  );
}

export function VergleichDialog({ onSchliessen }: { onSchliessen: () => void }) {
  const { daten, fehler, setzen } = useAnsicht('durchschnitt_ansicht');
  return (
    <Dialog
      titel="Vergleich mit Durchschnittshaushalten"
      untertitel="Eigene Konsumausgaben je Monat gegen Haushalte gleicher Größe"
      breite="breit"
      onSchliessen={onSchliessen}
      merkmale={{ 'data-vergleich': '' }}
      fuss={
        <button type="button" className="knopf" onClick={onSchliessen}>
          Schließen
        </button>
      }
    >
      {!daten && (
        <div className="vg-rand">
          {fehler ? (
            <p className="hinweis hinweis--fehler" role="alert">
              {fehler}
            </p>
          ) : (
            <p className="leise">Lädt …</p>
          )}
        </div>
      )}
      {daten && <Inhalt a={daten} onAnsicht={setzen} />}
    </Dialog>
  );
}
