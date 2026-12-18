// Schritt 10 · B2a: Budget ändern – der Regler mit Vorschau.
// Ziehen (oder Pfeiltasten) zeigt **nur die Wirkung**: Hochrechnung, „frei bis Monatsende“, „Übrig
// laut Plan“ – alles fertige Texte aus dem Kern (`plan_budget_vorschau`). Gespeichert wird erst mit
// „Übernehmen“; „Zurücksetzen“ verwirft. Danach kommt eine Meldung mit „Rückgängig“ – ein echter
// Vorgang im Kern, nicht nur in der Oberfläche.
// Der Regler ist ein gewöhnliches Schiebefeld über dem Balken: Sein Wert sind ganze Cent, die Lage
// von Balken und Linie sind Promille-Werte aus dem Kern. Hier wird nichts gerechnet.
import { useCallback, useEffect, useId, useRef, useState } from 'react';
import { aufrufen, fehlertext } from '../api';
import { datenGeaendert } from '../ansicht';
import { Dialog } from '../teile/Dialog';
import { melden } from '../teile/Meldungen';
import type { BudgetBalken, BudgetVorschau, BudgetZiel } from '../vertrag/plan';
import './budget.css';

/** Speichert und meldet mit „Rückgängig“. Von überall nutzbar (Regler, Dialog, später Befehlsleiste). */
export async function budgetUebernehmen(ziel: BudgetZiel, betrag: number): Promise<void> {
  const g = await aufrufen('plan_budget_setzen', { ziel, betrag });
  datenGeaendert();
  melden(g.meldung, 'gut', {
    text: 'Rückgängig',
    tun: () => {
      aufrufen('plan_budget_zuruecknehmen', { vorgang: g.vorgang })
        .then((m) => {
          datenGeaendert();
          melden(m);
        })
        .catch((grund: unknown) => melden(fehlertext(grund), 'fehler'));
    },
  });
}

/** Der Balken eines Budgets ohne Regler: verbraucht, hochgerechnet (schraffiert), Budgetlinie. */
export function BudgetBalkenAnsicht({ balken }: { balken: BudgetBalken }) {
  return (
    <span className="bud-balken dg-schiene" role="img" aria-label={balken.text} data-budget-balken>
      {balken.hochgerechnet !== null && (
        <span className={`bud-balken__hoch${balken.hochrechnung_ueber ? ' bud-balken__hoch--ueber' : ''}`} style={{ width: `${balken.hochgerechnet / 10}%` }} data-budget-hoch />
      )}
      <span className={`dg-schiene__fuellung${balken.ueber ? ' dg-schiene__fuellung--warnung' : ''}`} style={{ width: `${balken.verbraucht / 10}%` }} data-budget-verbraucht />
      <span className="dg-schiene__marke bud-balken__linie" style={{ left: `${balken.budget / 10}%` }} data-budget-linie />
    </span>
  );
}

interface ReglerEigenschaften {
  ziel: BudgetZiel;
  /** Nach „Übernehmen“ (gespeichert). */
  onFertig?: () => void;
  /** Im Dialog stehen „Übernehmen“ und „Zurücksetzen“ in der Fußleiste – dann hier keine Knöpfe. */
  onStand?: (stand: { vorschau: BudgetVorschau | null; laeuft: boolean; uebernehmen: () => void; zuruecksetzen: () => void }) => void;
  /** Kompakt (in einer Tabellenzeile oder Kachel): ohne Sätze zur Wirkung, bis etwas verändert ist. */
  kompakt?: boolean;
}

/**
 * Balken mit ziehbarer Budgetlinie. Lädt den gespeicherten Stand, fragt beim Ziehen die Wirkung ab
 * (kurz verzögert) und zeigt sie. Nichts wird gespeichert, bis „Übernehmen“ gedrückt ist.
 */
export function BudgetRegler({ ziel, onFertig, onStand, kompakt = false }: ReglerEigenschaften) {
  const id = useId();
  const [stand, setStand] = useState<BudgetVorschau | null>(null);
  const [vorschau, setVorschau] = useState<BudgetVorschau | null>(null);
  // Wert des Schiebefelds (Cent) – folgt dem Zeiger sofort; die Wirkung kommt kurz danach aus dem Kern.
  const [wert, setWert] = useState<number | null>(null);
  const [fehler, setFehler] = useState<string | null>(null);
  const [laeuft, setLaeuft] = useState(false);
  const uhr = useRef<number | undefined>(undefined);
  const lauf = useRef(0);
  const zielText = JSON.stringify(ziel);

  useEffect(() => {
    let aktuell = true;
    setStand(null);
    setVorschau(null);
    setWert(null);
    setFehler(null);
    aufrufen('plan_budget_vorschau', { ziel: JSON.parse(zielText) as BudgetZiel, betrag: null })
      .then((v) => {
        if (!aktuell) return;
        setStand(v);
        setVorschau(v);
        setWert(v.regler.wert);
      })
      .catch((g: unknown) => aktuell && setFehler(fehlertext(g)));
    return () => {
      aktuell = false;
      window.clearTimeout(uhr.current);
    };
  }, [zielText]);

  const fragen = useCallback(
    (betrag: number, sofort: boolean) => {
      window.clearTimeout(uhr.current);
      lauf.current += 1;
      const meiner = lauf.current;
      const los = () =>
        aufrufen('plan_budget_vorschau', { ziel: JSON.parse(zielText) as BudgetZiel, betrag })
          .then((v) => {
            if (lauf.current !== meiner) return;
            setVorschau(v);
            setFehler(null);
          })
          .catch((g: unknown) => lauf.current === meiner && setFehler(fehlertext(g)));
      if (sofort) void los();
      else uhr.current = window.setTimeout(() => void los(), 120);
    },
    [zielText],
  );

  const zuruecksetzen = useCallback(() => {
    if (!stand) return;
    window.clearTimeout(uhr.current);
    lauf.current += 1;
    setVorschau(stand);
    setWert(stand.regler.wert);
    setFehler(null);
  }, [stand]);

  const uebernehmen = useCallback(() => {
    if (!vorschau || vorschau.unveraendert) return;
    setLaeuft(true);
    setFehler(null);
    budgetUebernehmen(vorschau.ziel, vorschau.betrag.cent)
      .then(() => onFertig?.())
      .catch((g: unknown) => setFehler(fehlertext(g)))
      .finally(() => setLaeuft(false));
  }, [vorschau, onFertig]);

  const melder = useRef(onStand);
  melder.current = onStand;
  useEffect(() => {
    melder.current?.({ vorschau, laeuft, uebernehmen, zuruecksetzen });
  }, [vorschau, laeuft, uebernehmen, zuruecksetzen]);

  if (!vorschau || !stand || wert === null) {
    return fehler ? (
      <p className="hinweis hinweis--fehler" role="alert">
        {fehler}
      </p>
    ) : (
      <p className="leise">Lädt …</p>
    );
  }

  const r = stand.regler;
  const veraendert = !vorschau.unveraendert;
  const wartet = vorschau.betrag.cent !== wert;
  return (
    <div className={`bud${kompakt ? ' bud--kompakt' : ''}${veraendert ? ' bud--vorschau' : ''}`} data-budget-regler data-veraendert={veraendert ? 'ja' : 'nein'}>
      <div className="bud__kopf">
        <label className="bud__titel" htmlFor={id}>
          Budget {vorschau.name}
        </label>
        <span className="bud__betrag zahl" data-budget-betrag data-kennzahl={vorschau.betrag_schluessel}>
          {vorschau.betrag.text}
        </span>
        {veraendert && vorschau.bisher && (
          <span className="bud__bisher" data-budget-bisher>
            bisher {vorschau.bisher.text}
          </span>
        )}
        {veraendert && <span className="pille pille--neutral bud__marke">Vorschau – noch nicht gespeichert</span>}
      </div>
      <div className="bud__regler">
        <BudgetBalkenAnsicht balken={vorschau.balken} />
        <input
          id={id}
          className="bud__schieber"
          type="range"
          min={r.min}
          max={r.max}
          step={r.schritt}
          value={wert}
          aria-valuetext={`${vorschau.betrag.text}${wartet ? ' …' : ''}`}
          aria-describedby={`${id}-wirkung`}
          data-budget-schieber
          onChange={(e) => {
            const neu = Number(e.target.value);
            setWert(neu);
            fragen(neu, false);
          }}
        />
        <span className="bud__enden dg-schrift" aria-hidden="true">
          <span>{r.min_text}</span>
          <span>{r.max_text}</span>
        </span>
      </div>
      <ul className={`bud__wirkung${wartet ? ' bud__wirkung--wartet' : ''}`} id={`${id}-wirkung`} aria-live="polite" data-budget-wirkung>
        <li>
          <span className="zahl" data-kennzahl={vorschau.verbraucht_schluessel}>
            {vorschau.verbraucht.text}
          </span>{' '}
          ausgegeben · {vorschau.stand}
        </li>
        {(!kompakt || veraendert) && vorschau.wirkung.map((w) => <li key={w}>{w}</li>)}
      </ul>
      {fehler && (
        <p className="hinweis hinweis--fehler" role="alert">
          {fehler}
        </p>
      )}
      {!onStand && (veraendert || !kompakt) && (
        <div className="bud__knoepfe">
          <button type="button" className="knopf knopf--klein knopf--dunkel" disabled={!veraendert || laeuft || wartet} data-budget-uebernehmen onClick={uebernehmen}>
            Übernehmen
          </button>
          <button type="button" className="knopf knopf--klein" disabled={!veraendert || laeuft} data-budget-zuruecksetzen onClick={zuruecksetzen}>
            Zurücksetzen
          </button>
        </div>
      )}
    </div>
  );
}

/** „Budget festlegen“ als Dialog (Aktionsmenü der Auswertungen, Monatsblatt, Start). */
export function BudgetDialog({ ziel, onSchliessen }: { ziel: BudgetZiel; onSchliessen: () => void }) {
  const [stand, setStand] = useState<{ vorschau: BudgetVorschau | null; laeuft: boolean; uebernehmen: () => void; zuruecksetzen: () => void } | null>(null);
  const v = stand?.vorschau ?? null;
  return (
    <Dialog
      titel={v?.titel ?? 'Budget festlegen'}
      untertitel={v ? `Zählt auf ${v.konto} · gilt ab ${v.monat} für jeden Monat` : undefined}
      breite="mittel"
      onSchliessen={onSchliessen}
      merkmale={{ 'data-budget-dialog': '' }}
      fuss={
        <>
          <button type="button" className="knopf" onClick={onSchliessen}>
            Abbrechen
          </button>
          <button type="button" className="knopf" disabled={!v || v.unveraendert || stand?.laeuft} data-budget-zuruecksetzen onClick={() => stand?.zuruecksetzen()}>
            Zurücksetzen
          </button>
          <button type="button" className="knopf knopf--haupt" disabled={!v || v.unveraendert || stand?.laeuft} data-budget-uebernehmen onClick={() => stand?.uebernehmen()}>
            {v?.neu ? 'Budget anlegen' : 'Übernehmen'}
          </button>
        </>
      }
    >
      <div className="bud-dialog">
        <BudgetRegler ziel={ziel} onFertig={onSchliessen} onStand={setStand} />
        <p className="karte__hinweis">Die Linie ziehen oder mit den Pfeiltasten verschieben zeigt nur die Wirkung. Gespeichert wird erst mit dem roten Knopf.</p>
      </div>
    </Dialog>
  );
}
