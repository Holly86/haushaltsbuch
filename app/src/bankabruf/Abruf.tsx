// S3 · Bankabruf (FinTS) im Eingang (docs/PLAN-SCHRITT-3.md).
// „Umsätze abrufen“ für alle Konten mit Bankzugang, PIN- und TAN-Rückfrage mittig.
// T4: Konten über den PSD2-Dienst gehören dazu; „Umsätze abrufen“ nimmt je Konto den richtigen Weg
// (erst FinTS mit PIN/TAN, dann der PSD2-Dienst ohne Rückfrage).
// V3: aufgeteilt für die Zeile „Quellen“ im Eingang (eingang/Quellen.tsx): `useAbruf` hält den Stand,
// der Knopf steht in der Kopfzeile, Ergebnisse bleiben sichtbar, die Konten stehen in den Einzelheiten.
// Alle Texte und Beträge kommen fertig aus dem Kern.
import { useState, type ReactNode } from 'react';
import { aufrufen, fehlertext } from '../api';
import { datenGeaendert, useAnsicht } from '../ansicht';
import { springen } from '../springen';
import '../aufgaben/aufgaben.css';
import type { AbrufAnsicht, AbrufBericht, AbrufKonto } from '../vertrag/bankabruf';
import type { Psd2AbrufKonto } from '../vertrag/paperless';
import { AbrufDialog } from './AbrufDialog';
import './bankabruf.css';

/** Hat dieser Teil schon Inhalt? Erst auf true setzen, wenn er fertig ist. */
export const VERFUEGBAR = true;

type Ton = 'gut' | 'achtung' | 'info' | 'neutral';

export interface AbrufStand {
  daten: AbrufAnsicht | null;
  fehler: string | null;
  psd2Konten: Psd2AbrufKonto[];
  /** Es gibt etwas abzurufen (FinTS mit Produktnummer oder ein PSD2-Konto). */
  moeglich: boolean;
  laeuft: boolean;
  starten: () => void;
  /** Kurzer Zustand für die Pille in der Zeile „Quellen“. */
  zustand: { text: string; ton: Ton } | null;
  /** Ein Kontostand der Bank weicht ab – das ist eine Warnung und bleibt sichtbar. */
  warnung: boolean;
  /** Ergebnisse des letzten Abrufs (bleiben auch bei zugeklappten Einzelheiten sichtbar). */
  ergebnis: ReactNode;
  /** PIN-/TAN-Rückfrage, solange ein Abruf läuft. */
  dialog: ReactNode;
}

/** Stand des Bankabrufs: Ansicht aus dem Kern, laufender Abruf, Ergebnisse. */
export function useAbruf(): AbrufStand {
  const { daten, fehler } = useAnsicht('bankabruf_ansicht');
  const [laeuft, setLaeuft] = useState(false);
  const [berichte, setBerichte] = useState<AbrufBericht[]>([]);
  const [abgebrochen, setAbgebrochen] = useState(false);
  // T4: Konten mit PSD2-Dienst (leer, wenn keins eingeschaltet ist).
  const psd2 = useAnsicht('psd2_abruf_konten');
  const [psd2Laeuft, setPsd2Laeuft] = useState(false);
  const [psd2Berichte, setPsd2Berichte] = useState<{ kontoId: number; gut: boolean; text: string }[]>([]);

  const bereit = daten !== null && !daten.produktnummer_fehlt && daten.gruppen.length > 0;
  const psd2Konten = psd2.daten ?? [];
  const psd2Bereit = psd2Konten.filter((k) => k.abrufbar);
  const moeglich = bereit || psd2Bereit.length > 0;

  /** Ruft die Konten über den PSD2-Dienst der Reihe nach ab; jedes Ergebnis ist ein fertiger Satz. */
  const psd2Abrufen = async () => {
    if (psd2Bereit.length === 0) return;
    setPsd2Laeuft(true);
    const liste: typeof psd2Berichte = [];
    for (const k of psd2Bereit) {
      try {
        const antwort = await aufrufen('psd2_abrufen', { kontoId: k.konto_id });
        liste.push({ kontoId: k.konto_id, gut: antwort.ton !== 'achtung', text: `${k.name}: ${antwort.text}` });
      } catch (grund) {
        liste.push({ kontoId: k.konto_id, gut: false, text: `${k.name}: ${fehlertext(grund)}` });
      }
      setPsd2Berichte([...liste]);
    }
    setPsd2Laeuft(false);
    datenGeaendert();
  };

  const starten = () => {
    setBerichte([]);
    setPsd2Berichte([]);
    setAbgebrochen(false);
    // Je Konto der richtige Weg: erst die Anmeldungen per FinTS, danach der PSD2-Dienst.
    if (bereit) setLaeuft(true);
    else void psd2Abrufen();
  };

  const warnung =
    (daten?.konten.some((k) => k.vergleich !== null && !k.vergleich.stimmt) ?? false) ||
    psd2Konten.some((k) => k.saldo_stimmt === false);

  let zustand: AbrufStand['zustand'] = null;
  if (daten) {
    if (laeuft || psd2Laeuft) zustand = { text: 'Abruf läuft', ton: 'info' };
    else if (warnung) zustand = { text: 'weicht ab', ton: 'achtung' };
    else if (moeglich) zustand = { text: 'bereit', ton: 'gut' };
    else if (daten.produktnummer_fehlt && daten.gruppen.length > 0) zustand = { text: 'Produktnummer fehlt', ton: 'info' };
    else zustand = { text: 'nicht eingerichtet', ton: 'neutral' };
  }

  const ergebnis =
    berichte.length > 0 || psd2Berichte.length > 0 || psd2Laeuft || abgebrochen ? (
      <div className="ba-ergebnis">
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
    ) : null;

  const dialog =
    laeuft && daten ? (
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
    ) : null;

  return {
    daten,
    fehler,
    psd2Konten,
    moeglich,
    laeuft: laeuft || psd2Laeuft,
    starten,
    zustand,
    warnung,
    ergebnis,
    dialog,
  };
}

/** Knopf „Umsätze abrufen“ – nur, wenn es etwas abzurufen gibt. */
export function AbrufKnopf({ abruf }: { abruf: AbrufStand }) {
  if (!abruf.daten || !abruf.moeglich) return null;
  return (
    <button
      type="button"
      className="knopf knopf--dunkel knopf--klein"
      data-abruf-start
      disabled={abruf.laeuft || abruf.daten.nur_lesen}
      onClick={abruf.starten}
    >
      Umsätze abrufen
    </button>
  );
}

/** Einzelheiten: Hinweis, was fehlt, und je Konto der letzte Abruf mit dem Vergleich zur Bank. */
export function AbrufEinzelheiten({ abruf }: { abruf: AbrufStand }) {
  const { daten, psd2Konten } = abruf;
  if (!daten) return null;

  const einrichten = () =>
    springen({ seite: 'einstellungen', reiter: 'konten-und-banken', id: daten.einrichten_konto_id });
  // Ohne jeden FinTS-Zugang erklärt der Hinweis nur FinTS – mit PSD2-Konten ist er überflüssig.
  const hinweis = daten.gruppen.length === 0 && psd2Konten.length > 0 ? '' : daten.hinweis;

  return (
    <>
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
    </>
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

/** T4: Konto über den PSD2-Dienst. Einrichten und Zustimmung bleiben im Dialog des Kontos. */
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
