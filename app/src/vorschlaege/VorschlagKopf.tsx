// Kopf über einem vorausgefüllten Formular (R3): woraus vorausgefüllt wurde, was die KI ergänzt
// hat, und die zugehörigen Buchungen (zugeklappt). Alle Texte kommen fertig aus dem Kern.
// Schritt 7 · V: Beim Vertrag zuerst eine Übersicht mit den großen Angaben (Anbieter, Betrag,
// Rhythmus, Konto, nächste Fälligkeit, Sicherheit) und einer Betragsänderung; die Buchungen stehen
// dann zugeklappt am Ende des Formulars (`VorschlagBuchungen`).
// auch beim Umbuchungs-Formular; die Überschrift der Buchungen kommt aus dem Kern.
import { Abschnitt } from '../teile/Abschnitt';
import type { KiArbeitAnzeige } from '../vertrag/ki';
import type { Vorlage, VorschlagUebersicht } from '../vertrag/vorschlaege';
import './vorschlaege.css';

/** Die zugehörigen Buchungen, zugeklappt. */
export function VorschlagBuchungen({ vorlage }: { vorlage: Vorlage }) {
  return (
    <Abschnitt flach titel={vorlage.buchungen_titel} merkmale={{ 'data-vorschlag-buchungen': '' }}>
      <ul className="vs-buchungen">
        {vorlage.buchungen.map((b) => (
          <li key={b.umsatz_id} className="vs-buchung">
            <span className="vs-buchung__datum zahl">{b.datum}</span>
            <span className="vs-buchung__text">{b.text}</span>
            <span className="vs-buchung__betrag zahl">{b.betrag.text}</span>
          </li>
        ))}
      </ul>
    </Abschnitt>
  );
}

/** Große Angaben eines Vorschlags (oben im Dialog). */
export function Uebersicht({ u }: { u: VorschlagUebersicht }) {
  const angaben: [string, string][] = [
    ['Konto', u.konto],
    ['Nächste Fälligkeit', u.naechste],
    ['Bisher', u.zahlungen],
  ];
  return (
    <section className="vs-uebersicht" aria-label="Übersicht des Vorschlags" data-vorschlag-uebersicht>
      <div className="vs-uebersicht__kopf">
        <div className="vs-uebersicht__wer">
          <strong className="vs-uebersicht__titel">{u.titel}</strong>
          {u.anbieter && <span className="vs-uebersicht__anbieter">{u.anbieter}</span>}
          <span className="vs-uebersicht__gruppe">
            {u.gruppe}
            <span className={`pille pille--${u.sicherheit_ton === 'leise' ? 'neutral' : u.sicherheit_ton}`} data-vorschlag-sicherheit>
              {u.sicherheit}
            </span>
            <span className="vs-uebersicht__quelle">{u.sicherheit_quelle}</span>
          </span>
        </div>
        <div className="vs-uebersicht__betrag">
          <span className="zahl" data-vorschlag-betrag>
            {u.betrag.text}
          </span>
          <span className="vs-uebersicht__rhythmus">{u.rhythmus}</span>
        </div>
      </div>
      <dl className="vs-uebersicht__angaben">
        {angaben.map(([titel, wert]) => (
          <div key={titel}>
            <dt>{titel}</dt>
            <dd>{wert}</dd>
          </div>
        ))}
      </dl>
      {u.aenderung && (
        <p data-hinweis-stufe="achtung" className="hw hw--achtung hw--kasten vs-hinweis--achtung" role="note" data-vorschlag-aenderung>
          <span aria-hidden="true">▲</span> {u.aenderung}
        </p>
      )}
      {u.doppelt && <p className="vs-hinweis">{u.doppelt}</p>}
      {u.hinweis && <p className="vs-hinweis">{u.hinweis}</p>}
      {u.ki_hinweis && (
        <p className="vs-hinweis vs-hinweis--ki" data-vorschlag-ki-hinweis>
          <span className="pille pille--info">KI</span> {u.ki_hinweis}
        </p>
      )}
    </section>
  );
}

interface Eigenschaften {
  vorlage: Vorlage;
  /** Schritt 7 · V: Übersicht oben, Buchungen nicht im Kopf (sie stehen am Ende). */
  gegliedert?: boolean;
  /** „Mit KI ergänzen“ (nur wenn die KI noch nicht eingeordnet hat). */
  onKi?: () => void;
  /** Laufende Arbeit der KI (Stand aus dem Kern), solange sie läuft. */
  kiStand?: KiArbeitAnzeige | null;
  kiFehler?: string | null;
}

export function VorschlagKopf({ vorlage, gegliedert = false, onKi, kiStand, kiFehler }: Eigenschaften) {
  return (
    <div className={`vs-kopf${gegliedert ? ' vs-kopf--gegliedert' : ''}`} data-vorschlag-kopf>
      {gegliedert && vorlage.uebersicht && <Uebersicht u={vorlage.uebersicht} />}
      <p className="vs-kopf__hinweis">{vorlage.hinweis}</p>
      {vorlage.ki && (
        <p className="vs-kopf__ki" data-vorschlag-ki>
          <span className="pille pille--info">KI</span> {vorlage.ki}
        </p>
      )}
      {gegliedert && vorlage.ki_moeglich && onKi && (
        <div className="vs-kopf__ki-start" data-vorschlag-ki-start>
          {kiStand ? (
            <p className="vs-kopf__ki-lauf" role="status">
              <span className="vs-kreisel" aria-hidden="true" /> {kiStand.schritt}
              {kiStand.wartezeit && ` · ${kiStand.wartezeit}`}
            </p>
          ) : (
            <>
              <span className="vs-kopf__ki-text">Die KI hat diesen Vorschlag noch nicht eingeordnet.</span>
              <button type="button" className="knopf knopf--klein" onClick={onKi}>
                Mit KI ergänzen
              </button>
            </>
          )}
        </div>
      )}
      {kiFehler && (
        <div className="hinweis hinweis--fehler" role="alert">
          {kiFehler}
        </div>
      )}
      {!gegliedert && <VorschlagBuchungen vorlage={vorlage} />}
    </div>
  );
}
