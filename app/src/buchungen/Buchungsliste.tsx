import type { ReactNode } from 'react';
import { Hilfe } from '../teile/Hilfe';
import { Bankzeichen } from '../teile/Bankzeichen';
import { SortKopf, useSortierung } from '../teile/Sortieren';
import type { Kennzahl } from '../vertrag';
import type { BuchungenAnsicht, BuchungZeile, ErstattungMarke, HerkunftMarke } from '../vertrag/buchungen';
import { UmbuchungenUebersicht } from '../vorschlaege/UmbuchungenUebersicht';

interface Eigenschaften {
  ansicht: BuchungenAnsicht;
  gewaehlt: number | null;
  onWahl: (id: number) => void;
  onRechenweg: (kennzahl: Kennzahl) => void;
  onSeite: (seite: number) => void;
  /** Knöpfe rechts in der Summenzeile (z. B. „Filter ▾“). */
  aktionen?: ReactNode;
  /** Steht zwischen Summenzeile und Tabelle (z. B. die aufgeklappten Filter). */
  zusatz?: ReactNode;
  /**
   * Schritt 8 · S: Mehrfachauswahl. Ist sie an (nicht null), wählt ein Klick auf eine Zeile sie aus
   * oder ab, statt die Buchung zu öffnen.
   */
  auswahl?: Set<number> | null;
  onAuswahl?: (id: number) => void;
}

/** Schritt 8 · S: Schlagwörter einer Zeile als kleine Marken. */
function Schlagwoerter({ namen }: { namen?: string[] }) {
  if (!namen || namen.length === 0) return null;
  return (
    <span className="bu-schlagwoerter" data-schlagwoerter>
      <span className="nur-vorlesen">Schlagwörter: </span>
      {namen.map((n) => (
        <span key={n} className="bu-schlagwort" title={`Schlagwort: ${n}`}>
          {n}
        </span>
      ))}
    </span>
  );
}

/** „30.11.“ → „11-30“, damit innerhalb eines Monats nach Tag sortiert wird. */
const tagWert = (z: BuchungZeile) => z.datum.split('.').slice(0, 2).reverse().join('-');

/**
 * Kategorie als Pille; daneben ein kleines Zeichen, wenn die KI oder das Händlerwissen sie gesetzt hat
 * – damit man automatische Zuordnungen beim Durchsehen erkennt. Das Zeichen trägt den
 * ausgeschriebenen Text für Vorleseprogramme.
 */
function KategorieZelle({ zeile, marke, erstattung }: { zeile: BuchungZeile; marke?: HerkunftMarke; erstattung?: ErstattungMarke }) {
  return (
    <span className="bu-kategorie-zelle">
      <span className={`pille bu-pille bu-pille--${zeile.kategorie.art}`} title={zeile.kategorie.text}>
        {zeile.kategorie.text}
      </span>
      {marke && (
        <span className={`bu-herkunft bu-herkunft--${marke.art}`} title={marke.text} data-herkunft={marke.art}>
          <span aria-hidden="true">{marke.kurz}</span>
          <span className="nur-vorlesen">{marke.text}</span>
        </span>
      )}
      {/* Schritt 9 · G: „erstattet“, „teilweise erstattet“ oder „Erstattung“ (verbundene Gutschrift). */}
      {erstattung && (
        <span className={`bu-erstattet bu-erstattet--${erstattung.art}`} title={erstattung.text} data-erstattung={erstattung.art}>
          <span aria-hidden="true">{erstattung.kurz}</span>
          <span className="nur-vorlesen">{erstattung.text}</span>
        </span>
      )}
    </span>
  );
}

/** Tabelle der Buchungen mit Summenzeile oben und Blättern. Alle Texte kommen fertig aus dem Kern. */
export function Buchungsliste({ ansicht, gewaehlt, onWahl, onRechenweg, onSeite, aktionen, zusatz, auswahl = null, onAuswahl }: Eigenschaften) {
  const waehlend = auswahl !== null && onAuswahl !== undefined;
  const { sortiert, sortierung, waehlen } = useSortierung(ansicht.zeilen, {
    datum: tagWert,
    name: (z) => z.name,
    kategorie: (z) => z.kategorie.text,
    konto: (z) => z.konto,
    betrag: (z) => z.betrag.cent,
  });
  return (
    <>
      <div className="bu-fuss">
        <span>{ansicht.anzahl_text}</span>
        <span aria-hidden="true">·</span>
        <span>
          Einnahmen{' '}
          <button
            type="button"
            className="bu-summe-knopf zahl"
            data-kennzahl={ansicht.einnahmen.schluessel}
            title="Wie gerechnet?"
            onClick={() => onRechenweg(ansicht.einnahmen)}
          >
            {ansicht.einnahmen.betrag.text}
          </button>
        </span>
        <span aria-hidden="true">·</span>
        <span>
          Ausgaben{' '}
          <button
            type="button"
            className="bu-summe-knopf zahl"
            data-kennzahl={ansicht.ausgaben.schluessel}
            title="Wie gerechnet?"
            onClick={() => onRechenweg(ansicht.ausgaben)}
          >
            {ansicht.ausgaben.betrag.text}
          </button>
        </span>
        <Hilfe titel="Einnahmen und Ausgaben">{ansicht.hinweis_umbuchungen}</Hilfe>
        {ansicht.umbuchungen && (
          <>
            <span aria-hidden="true">·</span>
            <UmbuchungenUebersicht uebersicht={ansicht.umbuchungen} onWahl={onWahl} />
          </>
        )}
        {aktionen && (
          <span className="bu-fuss__aktionen">
            <span className="karte__hinweis">{waehlend ? 'Zeile anklicken wählt sie aus' : 'Zeile anklicken öffnet die Buchung'}</span>
            {aktionen}
          </span>
        )}
      </div>
      {zusatz}
      {ansicht.erstattung_hinweis && (
        <p className="bu-herkunft-hinweis" role="status" data-erstattung-hinweis>
          {ansicht.erstattung_hinweis}
        </p>
      )}
      {ansicht.herkunft_hinweis && (
        <p className="bu-herkunft-hinweis" role="status" data-herkunft-hinweis>
          {ansicht.herkunft_hinweis}
        </p>
      )}
      <div className="schiebekasten">
        <div className={`tabelle bu-tabelle${waehlend ? " bu-tabelle--waehlen" : ""}`}>
          <div className="tabelle__kopf">
            <SortKopf spalte="datum" sortierung={sortierung} onWahl={waehlen}>
              Datum
            </SortKopf>
            <SortKopf spalte="name" sortierung={sortierung} onWahl={waehlen}>
              Gegenpartei · Verwendungszweck
            </SortKopf>
            <SortKopf spalte="kategorie" sortierung={sortierung} onWahl={waehlen}>
              Kategorie
            </SortKopf>
            <SortKopf spalte="konto" sortierung={sortierung} onWahl={waehlen}>
              Konto
            </SortKopf>
            <SortKopf spalte="betrag" sortierung={sortierung} onWahl={waehlen} rechts>
              Betrag
            </SortKopf>
          </div>
          {ansicht.zeilen.length === 0 && <p className="karte__leer">{ansicht.leer_text}</p>}
          {sortiert.map((z) => (
            <button
              key={z.id}
              type="button"
              className={`tabellenzeile${waehlend ? ' bu-zeile--waehlbar' : ''}`}
              data-buchung-zeile={z.id}
              aria-expanded={waehlend ? undefined : z.id === gewaehlt}
              aria-pressed={waehlend ? auswahl.has(z.id) : undefined}
              onClick={() => (waehlend ? onAuswahl(z.id) : onWahl(z.id))}
            >
              <span className="zahl bu-datum">
                {waehlend && (
                  <span className="bu-haekchen" aria-hidden="true">
                    {auswahl.has(z.id) ? '✓' : ''}
                  </span>
                )}
                {z.datum}
              </span>
              <span className="bu-text">
                <span className="tabellenzeile__name">{z.name}</span>
                <Schlagwoerter namen={ansicht.schlagwort_marken?.[String(z.id)]} />
                {z.zweck && <span className="bu-zweck">{z.zweck}</span>}
              </span>
              <KategorieZelle
                zeile={z}
                marke={ansicht.herkunft_marken?.[String(z.id)]}
                erstattung={ansicht.erstattung_marken?.[String(z.id)]}
              />
              <span className="bu-konto-zelle">
                <Bankzeichen konto={z.konto} groesse="klein" />
                <span className="bu-konto">{z.konto}</span>
                <span className="tabellenzeile__unter">{z.stufe}</span>
              </span>
              <span className={`zahl rechts fett${z.eingang ? ' bu-eingang' : ''}`}>{z.betrag.text}</span>
            </button>
          ))}
        </div>
      </div>
      {ansicht.seiten > 1 && (
        <nav className="bu-seiten" aria-label="Seiten">
          <button
            type="button"
            className="knopf knopf--klein"
            disabled={ansicht.seite <= 1}
            onClick={() => onSeite(ansicht.seite - 1)}
          >
            ← Zurück
          </button>
          <span>{ansicht.seiten_text}</span>
          <button
            type="button"
            className="knopf knopf--klein knopf--text knopf--weiter"
            disabled={ansicht.seite >= ansicht.seiten}
            onClick={() => onSeite(ansicht.seite + 1)}
          >
            Weiter →
          </button>
        </nav>
      )}
    </>
  );
}
