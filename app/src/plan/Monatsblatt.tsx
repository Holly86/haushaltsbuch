import { BudgetBalkenAnsicht, BudgetRegler } from './Budget'; // Schritt 10 · B2a
import { Fragment, useCallback, useEffect, useState, type KeyboardEvent } from 'react';
import { datenGeaendert } from '../ansicht';
import { aufrufen, fehlertext, imProgramm } from '../api';
import type { Kennzahl as KennzahlDaten } from '../vertrag';
import type { BetragFrage, Blattzeile } from '../vertrag/plan';
import { Abschnitt } from '../teile/Abschnitt';
import { Hilfe } from '../teile/Hilfe';
import { kontextLesen, kontextSetzen } from '../teile/ImKopf';
import { Kennzahl } from '../teile/Kennzahl';
import { BuchungenPanel } from './BuchungenPanel';
import { KopfKontext, MonatWahl } from './MonatImKopf';
import { useGeladen } from './laden';
import { PostenPanel } from './PostenPanel';
import { RechenwegPanel } from './RechenwegPanel';
import { HochrechnungZeile } from '../auswertung/BerichtKacheln';
import { Rechenweg } from '../teile/Rechenweg';
import { springen, springenMitFilter } from '../springen';

type Panel =
  | { art: 'posten'; id: number | null }
  | { art: 'buchungen'; id: number }
  | { art: 'rechenweg'; id: null; kennzahl: KennzahlDaten }
  | null;

interface Frage {
  zeile: Blattzeile;
  betrag: string;
  frage: BetragFrage;
}

const SPALTEN = [
  { titel: 'Posten', rechts: false },
  { titel: 'Konto', rechts: false },
  { titel: 'Fällig', rechts: false },
  { titel: 'Plan', rechts: true },
  { titel: 'Ist', rechts: true },
  { titel: 'Offen', rechts: true },
  { titel: 'Abweichung', rechts: true },
  { titel: 'Stand', rechts: false },
];

/** Gleiche Spaltenbreiten in Kopf und allen Gruppen, damit die Spalten untereinander stehen. */
function Spalten() {
  return (
    <colgroup>
      <col />
      <col className="blatt__spalte-konto" />
      <col className="blatt__spalte-faellig" />
      <col className="blatt__spalte-betrag" />
      <col className="blatt__spalte-betrag" />
      <col className="blatt__spalte-betrag" />
      <col className="blatt__spalte-betrag" />
      <col className="blatt__spalte-stand" />
    </colgroup>
  );
}

/**
 * Erledigt = so gebucht wie geplant (der Kern schreibt dann genau „erledigt“). Solche Zeilen sind
 * eingeklappt; Abweichungen, Offenes und Budgets bleiben sichtbar.
 */
function erledigt(zeile: Blattzeile): boolean {
  return zeile.erledigt;
}

/**
 * Das Monatsblatt: Plan, Ist, offen und Abweichung je Planposten. Sieht aus wie eine ruhige Ansicht;
 * ein Klick auf den Planbetrag macht daraus ein Eingabefeld. Alle Zahlen kommen fertig aus dem Kern.
 */
export function Monatsblatt() {
  // Gleicher Monat wie zuletzt in Buchungen oder Monatsabschluss (nur für diese Sitzung).
  const [monat, setMonat] = useState<string | null>(() => kontextLesen('zeitraum'));
  const [erledigteZeigen, setErledigteZeigen] = useState<string[]>([]);
  const { daten: blatt, fehler: ladefehler } = useGeladen(
    () => aufrufen('plan_monatsblatt', { monat }),
    monat ?? 'laufend',
    true, // Ladefehler mit „Erneut laden“ zeigt der Seitenbereich.
  );
  const [panel, setPanel] = useState<Panel>(null);
  // Schritt 10 · B2a: die Zeile, in der gerade die Budgetlinie gezogen wird.
  const [budgetOffen, setBudgetOffen] = useState<number | null>(null);

  useEffect(() => {
    if (blatt) kontextSetzen('zeitraum', blatt.monat);
  }, [blatt]);
  // Kennt der Kern den gemerkten Monat nicht, gilt der laufende.
  useEffect(() => {
    if (ladefehler && !blatt && monat !== null) setMonat(null);
  }, [ladefehler, blatt, monat]);
  const [bearbeiten, setBearbeiten] = useState<{ id: number; wert: string } | null>(null);
  const [frage, setFrage] = useState<Frage | null>(null);
  const [fehler, setFehler] = useState<string | null>(null);
  const [meldung, setMeldung] = useState<string | null>(null);

  const wechseln = (ziel: string | null) => {
    setPanel(null);
    setBearbeiten(null);
    setFrage(null);
    setFehler(null);
    setMeldung(null);
    setMonat(ziel);
  };

  const panelSchliessen = useCallback(() => {
    setPanel((bisher) => {
      if (bisher && bisher.id !== null) {
        const wahl = `[data-plan-${bisher.art}="${bisher.id}"]`;
        requestAnimationFrame(() => document.querySelector<HTMLElement>(wahl)?.focus());
      }
      return null;
    });
  }, []);

  /** Eingabe fertig: Der Kern liest den Betrag und formuliert die Rückfrage. */
  const eingabeFertig = (zeile: Blattzeile) => {
    if (!bearbeiten || !blatt) return;
    const betrag = bearbeiten.wert;
    if (betrag.trim() === zeile.plan_eingabe) {
      setBearbeiten(null);
      return;
    }
    setFehler(null);
    aufrufen('plan_betrag_frage', { id: zeile.posten_id, monat: blatt.monat, betrag })
      .then((antwort) => {
        setBearbeiten(null);
        setFrage(antwort.unveraendert ? null : { zeile, betrag, frage: antwort });
      })
      .catch((grund: unknown) => setFehler(fehlertext(grund)));
  };

  const aendern = (dauerhaft: boolean) => {
    if (!frage || !blatt) return;
    aufrufen('plan_betrag_aendern', {
      id: frage.zeile.posten_id,
      monat: blatt.monat,
      betrag: frage.betrag,
      dauerhaft,
    })
      .then(() => {
        setFrage(null);
        datenGeaendert();
        if (!imProgramm) setMeldung('Vorschau: Hier würde jetzt gespeichert. Es wurde nichts geändert.');
      })
      .catch((grund: unknown) => setFehler(fehlertext(grund)));
  };

  const beiTaste = (ereignis: KeyboardEvent<HTMLInputElement>, zeile: Blattzeile) => {
    if (ereignis.key === 'Enter') {
      ereignis.preventDefault();
      eingabeFertig(zeile);
    } else if (ereignis.key === 'Escape') {
      // Nur das Eingabefeld schließen, nicht ein offenes Seitenpanel.
      ereignis.stopPropagation();
      ereignis.nativeEvent.stopImmediatePropagation();
      setBearbeiten(null);
      setFehler(null);
    }
  };

  /** Zeile mit Plan, Ist, Offen, Abweichung, Stand – und darunter ggf. die Rückfrage zum Planbetrag. */
  const zeileZeigen = (zeile: Blattzeile) => (
    <Fragment key={zeile.posten_id}>
      <tr className="blatt__zeile" data-gewaehlt={panel?.id === zeile.posten_id}>
        <td>
          <button
            type="button"
            className="blatt__knopf blatt__name"
            data-plan-posten={zeile.posten_id}
            title="Planposten ansehen und ändern"
            onClick={() => setPanel({ art: 'posten', id: zeile.posten_id })}
          >
            {zeile.name}
          </button>
          {zeile.ausnahme && <span className="pille pille--info plan-marke">nur dieser Monat</span>}
          {zeile.hinweis && (
            <span className="blatt__hinweis" data-tageswechsel>
              {zeile.hinweis}
            </span>
          )}
          {/* Schritt 10 · R: Hochrechnung bis Monatsende (nur Budgets im laufenden Monat). */}
          {zeile.hochrechnung && (
            <HochrechnungZeile hochrechnung={zeile.hochrechnung} onRechenweg={(kennzahl) => setPanel({ art: 'rechenweg', id: null, kennzahl })} />
          )}
          {/* Schritt 10 · B2a: Balken des Budgets (verbraucht, hochgerechnet, Budget); im laufenden Monat
              lässt sich die Budgetlinie ziehen – erst als Vorschau. */}
          {zeile.balken && (
            <span className="blatt__budget">
              <BudgetBalkenAnsicht balken={zeile.balken} />
              {blatt?.laufend && (
                <button
                  type="button"
                  className="knopf knopf--klein knopf--text"
                  aria-expanded={budgetOffen === zeile.posten_id}
                  aria-label={`Budget ${zeile.name} mit dem Regler ändern`}
                  data-budget-aendern={zeile.posten_id}
                  onClick={() => setBudgetOffen((o) => (o === zeile.posten_id ? null : zeile.posten_id))}
                >
                  {budgetOffen === zeile.posten_id ? 'Regler schließen' : 'Budget ziehen'}
                </button>
              )}
            </span>
          )}
          {/* Schmal: das Konto unter dem Namen statt in einer eigenen Spalte. */}
          <span className="blatt__konto-schmal">{zeile.konto}</span>
        </td>
        <td className="blatt__leise blatt__konto">{zeile.konto}</td>
        <td className="blatt__leise zahl">{zeile.faellig}</td>
        <td className="rechts">
          {bearbeiten?.id === zeile.posten_id ? (
            <input
              className="eingabe blatt__eingabe"
              aria-label={`Planbetrag ${zeile.name} in Euro`}
              inputMode="decimal"
              autoFocus
              value={bearbeiten.wert}
              onFocus={(e) => e.target.select()}
              onChange={(e) => setBearbeiten({ id: zeile.posten_id, wert: e.target.value })}
              onKeyDown={(e) => beiTaste(e, zeile)}
              onBlur={() => eingabeFertig(zeile)}
            />
          ) : (
            <button
              type="button"
              className="blatt__knopf zahl"
              title="Planbetrag ändern"
              aria-label={`Planbetrag ${zeile.name} ändern, bisher ${zeile.plan.text}`}
              onClick={() => {
                setFrage(null);
                setFehler(null);
                setBearbeiten({ id: zeile.posten_id, wert: zeile.plan_eingabe });
              }}
            >
              <span data-kennzahl={`${zeile.schluessel}:plan`}>{zeile.plan.text}</span>
            </button>
          )}
        </td>
        <td className="rechts">
          {zeile.ist ? (
            <button
              type="button"
              className="blatt__knopf zahl"
              data-plan-buchungen={zeile.posten_id}
              title="Zugehörige Buchungen zeigen"
              aria-label={`Ist ${zeile.name}: ${zeile.ist.text}, Buchungen zeigen`}
              onClick={() => setPanel({ art: 'buchungen', id: zeile.posten_id })}
            >
              <span data-kennzahl={`${zeile.schluessel}:ist`}>{zeile.ist.text}</span>
            </button>
          ) : (
            <button
              type="button"
              className="blatt__knopf blatt__leise"
              data-plan-buchungen={zeile.posten_id}
              title="Noch nichts gebucht – Buchung von Hand zuordnen"
              aria-label={`Ist ${zeile.name}: noch nichts gebucht, Buchung zuordnen`}
              onClick={() => setPanel({ art: 'buchungen', id: zeile.posten_id })}
            >
              –
            </button>
          )}
        </td>
        <td className="rechts zahl">
          {zeile.offen && <span data-kennzahl={`${zeile.schluessel}:offen`}>{zeile.offen.text}</span>}
        </td>
        <td className="rechts zahl">
          {zeile.abweichung && <span data-kennzahl={`${zeile.schluessel}:abweichung`}>{zeile.abweichung.text}</span>}
        </td>
        <td>
          <span className={`pille pille--${zeile.zustand}`}>{zeile.stand}</span>
        </td>
      </tr>
      {budgetOffen === zeile.posten_id && zeile.balken && (
        <tr className="blatt__frage blatt__regler">
          <td colSpan={8}>
            <BudgetRegler ziel={{ posten_id: zeile.posten_id, kategorie_id: null }} onFertig={() => setBudgetOffen(null)} />
          </td>
        </tr>
      )}
      {frage?.zeile.posten_id === zeile.posten_id && (
        <tr className="blatt__frage">
          <td colSpan={8}>
            <div className="blatt__frage-inhalt" role="group" aria-label="Planbetrag ändern">
              <span>{frage.frage.text}</span>
              <button type="button" className="knopf knopf--dunkel" autoFocus onClick={() => aendern(false)}>
                {frage.frage.nur_monat}
              </button>
              <button type="button" className="knopf" onClick={() => aendern(true)}>
                {frage.frage.dauerhaft}
              </button>
              <button type="button" className="knopf" onClick={() => setFrage(null)}>
                Abbrechen
              </button>
            </div>
          </td>
        </tr>
      )}
    </Fragment>
  );

  return (
    <>
      <KopfKontext>
        <MonatWahl onVorher={blatt ? () => wechseln(blatt.vorher) : null} onNachher={blatt ? () => wechseln(blatt.nachher) : null}>
          <span className="monat-wahl__name" aria-live="polite" data-monat-titel>
            {blatt?.titel ?? ''}
          </span>
        </MonatWahl>
        {blatt && !blatt.laufend && (
          <button type="button" className="knopf knopf--klein" onClick={() => wechseln(null)}>
            Laufender Monat
          </button>
        )}
      </KopfKontext>

      {fehler && (
        <div className="hinweis hinweis--fehler" role="alert">
          {fehler}
        </div>
      )}
      {meldung && (
        <div className="hinweis hinweis--info" role="status">
          {meldung}
        </div>
      )}

      {blatt && (
        <div className="blatt-oben">
          {!blatt.leer && (
            <>
              <Kennzahl
                titel={blatt.plan_kennzahl.titel}
                wert={blatt.plan_kennzahl.betrag}
                schluessel={blatt.plan_kennzahl.schluessel}
                untertitel={blatt.plan_kennzahl.untertitel}
                hilfe={blatt.uebrig_hinweis}
                onRechenweg={() => setPanel({ art: 'rechenweg', id: null, kennzahl: blatt.plan_kennzahl })}
              />
              <Kennzahl
                titel={blatt.ueberschuss_titel}
                wert={blatt.ueberschuss.betrag}
                schluessel={blatt.ueberschuss.schluessel}
                untertitel={blatt.ueberschuss_unter}
                hilfe={
                  <>
                    {blatt.ueberschuss_hinweis}{' '}
                    <button
                      type="button"
                      className="knopf knopf--klein knopf--text knopf--weiter"
                      onClick={() => springen({ seite: 'auswertungen', reiter: null, id: null })}
                    >
                      Zu den Auswertungen →
                    </button>
                  </>
                }
                onRechenweg={() => setPanel({ art: 'rechenweg', id: null, kennzahl: blatt.ueberschuss })}
              />
            </>
          )}
          <span className="blatt-oben__aktionen">
            <Hilfe titel="Planbeträge ändern">
              Planbeträge ändern Sie mit einem Klick auf den Betrag. Ist-Werte kommen nur aus Buchungen; ein Klick
              darauf zeigt sie. Erledigte Posten (wie geplant gebucht) sind in jeder Gruppe eingeklappt.
            </Hilfe>
            <button
              type="button"
              className="knopf knopf--dunkel"
              onClick={() => setPanel({ art: 'posten', id: null })}
            >
              + Planposten
            </button>
          </span>
        </div>
      )}

      {blatt && (
        <section className="karte schiebekasten blatt-karte" aria-label={`Monatsblatt ${blatt.titel}`}>
          {blatt.leer ? (
            <p className="karte__leer">
              Für diesen Monat ist noch nichts geplant. Mit „+ Planposten“ legen Sie Gehälter, feste Ausgaben,
              Budgets und Umbuchungen an.
            </p>
          ) : (
            <div className="blatt-gruppen">
              <table className="blatt blatt--kopf" aria-hidden="true">
                <Spalten />
                <thead>
                  <tr>
                    {SPALTEN.map((s) => (
                      <th key={s.titel} className={s.rechts ? 'rechts' : undefined}>
                        {s.titel}
                      </th>
                    ))}
                  </tr>
                </thead>
              </table>
              {blatt.gruppen.map((gruppe) => {
                const offen = gruppe.zeilen.filter((z) => !erledigt(z) || z.posten_id === bearbeiten?.id || z.posten_id === frage?.zeile.posten_id);
                const fertig = gruppe.zeilen.filter(erledigt).length;
                const alleZeigen = erledigteZeigen.includes(gruppe.kennung);
                return (
                  <Abschnitt
                    key={`${blatt.monat}-${gruppe.kennung}`}
                    flach
                    titel={gruppe.titel}
                    offen={offen.length > 0}
                    merkmale={{ 'data-blatt-gruppe': gruppe.kennung }}
                    status={
                      offen.length === 0 ? (
                        <span className="pille pille--gut">alles erledigt</span>
                      ) : fertig > 0 ? (
                        <span className="pille pille--neutral">{`${fertig} erledigt`}</span>
                      ) : undefined
                    }
                    rechts={
                      <span className="blatt-gruppe__summe">
                        <span className="leise">Plan</span>{' '}
                        <span className="zahl" data-kennzahl={`${gruppe.schluessel}:plan`}>
                          {gruppe.plan.text}
                        </span>
                        <span className="leise"> · Ist</span>{' '}
                        <span className="zahl" data-kennzahl={`${gruppe.schluessel}:ist`}>
                          {gruppe.ist.text}
                        </span>
                      </span>
                    }
                  >
                    <table className="blatt blatt--gruppe">
                      <Spalten />
                      <thead>
                        <tr>
                          {SPALTEN.map((s) => (
                            <th key={s.titel} scope="col">
                              <span className="nur-vorlesen">{s.titel}</span>
                            </th>
                          ))}
                        </tr>
                      </thead>
                      <tbody>
                        {(alleZeigen ? gruppe.zeilen : offen).map(zeileZeigen)}
                        {fertig > 0 && (
                          <tr className="blatt__mehr">
                            <td colSpan={8}>
                              <button
                                type="button"
                                className="blatt__knopf blatt__leise"
                                aria-expanded={alleZeigen}
                                onClick={() =>
                                  setErledigteZeigen((alt) =>
                                    alt.includes(gruppe.kennung) ? alt.filter((k) => k !== gruppe.kennung) : [...alt, gruppe.kennung],
                                  )
                                }
                              >
                                {alleZeigen ? `▴ Erledigte ausblenden` : `▸ ${fertig} erledigte zeigen`}
                              </button>
                            </td>
                          </tr>
                        )}
                      </tbody>
                    </table>
                  </Abschnitt>
                );
              })}
              <Abschnitt
                key={`${blatt.monat}-ungeplant`}
                flach
                titel="Nicht im Plan"
                merkmale={{ 'data-blatt-gruppe': 'ungeplant' }}
                kurz={blatt.ungeplant_text}
                rechts={
                  <span className="blatt-gruppe__summe">
                    <span className="leise">Ist</span>{' '}
                    <span className="zahl" data-kennzahl={blatt.ungeplant.schluessel}>
                      {blatt.ungeplant.betrag.text}
                    </span>
                  </span>
                }
              >
                <div className="blatt-ungeplant">
                  <p className="leise">
                    {blatt.ungeplant_text}: alles, was in diesem Monat ohne passenden Planposten gebucht wurde – zum Beispiel
                    einmalige Käufe. So ergeben die Planposten und diese Zeile zusammen den {blatt.ueberschuss_titel}.
                  </p>
                  <Rechenweg
                    zeilen={blatt.ungeplant.rechenweg}
                    ergebnisTitel={blatt.ungeplant.titel}
                    ergebnis={blatt.ungeplant.betrag}
                    schluessel={blatt.ungeplant.schluessel}
                  />
                  {/* Schritt 8 · S: die Buchungen dahinter als Liste (Filter „ohne Planposten“). */}
                  <button
                    type="button"
                    className="knopf knopf--klein knopf--text knopf--weiter"
                    data-sprung-nicht-im-plan
                    onClick={() => {
                      kontextSetzen('zeitraum', blatt.monat);
                      springenMitFilter({ seite: 'geld', reiter: 'buchungen', id: null }, { monat: blatt.monat, plan: 'ohne' });
                    }}
                  >
                    Buchungen ohne Planposten →
                  </button>
                </div>
              </Abschnitt>
            </div>
          )}
        </section>
      )}

      {blatt && panel?.art === 'posten' && (
        <PostenPanel key={`${panel.id}`} blatt={blatt} postenId={panel.id} onSchliessen={panelSchliessen} />
      )}
      {panel?.art === 'rechenweg' && (
        <RechenwegPanel titel={`${panel.kennzahl.titel} – wie gerechnet?`} kennzahlen={[panel.kennzahl]} onSchliessen={panelSchliessen} />
      )}
      {blatt && panel?.art === 'buchungen' && (
        <BuchungenPanel key={panel.id} postenId={panel.id} monat={blatt.monat} onSchliessen={panelSchliessen} />
      )}
    </>
  );
}
