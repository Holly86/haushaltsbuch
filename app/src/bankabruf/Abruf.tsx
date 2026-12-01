// S3 · Bankabruf (FinTS) (docs/PLAN-SCHRITT-3.md). Nur dieses Arbeitspaket ändert diese Datei.
// Karte im Eingang: „Umsätze abrufen“ für alle Konten mit Bankzugang, PIN- und TAN-Rückfrage mittig.
// T4: Konten über den PSD2-Dienst stehen in derselben Karte; „Umsätze abrufen“ nimmt je Konto den
// richtigen Weg (erst FinTS mit PIN/TAN, dann der PSD2-Dienst ohne Rückfrage).
// Alle Texte und Beträge kommen fertig aus dem Kern.
import { useState } from 'react';
import { aufrufen, fehlertext } from '../api';
import { datenGeaendert, useAnsicht } from '../ansicht';
import { springen } from '../springen';
import '../aufgaben/aufgaben.css';
import type { AbrufBericht, AbrufKonto } from '../vertrag/bankabruf';
import type { Psd2AbrufKonto } from '../vertrag/paperless';
import { AbrufDialog } from './AbrufDialog';
import './bankabruf.css';

/** Hat dieser Teil schon Inhalt? Erst auf true setzen, wenn er fertig ist. */
export const VERFUEGBAR = true;

export function Abruf() {
  const { daten, fehler } = useAnsicht('bankabruf_ansicht');
  const [laeuft, setLaeuft] = useState(false);
  const [berichte, setBerichte] = useState<AbrufBericht[]>([]);
  const [abgebrochen, setAbgebrochen] = useState(false);
  // T4: Konten mit PSD2-Dienst (leer, wenn keins eingeschaltet ist).
  const psd2 = useAnsicht('psd2_abruf_konten');
  const [psd2Laeuft, setPsd2Laeuft] = useState(false);
  const [psd2Berichte, setPsd2Berichte] = useState<{ kontoId: number; gut: boolean; text: string }[]>([]);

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
  const psd2Konten = psd2.daten ?? [];
  const psd2Bereit = psd2Konten.filter((k) => k.abrufbar);
  // Ohne jeden FinTS-Zugang erklärt der Hinweis nur FinTS – mit PSD2-Konten ist er überflüssig.
  const hinweis = daten.gruppen.length === 0 && psd2Konten.length > 0 ? '' : daten.hinweis;

  /** Ruft die Konten über den PSD2-Dienst der Reihe nach ab; jedes Ergebnis ist ein fertiger Satz. */
  const psd2Abrufen = async () => {
    if (psd2Bereit.length === 0) return;
    setPsd2Laeuft(true);
    const berichte: typeof psd2Berichte = [];
    for (const k of psd2Bereit) {
      try {
        const antwort = await aufrufen('psd2_abrufen', { kontoId: k.konto_id });
        berichte.push({ kontoId: k.konto_id, gut: antwort.ton !== 'achtung', text: `${k.name}: ${antwort.text}` });
      } catch (grund) {
        berichte.push({ kontoId: k.konto_id, gut: false, text: `${k.name}: ${fehlertext(grund)}` });
      }
      setPsd2Berichte([...berichte]);
    }
    setPsd2Laeuft(false);
    datenGeaendert();
  };

  return (
    <section className="karte ba-karte" aria-labelledby="ba-titel" data-bankabruf>
      <div className="karte__kopf">
        <h2 id="ba-titel" className="karte__titel">
          Umsätze abrufen
        </h2>
        {(bereit || psd2Bereit.length > 0) && (
          <button
            type="button"
            className="knopf knopf--dunkel"
            data-abruf-start
            disabled={laeuft || psd2Laeuft || daten.nur_lesen}
            onClick={() => {
              setBerichte([]);
              setPsd2Berichte([]);
              setAbgebrochen(false);
              // Je Konto der richtige Weg: erst die Anmeldungen per FinTS, danach der PSD2-Dienst.
              if (bereit) setLaeuft(true);
              else void psd2Abrufen();
            }}
          >
            Umsätze abrufen
          </button>
        )}
      </div>

      {hinweis && (
        <div className="ba-karte__hinweis">
          <p className="hinweis hinweis--info" data-hinweis={daten.produktnummer_fehlt ? 'produktnummer' : 'kein-zugang'}>
            {hinweis}
          </p>
          {daten.einrichten_konto_id !== null && (
            <button type="button" className="knopf knopf--klein" onClick={einrichten}>
              {daten.produktnummer_fehlt && daten.gruppen.length > 0 ? 'Produktnummer eintragen →' : 'Bankzugang einrichten →'}
            </button>
          )}
        </div>
      )}

      {(daten.konten.length > 0 || psd2Konten.length > 0) && (
        <ul className="ba-konten">
          {daten.konten.map((k) => (
            <KontoZeile key={k.konto_id} konto={k} />
          ))}
          {psd2Konten.map((k) => (
            <Psd2Zeile key={`psd2-${k.konto_id}`} konto={k} />
          ))}
        </ul>
      )}

      <div role="status" aria-live="polite" className="ba-karte__ergebnis">
        {berichte.map((b, i) => (
          <p key={i} className={`hinweis ${b.erfolg ? 'hinweis--gut' : 'hinweis--achtung'}`} data-abruf-ergebnis>
            {b.text}
          </p>
        ))}
        {psd2Berichte.map((b) => (
          <p key={b.kontoId} className={`hinweis ${b.gut ? 'hinweis--gut' : 'hinweis--achtung'}`} data-abruf-ergebnis="psd2">
            {b.text}
          </p>
        ))}
        {psd2Laeuft && <p className="hinweis hinweis--info">Abruf über den PSD2-Dienst läuft …</p>}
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
            void psd2Abrufen();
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

/** T4: Konto über den PSD2-Dienst. Einrichten und Zustimmung bleiben im Seitenpanel des Kontos. */
function Psd2Zeile({ konto }: { konto: Psd2AbrufKonto }) {
  return (
    <li className="ba-konto" data-abruf-konto={konto.konto_id} data-abruf-weg="psd2">
      <div className="ba-konto__name">
        <span className="kontoliste__name">{konto.name}</span>
        <span className="kontoliste__unter">{konto.unter}</span>
      </div>
      <div className="ba-konto__stand">
        <span className="ba-konto__knoepfe">
          <span className={`pille pille--${konto.ton}`}>{konto.zustand}</span>
          {!konto.abrufbar && (
            <button
              type="button"
              className="knopf knopf--klein"
              onClick={() => springen({ seite: 'einstellungen', reiter: 'konten-und-banken', id: konto.konto_id })}
            >
              PSD2 einrichten →
            </button>
          )}
        </span>
        <span>{konto.zuletzt}</span>
        {konto.saldo_satz && (
          <span className="ba-konto__vergleich">
            {konto.saldo_satz}{' '}
            {konto.saldo_stimmt === false && <span className="pille pille--achtung">weicht ab</span>}
          </span>
        )}
      </div>
    </li>
  );
}
