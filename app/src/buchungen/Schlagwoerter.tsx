// Schritt 8 · S: Schlagwörter in Geld › Buchungen – Eingabefeld mit Marken (Buchungsdialog) und
// die Leiste der Mehrfachauswahl. Gezählt wird nichts hier; Namen prüft und vereinheitlicht der Kern.
import { useId, useState } from 'react';
import { datenGeaendert } from '../ansicht';
import { aufrufen, fehlertext } from '../api';
import { melden } from '../teile/Meldungen';

interface FeldEigenschaften {
  /** Beschriftung, z. B. „Ganze Buchung“ oder „Teil 1 · Lebensmittel · 30,00 €“. */
  titel: string;
  werte: string[];
  onWerte: (werte: string[]) => void;
  /** Vorhandene Schlagwörter zum Auswählen beim Tippen. */
  alle: string[];
  autoFocus?: boolean;
}

function gleich(a: string, b: string) {
  return a.trim().toLowerCase() === b.trim().toLowerCase();
}

/** Marken mit „×“ und ein Feld: Enter, Komma oder Verlassen des Felds übernimmt den Text. */
export function SchlagwortFeld({ titel, werte, onWerte, alle, autoFocus }: FeldEigenschaften) {
  const id = useId();
  const [text, setText] = useState('');
  const uebernehmen = (roh: string) => {
    const neu = roh
      .split(/[,;]/)
      .map((t) => t.trim().replace(/\s+/g, ' '))
      .filter((t) => t !== '' && !werte.some((w) => gleich(w, t)));
    if (neu.length > 0) {
      // Vorhandene Schreibweise übernehmen („urlaub 2026“ → „Urlaub 2026“).
      onWerte([...werte, ...neu.map((t) => alle.find((a) => gleich(a, t)) ?? t)]);
    }
    setText('');
  };
  return (
    <div className="bu-sw-feld" data-schlagwort-feld>
      <label className="bu-sw-feld__titel" htmlFor={id}>
        {titel}
      </label>
      <div className="bu-sw-feld__inhalt">
        {werte.map((w) => (
          <span key={w} className="bu-schlagwort bu-schlagwort--gross">
            {w}
            <button type="button" className="bu-schlagwort__weg" aria-label={`${w} entfernen`} title="Entfernen" onClick={() => onWerte(werte.filter((x) => x !== w))}>
              ×
            </button>
          </span>
        ))}
        <input
          id={id}
          className="eingabe bu-sw-feld__eingabe"
          list={`${id}-liste`}
          value={text}
          placeholder={werte.length === 0 ? 'z. B. Urlaub 2026' : 'weiteres …'}
          autoFocus={autoFocus}
          maxLength={60}
          onChange={(e) => {
            const t = e.target.value;
            if (/[,;]/.test(t)) uebernehmen(t);
            else setText(t);
          }}
          onKeyDown={(e) => {
            if (e.key === 'Enter' && text.trim() !== '') {
              e.preventDefault();
              uebernehmen(text);
            }
          }}
          onBlur={() => text.trim() !== '' && uebernehmen(text)}
        />
        <datalist id={`${id}-liste`}>
          {alle
            .filter((a) => !werte.some((w) => gleich(w, a)))
            .map((a) => (
              <option key={a} value={a} />
            ))}
        </datalist>
      </div>
    </div>
  );
}

/** Kleine Knöpfe „+ Name“ zum Übernehmen eines Vorschlags. */
export function Vorschlaege({
  namen,
  vorhanden,
  onWahl,
  merkmal,
  titel,
}: {
  namen: string[];
  vorhanden: string[];
  onWahl: (n: string) => void;
  merkmal: string;
  /** Kurzer Satz davor, z. B. „Wie bei früheren Buchungen:“. */
  titel?: string;
}) {
  const offen = namen.filter((n) => !vorhanden.some((v) => gleich(v, n)));
  if (offen.length === 0) return null;
  return (
    <span className="bu-sw-vorschlaege" {...{ [merkmal]: '' }}>
      {titel && <span className="leise klein">{titel}</span>}
      {offen.map((n) => (
        <button key={n} type="button" className="knopf knopf--klein bu-sw-vorschlag" onClick={() => onWahl(n)}>
          + {n}
        </button>
      ))}
    </span>
  );
}

interface LeisteEigenschaften {
  ausgewaehlt: number[];
  /** Ids aller Zeilen dieser Seite (für „Alle auf dieser Seite“). */
  seite: number[];
  alle: string[];
  onAuswahl: (ids: number[]) => void;
  onFertig: () => void;
}

/** Leiste der Mehrfachauswahl: Schlagwort an die ausgewählten Buchungen hängen oder entfernen. */
export function Mehrfachleiste({ ausgewaehlt, seite, alle, onAuswahl, onFertig }: LeisteEigenschaften) {
  const id = useId();
  const [name, setName] = useState('');
  const [laeuft, setLaeuft] = useState(false);
  const [fehler, setFehler] = useState<string | null>(null);
  const tun = (entfernen: boolean) => {
    setLaeuft(true);
    setFehler(null);
    aufrufen('buchungen_schlagwort', { ids: ausgewaehlt, name, entfernen })
      .then((meldung) => {
        datenGeaendert();
        melden(meldung);
        setName('');
      })
      .catch((g: unknown) => setFehler(fehlertext(g)))
      .finally(() => setLaeuft(false));
  };
  const alleGewaehlt = seite.length > 0 && seite.every((i) => ausgewaehlt.includes(i));
  const n = ausgewaehlt.length;
  return (
    <div className="bu-mehrfach" role="group" aria-label="Mehrere Buchungen" data-mehrfach>
      <span className="bu-mehrfach__zahl" aria-live="polite">
        {n === 0 ? 'Keine ausgewählt' : n === 1 ? '1 ausgewählt' : `${n} ausgewählt`}
      </span>
      <button type="button" className="knopf knopf--klein" onClick={() => onAuswahl(alleGewaehlt ? [] : seite)}>
        {alleGewaehlt ? 'Keine auswählen' : 'Alle auf dieser Seite'}
      </button>
      <label className="bu-mehrfach__feld" htmlFor={id}>
        <span>Schlagwort</span>
        <input
          id={id}
          className="eingabe"
          list={`${id}-liste`}
          value={name}
          maxLength={60}
          placeholder="z. B. Urlaub 2026"
          onChange={(e) => setName(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === 'Enter' && name.trim() !== '' && n > 0) {
              e.preventDefault();
              tun(false);
            }
          }}
        />
        <datalist id={`${id}-liste`}>
          {alle.map((a) => (
            <option key={a} value={a} />
          ))}
        </datalist>
      </label>
      <button type="button" className="knopf knopf--klein knopf--dunkel" disabled={laeuft || n === 0 || name.trim() === ''} onClick={() => tun(false)}>
        Vergeben
      </button>
      <button type="button" className="knopf knopf--klein" disabled={laeuft || n === 0 || name.trim() === ''} onClick={() => tun(true)}>
        Entfernen
      </button>
      <button type="button" className="knopf knopf--klein" onClick={onFertig}>
        Fertig
      </button>
      {fehler && (
        <p className="hinweis hinweis--fehler bu-mehrfach__fehler" role="alert">
          {fehler}
        </p>
      )}
    </div>
  );
}
