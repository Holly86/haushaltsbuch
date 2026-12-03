// Kleine gemeinsame Bausteine für Steuern › Betriebe und Übergabe an WISO.
// Alle Texte und Zahlen kommen fertig aus dem Kern; hier wird nichts gerechnet oder formatiert.
import { useId, type ReactNode } from 'react';
import { Rechenweg } from '../teile/Rechenweg';
import type { Kennzahl } from '../vertrag';
import type { Auswahlpunkt, BuchungZeile, Fakt } from '../vertrag/betrieb';
import { DatumFeld } from '../teile/DatumFeld';

export function Feld({
  titel,
  hinweis,
  children,
}: {
  titel: string;
  hinweis?: string;
  children: (id: string) => ReactNode;
}) {
  const id = useId();
  return (
    <div className="feld">
      <label htmlFor={id}>{titel}</label>
      {children(id)}
      {hinweis && <span className="klein leise">{hinweis}</span>}
    </div>
  );
}

export function TextFeld({
  titel,
  hinweis,
  wert,
  onWert,
  platzhalter,
  zahl,
  datum,
}: {
  titel: string;
  hinweis?: string;
  wert: string;
  onWert: (wert: string) => void;
  platzhalter?: string;
  zahl?: boolean;
  /** Datumsfeld mit Kalender (TT.MM.JJJJ). */
  datum?: boolean;
}) {
  return (
    <Feld titel={titel} hinweis={hinweis}>
      {(id) => datum ? (
        <DatumFeld id={id} wert={wert} onWert={onWert} />
      ) : (
        <input
          id={id}
          className="eingabe"
          value={wert}
          placeholder={platzhalter}
          inputMode={zahl ? 'decimal' : undefined}
          onChange={(x) => onWert(x.target.value)}
        />
      )}
    </Feld>
  );
}

export function WahlFeld({
  titel,
  hinweis,
  wert,
  onWert,
  punkte,
}: {
  titel: string;
  hinweis?: string;
  wert: string;
  onWert: (wert: string) => void;
  punkte: Auswahlpunkt[];
}) {
  return (
    <Feld titel={titel} hinweis={hinweis}>
      {(id) => (
        <select id={id} className="eingabe" value={wert} onChange={(x) => onWert(x.target.value)}>
          {punkte.map((p) => (
            <option key={p.wert} value={p.wert}>
              {p.text}
            </option>
          ))}
        </select>
      )}
    </Feld>
  );
}

export function Fakten({ fakten }: { fakten: Fakt[] }) {
  return (
    <dl className="bt-fakten">
      {fakten.map((f) => (
        <div key={f.name} className="bt-fakten__zeile">
          <dt>{f.name}</dt>
          <dd>{f.wert}</dd>
        </div>
      ))}
    </dl>
  );
}

/** Eine Kennzahl im Seitenpanel: Titel, Rechenweg, Ergebnis. */
export function KennzahlBlock({ kennzahl }: { kennzahl: Kennzahl }) {
  return (
    <div className="bt-block">
      <h3 className="bt-titel">{kennzahl.titel}</h3>
      <Rechenweg
        zeilen={kennzahl.rechenweg}
        ergebnisTitel={kennzahl.titel}
        ergebnis={kennzahl.betrag}
        schluessel={kennzahl.schluessel}
      />
      {kennzahl.untertitel && <p className="bt-klein">{kennzahl.untertitel}</p>}
    </div>
  );
}

/** Buchungen zur Auswahl; jede Zeile ist ein Knopf. */
export function BuchungsListe({
  buchungen,
  knopf,
  onWahl,
  gesperrt,
}: {
  buchungen: BuchungZeile[];
  /** Beschriftung für Vorlesen, z. B. „Als Zahlung zuordnen“. */
  knopf: string;
  onWahl: (buchung: BuchungZeile) => void;
  gesperrt?: boolean;
}) {
  return (
    <div className="bt-buchungen">
      {buchungen.map((b) => (
        <button
          key={`${b.umsatz_id}:${b.teil_id ?? 0}`}
          type="button"
          className="bt-buchung"
          data-buchung={b.umsatz_id}
          disabled={gesperrt}
          title={knopf}
          onClick={() => onWahl(b)}
        >
          <span className="bt-buchung__text">
            <span className="tabellenzeile__name">{b.titel}</span>
            <span className="tabellenzeile__unter">{b.unter}</span>
          </span>
          <span className="zahl fett">{b.betrag.text}</span>
          <span className="bt-buchung__pfeil" aria-hidden="true">
            →
          </span>
          <span className="nur-vorlesen">{knopf}</span>
        </button>
      ))}
    </div>
  );
}

export function Fehler({ text }: { text: string | null }) {
  if (!text) return null;
  return (
    <div className="hinweis hinweis--fehler" role="alert">
      {text}
    </div>
  );
}
