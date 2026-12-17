// Schritt 10 · R: Start-Kacheln „Monatsbericht“ und „Budgets im Blick“ sowie die Zeile der
// Budget-Hochrechnung (auch im Monatsblatt). Alle Texte und Zahlen kommen fertig aus dem Kern;
// eine Zahl öffnet ihren Rechenweg (`onRechenweg` bekommt den Kennzahl-Namen).
import { useState } from 'react';
import { BudgetBalkenAnsicht, BudgetRegler } from '../plan/Budget'; // Schritt 10 · B2a
import './berichte.css';
import { kontextSetzen } from '../teile/ImKopf';
import { springen } from '../springen';
import type { Kennzahl } from '../vertrag';
import type { BudgetsKachel, Hochrechnung, MonatsberichtKachel } from '../vertrag/berichte';

/**
 * „Bei diesem Tempo: etwa 520 € von 450 €“ – der Satz kommt aus dem Kern; ein Klick zeigt den
 * Rechenweg. Über der Schwelle steht zusätzlich „Achtung“ mit dem voraussichtlichen Mehr.
 */
export function HochrechnungZeile({ hochrechnung, onRechenweg }: { hochrechnung: Hochrechnung; onRechenweg: (k: Kennzahl) => void }) {
  const k = hochrechnung.kennzahl;
  // Der Satz des Kerns enthält den Betrag der Kennzahl: davor und danach unverändert zeigen.
  const [davor, danach] = hochrechnung.text.split(k.betrag.text, 2);
  return (
    <span className={`hochrechnung${hochrechnung.ueber_schwelle ? ' hochrechnung--ueber' : ''}`} data-hochrechnung={hochrechnung.posten_id}>
      <button
        type="button"
        className="hochrechnung__knopf"
        title="Wie gerechnet?"
        aria-label={`${hochrechnung.name}: ${hochrechnung.text} – Wie gerechnet?`}
        onClick={() => onRechenweg(k)}
      >
        {danach === undefined ? (
          hochrechnung.text
        ) : (
          <>
            {davor}
            <span className="zahl" data-kennzahl={k.schluessel}>
              {k.betrag.text}
            </span>
            {danach}
          </>
        )}
      </button>
      {hochrechnung.hinweis && <span className="pille pille--achtung">{hochrechnung.hinweis}</span>}
    </span>
  );
}

interface MonatsberichtEigenschaften {
  kachel: MonatsberichtKachel;
  kennzahlen: Kennzahl[];
  onRechenweg: (k: Kennzahl) => void;
}

export function MonatsberichtKachelAnsicht({ kachel, kennzahlen, onRechenweg }: MonatsberichtEigenschaften) {
  const ueberschuss = kennzahlen.find((k) => k.schluessel === kachel.ueberschuss);
  return (
    <section className="karte bk" aria-labelledby="start-monatsbericht-titel" data-start-kachel="monatsbericht">
      <div className="bk__kopf">
        <h2 id="start-monatsbericht-titel" className="bk__titel">
          {kachel.titel}
        </h2>
        <button
          type="button"
          className="knopf knopf--klein knopf--text knopf--weiter"
          data-monatsbericht-oeffnen
          onClick={() => springen({ seite: 'auswertungen', reiter: 'monatsbericht', id: kachel.sprung_id })}
        >
          Lesen →
        </button>
      </div>
      {ueberschuss && (
        <div className="bk__summe">
          <span className="bk__summe-titel">Überschuss</span>
          <button type="button" className="bk__wert" title="Wie gerechnet?" aria-label={`Überschuss: ${ueberschuss.betrag.text} – Wie gerechnet?`} onClick={() => onRechenweg(ueberschuss)}>
            <span className="zahl" data-kennzahl={ueberschuss.schluessel}>
              {ueberschuss.betrag.text}
            </span>
          </button>
          {kachel.vorlaeufig && <span className="pille pille--achtung">vorläufig</span>}
          {kachel.ungelesen && <span className="pille pille--info">neu</span>}
        </div>
      )}
      {kachel.punkte.length > 0 && (
        <ul className="bk__punkte">
          {kachel.punkte.map((p) => (
            <li key={p}>{p}</li>
          ))}
        </ul>
      )}
    </section>
  );
}

interface BudgetsEigenschaften {
  kachel: BudgetsKachel;
  onRechenweg: (k: Kennzahl) => void;
}

export function BudgetsKachelAnsicht({ kachel, onRechenweg }: BudgetsEigenschaften) {
  // Schritt 10 · B2a: das Budget, dessen Linie gerade gezogen wird (Vorschau, nichts gespeichert).
  const [offen, setOffen] = useState<number | null>(null);
  return (
    <section className="karte bk" aria-labelledby="start-budgets-titel" data-start-kachel="budgets_im_blick">
      <div className="bk__kopf">
        <h2 id="start-budgets-titel" className="bk__titel">
          Budgets im Blick
        </h2>
        <button
          type="button"
          className="knopf knopf--klein knopf--text knopf--weiter"
          onClick={() => {
            kontextSetzen('zeitraum', kachel.monat);
            springen({ seite: 'plan', reiter: 'monatsblatt', id: null });
          }}
        >
          Monatsblatt →
        </button>
      </div>
      <p className="bk__unter">{kachel.untertitel}</p>
      <ul className="bk__budgets">
        {kachel.zeilen.map((z) => (
          <li key={z.posten_id} className="bk__budget" data-budget={z.posten_id}>
            <div className="bk__budget-kopf">
              <span className="bk__budget-name">{z.name}</span>
              <span className="bk__budget-zahlen">
                <span data-kennzahl={`${z.schluessel}:ist`}>{z.ist.text}</span>
                <span className="leise">
                  {' '}
                  von <span data-kennzahl={`${z.schluessel}:plan`}>{z.plan.text}</span>
                </span>
              </span>
            </div>
            {/* Schritt 10 · B2a: Balken aus fertigen Werten des Kerns; „Budget ziehen“ öffnet den Regler. */}
            {offen === z.posten_id ? (
              <BudgetRegler ziel={{ posten_id: z.posten_id, kategorie_id: null }} kompakt onFertig={() => setOffen(null)} />
            ) : (
              z.balken && <BudgetBalkenAnsicht balken={z.balken} />
            )}
            <div className="bk__budget-fuss">
              {z.hochrechnung ? (
                <HochrechnungZeile hochrechnung={z.hochrechnung} onRechenweg={onRechenweg} />
              ) : (
                <span className={`hochrechnung${z.zustand === 'achtung' ? ' hochrechnung--ueber' : ''}`}>{z.stand}</span>
              )}
              {z.balken && (
                <button
                  type="button"
                  className="knopf knopf--klein knopf--text"
                  aria-expanded={offen === z.posten_id}
                  aria-label={`Budget ${z.name} mit dem Regler ändern`}
                  data-budget-aendern={z.posten_id}
                  onClick={() => setOffen((o) => (o === z.posten_id ? null : z.posten_id))}
                >
                  {offen === z.posten_id ? 'Regler schließen' : 'Budget ziehen'}
                </button>
              )}
            </div>
          </li>
        ))}
      </ul>
    </section>
  );
}
