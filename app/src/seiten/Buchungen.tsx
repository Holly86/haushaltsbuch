// AP3 · Geld › Buchungen (docs/PLAN-SCHRITT-1.md); V4: Monat und Person in der Kopfleiste, weitere Filter
// hinter „Filter ▾“, Tabelle in voller Breite, Summen je Kategorie als aufklappbarer Abschnitt.
import { useCallback, useEffect, useState } from 'react';
import { reiterAusAdresse } from '../bereiche';
import { idAusAdresse, sprungFilter, sprungFilterErledigt } from '../springen';
import '../buchungen/buchungen.css';
import '../plan/plan.css';
import { BuchungPanel } from '../buchungen/BuchungPanel';
import { Buchungsliste } from '../buchungen/Buchungsliste';
import { BuchungenKopf, Filterleiste } from '../buchungen/Filterleiste';
import { Kategoriesummen } from '../buchungen/Kategoriesummen';
import { useLaden } from '../buchungen/laden';
import { Mehrfachleiste } from '../buchungen/Schlagwoerter';
import { aufrufen, fehlertext } from '../api';
import { springen } from '../springen';
import { Kennzahl as KennzahlAnzeige } from '../teile/Kennzahl';
import { melden } from '../teile/Meldungen';
import { kontextLesen, kontextSetzen } from '../teile/ImKopf';
import { Rechenweg } from '../teile/Rechenweg';
import { Seitenpanel } from '../teile/Seitenpanel';
import type { Kennzahl } from '../vertrag';
import type { BuchungenAnsicht, BuchungsAnfrage } from '../vertrag/buchungen';
import { Hinweis } from '../teile/Hinweis';

/** Hat dieser Teil schon Inhalt? Erst auf true setzen, wenn er fertig ist. */
export const VERFUEGBAR = true;

/** die zuletzt geladene Ansicht dieser Sitzung – für Monat und Person in der Kopfleiste, falls das Laden scheitert. */
let letzteAnsicht: BuchungenAnsicht | null = null;

type Panel = { art: 'buchung'; id: number } | { art: 'rechenweg'; kennzahl: Kennzahl } | null;

/** Herkunftsfilter aus der Adresse (?herkunft=ki), z. B. für „Zuordnungen der KI ansehen →“. */
function herkunftAusAdresse(): string {
  if (reiterAusAdresse() !== 'buchungen') return '';
  const wert = new URLSearchParams(window.location.search).get('herkunft') ?? '';
  return /^[a-z]{1,20}$/.test(wert) ? wert : '';
}

/** Start mit Monat und Person, die in dieser Sitzung zuletzt gewählt waren (z. B. im Monatsblatt). */
function anfang(): BuchungsAnfrage {
  return {
    // Ein Sprung mit Filter (z. B. „Zuordnen →“ aus den Auswertungen) bringt Monat und Kategorie mit.
    monat: sprungFilter('buchungen', 'monat') ?? kontextLesen('zeitraum'),
    konto: null,
    kategorie: sprungFilter('buchungen', 'kategorie') ?? '',
    person: kontextLesen('person') ?? '',
    text: '',
    herkunft: herkunftAusAdresse(),
    // Schritt 8 · S: „Nicht im Plan“ aus dem Monatsblatt bringt „ohne Planposten“ mit.
    schlagwort: sprungFilter('buchungen', 'schlagwort') ?? '',
    plan: sprungFilter('buchungen', 'plan') ?? '',
    // Schritt 9 · G: „erstattet“ / „Gutschrift ohne Kauf“.
    erstattung: sprungFilter('buchungen', 'erstattung') ?? '',
    seite: null,
  };
}

export function Buchungen() {
  const [anfrage, setAnfrage] = useState<BuchungsAnfrage>(anfang);
  const [textEingabe, setTextEingabe] = useState('');
  // Mit einem Filter aus einem Sprung (Kategorie oder Herkunft) stehen die Filter offen, damit man ihn sieht und lösen kann.
  const [filterOffen, setFilterOffen] = useState(
    () =>
      anfrage.kategorie !== '' ||
      herkunftAusAdresse() !== '' ||
      (anfrage.plan ?? '') !== '' ||
      (anfrage.schlagwort ?? '') !== '' ||
      (anfrage.erstattung ?? '') !== '',
  );
  // Schritt 8 · S: Mehrfachauswahl (null = aus).
  const [auswahl, setAuswahl] = useState<Set<number> | null>(null);
  const [speichert, setSpeichert] = useState(false);
  // Sprung „→“ auf eine bestimmte Buchung (?reiter=buchungen&id=…) öffnet sie gleich im Dialog.
  const [panel, setPanel] = useState<Panel>(() => {
    const id = idAusAdresse();
    return id !== null && reiterAusAdresse() === 'buchungen' ? { art: 'buchung', id } : null;
  });
  // Warten und Ladefehler (mit „Erneut laden“) zeigt der Seitenbereich.
  const { daten, fehler } = useLaden('buchungen_ansicht', { anfrage }, true);
  useEffect(() => sprungFilterErledigt(), []);
  useEffect(() => {
    if (daten) letzteAnsicht = daten;
  }, [daten]);
  // Monat und Person bleiben in der Kopfleiste, auch wenn das Laden scheitert (letzte Ansicht dieser Sitzung).
  const kopf = daten ?? letzteAnsicht;

  // Die Textsuche wartet kurz, bis nicht mehr getippt wird.
  useEffect(() => {
    const zeit = window.setTimeout(() => {
      setAnfrage((alt) => (alt.text === textEingabe ? alt : { ...alt, text: textEingabe, seite: null }));
    }, 300);
    return () => window.clearTimeout(zeit);
  }, [textEingabe]);

  // Monat und Person für die Sitzung merken, damit Monatsblatt und Monatsabschluss denselben Monat zeigen.
  useEffect(() => {
    if (!daten) return;
    kontextSetzen('zeitraum', daten.monat);
    // Eine gemerkte Person, die es hier nicht gibt (z. B. von einer anderen Seite), gilt nicht.
    if (anfrage.person !== '' && !daten.personen.some((p) => p.wert === anfrage.person)) {
      setAnfrage((alt) => ({ ...alt, person: '', seite: null }));
    }
  }, [daten, anfrage.person]);

  // Kennt der Kern den gemerkten Monat nicht, zurück zum Monat von heute statt eines Fehlers.
  useEffect(() => {
    if (fehler && anfrage.monat !== null && !daten) setAnfrage((alt) => ({ ...alt, monat: null, seite: null }));
  }, [fehler, anfrage.monat, daten]);

  const filtern = useCallback((teil: Partial<BuchungsAnfrage>) => {
    if (teil.person !== undefined) kontextSetzen('person', teil.person);
    setAnfrage((alt) => ({ ...alt, seite: null, ...teil }));
  }, []);

  const gewaehlteBuchung = panel?.art === 'buchung' ? panel.id : null;

  const schliessen = useCallback(() => {
    const zurueck = gewaehlteBuchung;
    setPanel(null);
    if (zurueck !== null) {
      requestAnimationFrame(() => {
        document.querySelector<HTMLElement>(`[data-buchung-zeile="${zurueck}"]`)?.focus();
      });
    }
  }, [gewaehlteBuchung]);

  const weitereFilter =
    (anfrage.konto !== null ? 1 : 0) +
    (anfrage.kategorie !== '' ? 1 : 0) +
    ((anfrage.herkunft ?? '') !== '' ? 1 : 0) +
    ((anfrage.schlagwort ?? '') !== '' ? 1 : 0) +
    ((anfrage.plan ?? '') !== '' ? 1 : 0) +
    ((anfrage.erstattung ?? '') !== '' ? 1 : 0) +
    (anfrage.text !== '' ? 1 : 0);

  const umschalten = (id: number) =>
    setAuswahl((alt) => {
      const neu = new Set(alt ?? []);
      if (neu.has(id)) neu.delete(id);
      else neu.add(id);
      return neu;
    });

  /** Liste mit allen Filtern als CSV – der Kern schreibt die Tabelle, der Mensch wählt den Ort. */
  const alsTabelle = () => {
    setSpeichert(true);
    aufrufen('buchungen_csv_speichern', { anfrage })
      .then((m) => m && melden(m))
      .catch((g: unknown) => melden(fehlertext(g), 'fehler'))
      .finally(() => setSpeichert(false));
  };

  return (
    <>
      {!daten && kopf && <BuchungenKopf ansicht={kopf} anfrage={anfrage} onFilter={filtern} />}

      {daten && (
        <>
          <BuchungenKopf ansicht={daten} anfrage={anfrage} onFilter={filtern} />

          {daten.hinweis && (
            <div className="hinweis hinweis--info" role="status">
              {daten.hinweis}
            </div>
          )}

          <Kategoriesummen ansicht={daten} onWahl={(wert) => filtern({ kategorie: wert })} />

          {daten.nicht_im_plan && (
            <section className="karte bu-nicht-im-plan" aria-label="Nicht im Plan" data-nicht-im-plan>
              <div className="bu-nicht-im-plan__zahl">
                <KennzahlAnzeige
                  titel={daten.nicht_im_plan.kennzahl.titel}
                  wert={daten.nicht_im_plan.kennzahl.betrag}
                  schluessel={daten.nicht_im_plan.kennzahl.schluessel}
                  onRechenweg={() => setPanel({ art: 'rechenweg', kennzahl: daten.nicht_im_plan!.kennzahl })}
                />
              </div>
              <div className="bu-nicht-im-plan__text">
                <p>{daten.nicht_im_plan.text}</p>
                {daten.nicht_im_plan.hinweis && <Hinweis>{daten.nicht_im_plan.hinweis}</Hinweis>}
                <div className="reihe">
                  <button type="button" className="knopf knopf--klein knopf--text knopf--weiter" onClick={() => springen({ seite: 'plan', reiter: 'monatsblatt', id: null })}>
                    Zum Monatsblatt →
                  </button>
                  <button type="button" className="knopf knopf--klein" onClick={() => filtern({ plan: '' })}>
                    Alle Buchungen zeigen
                  </button>
                </div>
              </div>
            </section>
          )}

          <section className="karte" aria-label="Buchungen">
            <Buchungsliste
              ansicht={daten}
              gewaehlt={gewaehlteBuchung}
              onWahl={(id) => setPanel({ art: 'buchung', id })}
              onRechenweg={(kennzahl) => setPanel({ art: 'rechenweg', kennzahl })}
              onSeite={(seite) => setAnfrage((alt) => ({ ...alt, seite }))}
              auswahl={auswahl}
              onAuswahl={umschalten}
              aktionen={
                <>
                <button
                  type="button"
                  className="knopf knopf--klein"
                  aria-pressed={auswahl !== null}
                  data-auswaehlen
                  onClick={() => setAuswahl(auswahl === null ? new Set() : null)}
                >
                  Auswählen
                </button>
                <button type="button" className="knopf knopf--klein" disabled={speichert} data-als-tabelle onClick={alsTabelle}>
                  Als Tabelle (CSV)
                </button>
                <button
                  type="button"
                  className="knopf knopf--klein"
                  aria-expanded={filterOffen}
                  aria-controls="bu-filter"
                  onClick={() => setFilterOffen(!filterOffen)}
                >
                  Filter {filterOffen ? '▴' : '▾'}
                  {weitereFilter > 0 && <span className="pille pille--info bu-filter__zahl">{weitereFilter}</span>}
                </button>
                </>
              }
              zusatz={
                <>
                  {filterOffen && (
                    <Filterleiste
                      ansicht={daten}
                      anfrage={anfrage}
                      text={textEingabe}
                      onText={setTextEingabe}
                      onFilter={filtern}
                    />
                  )}
                  {auswahl !== null && (
                    <Mehrfachleiste
                      ausgewaehlt={[...auswahl]}
                      seite={daten.zeilen.map((z) => z.id)}
                      alle={daten.alle_schlagwoerter ?? []}
                      onAuswahl={(ids) => setAuswahl(new Set(ids))}
                      onFertig={() => setAuswahl(null)}
                    />
                  )}
                </>
              }
            />
          </section>

          {panel?.art === 'buchung' && <BuchungPanel key={panel.id} id={panel.id} onSchliessen={schliessen} />}
          {panel?.art === 'rechenweg' && (
            <Seitenpanel titel={panel.kennzahl.titel} onSchliessen={schliessen}>
              <div className="seitenpanel__gross">
                <span className="kennzahl__titel">Summe</span>
                <span className="kennzahl__wert zahl" data-kennzahl={panel.kennzahl.schluessel}>
                  {panel.kennzahl.betrag.text}
                </span>
              </div>
              <h3 className="abschnitt-titel">Wie gerechnet?</h3>
              <Rechenweg
                zeilen={panel.kennzahl.rechenweg}
                ergebnisTitel="Summe"
                ergebnis={panel.kennzahl.betrag}
                schluessel={panel.kennzahl.schluessel}
              />
            </Seitenpanel>
          )}
        </>
      )}
    </>
  );
}
