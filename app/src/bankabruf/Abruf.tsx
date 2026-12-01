// S3 · Bankabruf (FinTS) (docs/PLAN-SCHRITT-3.md). Nur dieses Arbeitspaket ändert diese Datei.
// Karte im Eingang: „Umsätze abrufen“ für alle Konten mit Bankzugang, PIN- und TAN-Rückfrage mittig.
// Alle Texte und Beträge kommen fertig aus dem Kern.
import { useState } from 'react';
import { datenGeaendert, useAnsicht } from '../ansicht';
import { springen } from '../springen';
import '../aufgaben/aufgaben.css';
import type { AbrufBericht, AbrufKonto } from '../vertrag/bankabruf';
import { AbrufDialog } from './AbrufDialog';
import './bankabruf.css';

/** Hat dieser Teil schon Inhalt? Erst auf true setzen, wenn er fertig ist. */
export const VERFUEGBAR = true;

export function Abruf() {
  const { daten, fehler } = useAnsicht('bankabruf_ansicht');
  const [laeuft, setLaeuft] = useState(false);
  const [berichte, setBerichte] = useState<AbrufBericht[]>([]);
  const [abgebrochen, setAbgebrochen] = useState(false);

  if (fehler) {
    return (
      <div className="hinweis hinweis--fehler" role="alert">
        {fehler}
      </div>
    );
  }
  if (!daten) return null;

  const einrichten = () =>
    springen({ seite: 'einstellungen', reiter: 'konten-und-banken', id: daten.einrichten_konto_id });
  const bereit = !daten.produktnummer_fehlt && daten.gruppen.length > 0;

  return (
    <section className="karte ba-karte" aria-labelledby="ba-titel" data-bankabruf>
      <div className="karte__kopf">
        <h2 id="ba-titel" className="karte__titel">
          Umsätze abrufen
        </h2>
        {bereit && (
          <button
            type="button"
            className="knopf knopf--dunkel"
            data-abruf-start
            disabled={laeuft || daten.nur_lesen}
            onClick={() => {
              setBerichte([]);
              setAbgebrochen(false);
              setLaeuft(true);
            }}
          >
            Umsätze abrufen
          </button>
        )}
      </div>

      {daten.hinweis && (
        <div className="ba-karte__hinweis">
          <p className="hinweis hinweis--info" data-hinweis={daten.produktnummer_fehlt ? 'produktnummer' : 'kein-zugang'}>
            {daten.hinweis}
          </p>
          {daten.einrichten_konto_id !== null && (
            <button type="button" className="knopf knopf--klein" onClick={einrichten}>
              {daten.produktnummer_fehlt && daten.gruppen.length > 0 ? 'Produktnummer eintragen →' : 'Bankzugang einrichten →'}
            </button>
          )}
        </div>
      )}

      {daten.konten.length > 0 && (
        <ul className="ba-konten">
          {daten.konten.map((k) => (
            <KontoZeile key={k.konto_id} konto={k} />
          ))}
        </ul>
      )}

      <div role="status" aria-live="polite" className="ba-karte__ergebnis">
        {berichte.map((b, i) => (
          <p key={i} className={`hinweis ${b.erfolg ? 'hinweis--gut' : 'hinweis--achtung'}`} data-abruf-ergebnis>
            {b.text}
          </p>
        ))}
        {abgebrochen && <p className="hinweis hinweis--info">Abruf abgebrochen.</p>}
      </div>

      {laeuft && (
        <AbrufDialog
          anmeldungen={daten.gruppen.map((g) => ({ kontoId: g.konto_id, titel: g.titel, text: g.text }))}
          nurPruefen={false}
          onFertig={(liste) => {
            setBerichte(liste);
            setLaeuft(false);
            datenGeaendert();
          }}
          onAbbruch={(liste) => {
            setBerichte(liste);
            setAbgebrochen(true);
            setLaeuft(false);
            if (liste.length > 0) datenGeaendert();
            requestAnimationFrame(() => document.querySelector<HTMLElement>('[data-abruf-start]')?.focus());
          }}
        />
      )}
    </section>
  );
}

function KontoZeile({ konto }: { konto: AbrufKonto }) {
  const v = konto.vergleich;
  return (
    <li className="ba-konto" data-abruf-konto={konto.konto_id}>
      <div className="ba-konto__name">
        <span className="kontoliste__name">{konto.name}</span>
        <span className="kontoliste__unter">{konto.unter}</span>
      </div>
      <div className="ba-konto__stand">
        <span>{konto.zuletzt}</span>
        {v && (
          <span className="ba-konto__vergleich">
            {v.satz} <span className={`pille pille--${v.stimmt ? 'gut' : 'achtung'}`}>{v.urteil}</span>
          </span>
        )}
      </div>
    </li>
  );
}
