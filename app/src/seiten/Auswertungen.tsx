// Überblick › Auswertungen (Schritt 7 · A): links fertige und gespeicherte Ansichten, rechts die
// Frage „Was möchten Sie wissen?“, die Abfrage als Filter-Chips, das Diagramm und die Werte.
// Zeitraum, Konto und Person stehen in der Kopfleiste. Jede Zahl kommt fertig aus dem Kern; ein
// Klick auf einen Wert zeigt die Buchungen dahinter (oder beim Kontostand den Rechenweg).
import { useCallback, useEffect, useId, useMemo, useState } from 'react';
import '../auswertung/auswertung.css';
import { aufrufen, fehlertext } from '../api';
import { datenGeaendert, useAnsicht } from '../ansicht';
import { JahresrueckblickAnsicht, MonatsberichtAnsicht } from '../auswertung/Bericht';
import { alsPng, alsSvg } from '../auswertung/Bild';
import { Diagramm } from '../auswertung/Diagramm';
import { Durchsehen } from '../auswertung/Durchsehen'; // Schritt 10 · B2a
import { Filter } from '../auswertung/Filter';
import { Frage } from '../auswertung/Frage';
import type { WertZiel } from '../auswertung/gemeinsam';
import { WertDialog } from '../auswertung/WertDialog';
import { VergleichDialog } from '../auswertung/Vergleich'; // Schritt 10 · V
import { idAusAdresse, springen, springenMitFilter, sprungFilter, sprungFilterErledigt } from '../springen';
import { Dialog } from '../teile/Dialog';
import { Hilfe } from '../teile/Hilfe';
import { Hinweis, Hinweise } from '../teile/Hinweis';
import { MehrMenue } from '../teile/MehrMenue';
import { Vorlaeufig } from '../teile/Vorlaeufig';
import { kontextLesen, kontextSetzen } from '../teile/ImKopf';
import { KopfKontext } from '../plan/MonatImKopf';
import { Kennzahl } from '../teile/Kennzahl';
import { melden } from '../teile/Meldungen';
import { Rechenweg } from '../teile/Rechenweg';
import { Seitenpanel } from '../teile/Seitenpanel';
import type { Kennzahl as KennzahlTyp } from '../vertrag';
import type { Abfrage, AuswertungErgebnis, AuswertungSeite, Darstellung, FrageAntwort, GespeicherteAuswertung } from '../vertrag/auswertung';

// Was zuletzt gewählt war – nur für diese Sitzung (wie die übrigen Werte der Kopfleiste).
let gemerkt: { auswahl: string; abfrage: Abfrage } | null = null;
let kopfZeitraum: string | null = null;
let kopfKonto: number | null = null;

function mitKopf(a: Abfrage): Abfrage {
  return {
    ...a,
    zeitraum: kopfZeitraum ?? a.zeitraum,
    konto: kopfKonto,
    person: kontextLesen('person') ?? '',
  };
}

function kopfAus(a: Abfrage) {
  kopfZeitraum = a.zeitraum;
  kopfKonto = a.konto;
  kontextSetzen('person', a.person || null);
}

interface Antwort {
  text: string;
  ton: FrageAntwort['ton'];
  verstanden: string[];
  verworfen: string[];
  titel: string;
}

export function Auswertungen() {
  const seite = useAnsicht('auswertung_seite');
  if (!seite.daten) return null;
  return <Inhalt seite={seite.daten} />;
}

function anfang(seite: AuswertungSeite): { auswahl: string; abfrage: Abfrage } {
  // Schritt 10 · I: Sprung mit fertiger Abfrage (Start › „Aufgefallen“: Ansehen und Themen).
  const mitgebracht = sprungFilter('abfrage', 'abfrage');
  if (mitgebracht) {
    const abfrage = JSON.parse(mitgebracht) as Abfrage;
    kopfAus(abfrage);
    return { auswahl: 'frage', abfrage };
  }
  const id = idAusAdresse();
  const gespeichert = id !== null ? seite.gespeichert.find((g) => g.id === id) : undefined;
  if (gespeichert) {
    kopfAus(gespeichert.abfrage);
    return { auswahl: `gespeichert:${gespeichert.id}`, abfrage: gespeichert.abfrage };
  }
  // Schritt 10 · R: Sprung zu einem Bericht (`?reiter=monatsbericht&id=202611`, `?reiter=jahresrueckblick`).
  const bericht = seite.ansichten.find((x) => x.bericht && x.kennung === new URLSearchParams(window.location.search).get('reiter'));
  if (bericht) return { auswahl: bericht.kennung, abfrage: gemerkt?.abfrage ?? mitKopf({ ...bericht.abfrage, zeitraum: seite.standard_zeitraum }) };
  if (gemerkt) return gemerkt;
  const erste = seite.ansichten[0];
  if (!erste) throw new Error('keine Ansichten');
  return { auswahl: erste.kennung, abfrage: mitKopf({ ...erste.abfrage, zeitraum: seite.standard_zeitraum }) };
}

/** Sichtbarer Grund, wenn es kein Bild gibt (ein Tooltip erreicht Tastatur und Touch nicht). */
const OHNE_BILD = 'Die Tabelle gibt es als CSV; als Bild eine andere Darstellung wählen.';

function Inhalt({ seite }: { seite: AuswertungSeite }) {
  const ids = useId();
  const [stand, setStand] = useState(() => anfang(seite));
  const { auswahl, abfrage } = stand;
  const [ergebnis, setErgebnis] = useState<AuswertungErgebnis | null>(null);
  const [laedt, setLaedt] = useState(false);
  const [fehler, setFehler] = useState<string | null>(null);
  const [antwort, setAntwort] = useState<Antwort | null>(null);
  const [offen, setOffen] = useState<Set<string>>(new Set());
  const [wert, setWert] = useState<WertZiel | null>(null);
  const [rechenweg, setRechenweg] = useState<KennzahlTyp | null>(null);
  const [aufStart, setAufStart] = useState(false);
  const [loeschen, setLoeschen] = useState<GespeicherteAuswertung | null>(null);
  const [exportiert, setExportiert] = useState(false);
  // Schritt 10 · V: „Vergleich mit Durchschnitt“ ist eine eigene Ansicht im Dialog.
  const [vergleich, setVergleich] = useState(false);
  // Schritt 10 · B2a: „Hineinsehen“ an einem Wert öffnet den Drill-down gleich an dieser Stelle.
  const [drillStart, setDrillStart] = useState<string[] | undefined>(undefined);

  // Schritt 8 · S: Export. Die Tabelle schreibt der Kern; das Bild ist das gezeichnete Diagramm.
  const exportieren = (art: 'csv' | 'svg' | 'png') => {
    if (!ergebnis) return;
    setExportiert(true);
    const fertig = (m: string | null) => m && melden(m);
    let arbeit: Promise<string | null>;
    if (art === 'csv') {
      arbeit = aufrufen('auswertung_csv_speichern', { abfrage: ergebnis.abfrage });
    } else {
      const huelle = document.querySelector<HTMLElement>('[data-haupt-diagramm]');
      const text = huelle ? alsSvg(huelle, ergebnis) : null;
      if (!text) {
        setExportiert(false);
        melden(OHNE_BILD, 'fehler');
        return;
      }
      arbeit = (art === 'svg' ? Promise.resolve(Array.from(new TextEncoder().encode(text))) : alsPng(text)).then((inhalt) =>
        aufrufen('bild_speichern', { titel: `${ergebnis.titel} ${ergebnis.untertitel.split(' · ')[0] ?? ''}`, art, inhalt }),
      );
    }
    arbeit
      .then(fertig)
      .catch((g: unknown) => melden(fehlertext(g), 'fehler'))
      .finally(() => setExportiert(false));
  };
  // Als Bild gibt es jede Darstellung außer der Tabelle (die gibt es als CSV).
  const alsBildMoeglich = ergebnis !== null && !ergebnis.leer && ergebnis.darstellung !== 'tabelle';
  // Schritt 10 · A: Der Satz „Vorläufig: …“ ist die Kurzinfo am Zeichen „vorläufig“, kein Kasten mehr.
  const vorlaeufigText = ergebnis?.bild.vorlaeufig ?? null;
  const hinweise = (ergebnis?.hinweise ?? []).filter((h) => h.text !== vorlaeufigText);

  useEffect(() => {
    gemerkt = stand;
  }, [stand]);
  // Schritt 10 · I: Die mitgebrachte Abfrage eines Sprungs gilt einmal.
  useEffect(() => sprungFilterErledigt(), []);

  // Rechnen lassen, sobald sich die Abfrage ändert (außer das Ergebnis passt schon).
  const abfrageText = JSON.stringify(abfrage);
  useEffect(() => {
    if (ergebnis && JSON.stringify(ergebnis.abfrage) === abfrageText) return;
    let aktuell = true;
    setLaedt(true);
    setFehler(null);
    aufrufen('auswertung_rechnen', { abfrage: JSON.parse(abfrageText) as Abfrage })
      .then((e) => {
        if (!aktuell) return;
        setErgebnis(e);
        kopfAus(e.abfrage);
        if (JSON.stringify(e.abfrage) !== abfrageText) setStand((s) => ({ ...s, abfrage: e.abfrage }));
      })
      .catch((g: unknown) => aktuell && setFehler(fehlertext(g)))
      .finally(() => aktuell && setLaedt(false));
    return () => {
      aktuell = false;
    };
    // `ergebnis` absichtlich nicht: nur eine neue Abfrage löst Rechnen aus.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [abfrageText]);

  const aendern = useCallback((neu: Abfrage, neueAuswahl?: string) => {
    setStand((s) => ({ auswahl: neueAuswahl ?? s.auswahl, abfrage: neu }));
    setOffen(new Set());
  }, []);

  const waehlen = (kennung: string) => {
    const a = seite.ansichten.find((x) => x.kennung === kennung);
    if (!a) return;
    setAntwort(null);
    setDrillStart(undefined);
    // Schritt 10 · R: Ein Bericht hat keine Abfrage – nur die Auswahl wechselt.
    if (a.bericht) {
      setStand((s) => ({ ...s, auswahl: kennung }));
      return;
    }
    aendern(mitKopf({ ...a.abfrage, zeitraum: kopfZeitraum ?? seite.standard_zeitraum }), kennung);
  };

  const gespeichertWaehlen = (g: GespeicherteAuswertung) => {
    setAntwort(null);
    kopfAus(g.abfrage);
    aendern(g.abfrage, `gespeichert:${g.id}`);
  };

  const beantwortet = (a: FrageAntwort) => {
    setAntwort({ text: a.text, ton: a.ton, verstanden: a.verstanden, verworfen: a.verworfen, titel: a.titel });
    if (a.ergebnis) {
      setErgebnis(a.ergebnis);
      kopfAus(a.ergebnis.abfrage);
      setStand({ auswahl: 'frage', abfrage: a.ergebnis.abfrage });
      setOffen(new Set());
    }
  };

  const umschalten = (spalte: string) =>
    setOffen((o) => {
      const n = new Set(o);
      if (n.has(spalte)) n.delete(spalte);
      else n.add(spalte);
      return n;
    });

  const zeitraeume = useMemo(() => {
    const liste = [...seite.zeitraeume];
    if (!liste.some((z) => z.wert === abfrage.zeitraum)) {
      const chip = ergebnis?.chips.find((c) => c.feld === 'zeitraum');
      liste.push({ wert: abfrage.zeitraum, text: chip?.text ?? abfrage.zeitraum });
    }
    return liste;
  }, [seite.zeitraeume, abfrage.zeitraum, ergebnis]);

  // Schritt 10 · R: Ist ein Bericht gewählt, steht er anstelle von Frage und Diagramm.
  const bericht = seite.ansichten.find((x) => x.kennung === auswahl)?.bericht ?? null;
  // Schritt 10 · B2a: Der Drill-down steht anstelle von Frage und Diagramm; die Kopfleiste bleibt.
  const drill = seite.ansichten.find((x) => x.kennung === auswahl)?.drill === true;
  const drillAnsicht = seite.ansichten.find((x) => x.drill);

  const titelVorschlag =
    antwort?.titel || seite.gespeichert.find((g) => `gespeichert:${g.id}` === auswahl)?.titel || ergebnis?.titel || '';

  return (
    <div className="aw">
      {!bericht && <KopfKontext>
        <label htmlFor={`${ids}-z`}>
          <span className="aw-kopftext">Zeitraum</span>
          <select
            id={`${ids}-z`}
            className="auswahl aw-kopfwahl"
            aria-label="Zeitraum"
            value={abfrage.zeitraum}
            data-kopf-zeitraum
            onChange={(e) => {
              kopfZeitraum = e.target.value;
              aendern({ ...abfrage, zeitraum: e.target.value });
            }}
          >
            {zeitraeume.map((z) => (
              <option key={z.wert} value={z.wert}>
                {z.text}
              </option>
            ))}
          </select>
        </label>
        <label htmlFor={`${ids}-k`} className="aw-kopf-breit">
          <span className="aw-kopftext">Konto</span>
          <select
            id={`${ids}-k`}
            className="auswahl aw-kopfwahl"
            aria-label="Konto"
            value={abfrage.konto === null ? '' : String(abfrage.konto)}
            onChange={(e) => {
              kopfKonto = e.target.value ? Number(e.target.value) : null;
              aendern({ ...abfrage, konto: kopfKonto });
            }}
          >
            {seite.konten.map((k) => (
              <option key={k.wert} value={k.wert}>
                {k.text}
              </option>
            ))}
          </select>
        </label>
        {seite.personen.length > 1 && (
          <label htmlFor={`${ids}-p`} className="aw-kopf-breit">
            <span className="aw-kopftext">Person</span>
            <select
              id={`${ids}-p`}
              className="auswahl aw-kopfwahl aw-kopfwahl--schmal"
              aria-label="Person"
              value={abfrage.person}
              onChange={(e) => {
                kontextSetzen('person', e.target.value || null);
                aendern({ ...abfrage, person: e.target.value });
              }}
            >
              {seite.personen.map((p) => (
                <option key={p.wert} value={p.wert}>
                  {p.text}
                </option>
              ))}
            </select>
          </label>
        )}
      </KopfKontext>}

      <nav className="aw-nav" aria-label="Auswertungen">
        <h2 className="aw-nav__titel">Fertige Ansichten</h2>
        <ul className="aw-nav__liste">
          {seite.ansichten.map((a) => (
            <li key={a.kennung}>
              <button
                type="button"
                className="aw-nav__knopf"
                aria-pressed={auswahl === a.kennung}
                title={a.beschreibung}
                data-ansicht={a.kennung}
                onClick={() => waehlen(a.kennung)}
              >
                {a.titel}
              </button>
            </li>
          ))}
          {/* Schritt 10 · V: eigene Ansicht (kein Diagramm aus einer Abfrage) – öffnet im Dialog. */}
          <li>
            <button
              type="button"
              className="aw-nav__knopf"
              aria-haspopup="dialog"
              title="Eigene Konsumausgaben je Monat gegen Haushalte gleicher Größe (Statistisches Bundesamt)."
              data-ansicht="vergleich"
              onClick={() => setVergleich(true)}
            >
              Vergleich mit Durchschnitt …
            </button>
          </li>
        </ul>
        {seite.gespeichert.length > 0 && (
          <>
            <h2 className="aw-nav__titel">Gespeichert</h2>
            <ul className="aw-nav__liste">
              {seite.gespeichert.map((g) => (
                <li key={g.id} className="aw-nav__gespeichert">
                  <button
                    type="button"
                    className="aw-nav__knopf"
                    aria-pressed={auswahl === `gespeichert:${g.id}`}
                    data-gespeichert={g.id}
                    onClick={() => gespeichertWaehlen(g)}
                  >
                    {g.titel}
                    {g.auf_start && <span className="aw-nav__marke">auf dem Start</span>}
                  </button>
                  <button type="button" className="aw-nav__weg" aria-label={`${g.titel} löschen`} title="Löschen" onClick={() => setLoeschen(g)}>
                    ×
                  </button>
                </li>
              ))}
            </ul>
          </>
        )}
      </nav>

      {bericht === 'jahr' && <JahresrueckblickAnsicht />}
      {bericht === 'monat' && <MonatsberichtAnsicht sprungId={new URLSearchParams(window.location.search).get('reiter') === 'monatsbericht' ? idAusAdresse() : null} />}
      {drill && (
        <div className="aw-haupt">
          <Durchsehen key={(drillStart ?? []).join('/')} zeitraum={abfrage.zeitraum} konto={abfrage.konto} person={abfrage.person} start={drillStart} />
        </div>
      )}
      {!bericht && !drill && <div className="aw-haupt">
        <section className="karte aw-fragekarte" aria-label="Frage">
          <Frage seite={seite} onAntwort={beantwortet} mitHinweis={!antwort} />
          {/* Schritt 10 · A: Die Antwort steht als eine Zeile da (Achtung bleibt Achtung); was verworfen wurde, hinter „Mehr“. */}
          {antwort && (
            <div className="aw-antwort">
              <Hinweis
                stufe={antwort.ton === 'achtung' ? 'achtung' : 'hinweis'}
                rolle="status"
                merkmale={{ 'data-antwort': '' }}
                mehr={
                  antwort.verworfen.length > 0 ? (
                    <ul className="aw-antwort__verworfen">
                      {antwort.verworfen.map((v) => (
                        <li key={v}>{v}</li>
                      ))}
                    </ul>
                  ) : undefined
                }
              >
                {antwort.text}
              </Hinweis>
            </div>
          )}
        </section>

        <section className="karte aw-karte" aria-labelledby={`${ids}-titel`} aria-busy={laedt}>
          {fehler && (
            <p className="hinweis hinweis--fehler" role="alert">
              {fehler}
            </p>
          )}
          {!ergebnis && !fehler && <p className="leise aw-laedt">Lädt …</p>}
          {ergebnis && (
            <>
              <div className="aw-karte__kopf">
                <div>
                  <h2 id={`${ids}-titel`} className="karte__titel">
                    {ergebnis.titel}
                  </h2>
                  <p className="aw-karte__unter">
                    {ergebnis.untertitel}
                    {/* Ohne Summen-Kachel (z. B. Kontostand im Verlauf) steht das Zeichen hier. */}
                    {ergebnis.vorlaeufig && !(ergebnis.summe || ergebnis.weitere.length > 0) && (
                      <>
                        {' '}
                        <Vorlaeufig kurzinfo={vorlaeufigText ?? undefined} />
                      </>
                    )}
                  </p>
                </div>
                <div className="aw-karte__aktionen">
                  <div className="aw-umschalter" role="group" aria-label="Darstellung">
                    {ergebnis.darstellungen.map((d) => (
                      <button
                        key={d.wert}
                        type="button"
                        className="aw-umschalter__knopf"
                        aria-pressed={ergebnis.darstellung === d.wert}
                        onClick={() => aendern({ ...abfrage, darstellung: d.wert as Darstellung })}
                      >
                        {d.text}
                      </button>
                    ))}
                  </div>
                  <button type="button" className="knopf knopf--dunkel" onClick={() => setAufStart(true)}>
                    Auf den Start legen
                  </button>
                  {/* Schritt 10 · A: Nebenaktionen in einem Menü statt einer Reihe (teils gesperrter) Knöpfe. */}
                  <MehrMenue
                    titel="Speichern als"
                    knopf={
                      <>
                        Speichern als <span aria-hidden="true">▾</span>
                      </>
                    }
                    merkmale={{ 'data-export-menue': '' }}
                    punkte={[
                      { kennung: 'csv', text: 'Tabelle (CSV)', gesperrt: exportiert, onWahl: () => exportieren('csv'), merkmale: { 'data-export': 'csv' } },
                      {
                        kennung: 'png',
                        text: 'Bild (PNG)',
                        gesperrt: exportiert || !alsBildMoeglich,
                        hinweis: !alsBildMoeglich && !ergebnis.leer ? OHNE_BILD : undefined,
                        onWahl: () => exportieren('png'),
                        merkmale: { 'data-export': 'png' },
                      },
                      {
                        kennung: 'svg',
                        text: 'Bild (SVG)',
                        gesperrt: exportiert || !alsBildMoeglich,
                        hinweis: !alsBildMoeglich && !ergebnis.leer ? OHNE_BILD : undefined,
                        onWahl: () => exportieren('svg'),
                        merkmale: { 'data-export': 'svg' },
                      },
                    ]}
                  />
                </div>
              </div>
              <Filter
                seite={seite}
                ergebnis={ergebnis}
                onAendern={(a) => aendern(a)}
                onKonto={(k) => {
                  kopfKonto = k;
                  aendern({ ...abfrage, konto: k });
                }}
                onPerson={(p) => {
                  kontextSetzen('person', p || null);
                  aendern({ ...abfrage, person: p });
                }}
              />
              {/* Schritt 10 · A: „Vorläufig“ steht als Zeichen an der Zahl (Kurzinfo = der Satz aus dem Kern);
                  Achtung bleibt stehen, die übrigen Hinweise stehen in einer Zeile mit „n weitere“. */}
              {hinweise.length > 0 && (
                <Hinweise merkmale={{ 'data-aw-hinweise': '' }}>
                  {hinweise.map((h) => (
                    <Hinweis
                      key={h.text}
                      stufe={h.ton === 'achtung' ? 'achtung' : 'hinweis'}
                      kennung={h.kennung}
                      aktion={
                        h.sprung && (
                          <button
                            type="button"
                            className="knopf knopf--klein"
                            data-hinweis-sprung
                            onClick={() => {
                              const s = h.sprung!;
                              kontextSetzen('zeitraum', s.monat);
                              springenMitFilter({ seite: 'geld', reiter: 'buchungen', id: null }, { monat: s.monat, kategorie: s.kategorie });
                            }}
                          >
                            {h.sprung.text}
                          </button>
                        )
                      }
                    >
                      {h.text}
                    </Hinweis>
                  ))}
                </Hinweise>
              )}
              {(ergebnis.summe || ergebnis.weitere.length > 0) && (
                <div className="kennzahlen aw-kennzahlen">
                  {[
                    ...(ergebnis.weitere.length > 0 ? ergebnis.weitere : ergebnis.summe ? [ergebnis.summe] : []),
                    // Schritt 8 · S: Vorjahr und Differenz direkt daneben (bei mehreren Summen darunter, zugeklappt).
                    ...(ergebnis.vorjahr && ergebnis.vorjahr.summen.length <= 2 ? ergebnis.vorjahr.summen : []),
                  ].map((k) => (
                    <Kennzahl
                      key={k.schluessel}
                      titel={k.titel}
                      wert={k.betrag}
                      schluessel={k.schluessel}
                      marke={k.untertitel?.startsWith('vorläufig') ? <Vorlaeufig kurzinfo={vorlaeufigText ?? undefined} rechts /> : undefined}
                      untertitel={k.untertitel && !k.untertitel.startsWith('vorläufig') ? k.untertitel : undefined}
                      onRechenweg={() => setRechenweg(k)}
                    />
                  ))}
                </div>
              )}
              {ergebnis.vorjahr && ergebnis.vorjahr.summen.length > 2 && (
                <details className="aw-werte" data-vorjahr-summen>
                  <summary>{ergebnis.vorjahr.titel} – Summen und Differenzen</summary>
                  <div className="kennzahlen aw-kennzahlen">
                    {ergebnis.vorjahr.summen.map((k) => (
                      <Kennzahl
                        key={k.schluessel}
                        titel={k.titel}
                        wert={k.betrag}
                        schluessel={k.schluessel}
                        marke={k.untertitel?.startsWith('vorläufig') ? <Vorlaeufig kurzinfo={vorlaeufigText ?? undefined} rechts /> : undefined}
                        onRechenweg={() => setRechenweg(k)}
                      />
                    ))}
                  </div>
                </details>
              )}
              {ergebnis.vorjahr && (
                <p className="karte__hinweis aw-vorjahr" data-vorjahr-erklaerung>
                  {ergebnis.vorjahr.titel} · {ergebnis.vorjahr.erklaerung}
                </p>
              )}
              <div className={laedt ? 'aw-alt' : undefined} data-haupt-diagramm>
                <Diagramm ergebnis={ergebnis} onWert={setWert} offen={offen} onUmschalten={umschalten} onRechenweg={setRechenweg} />
              </div>
              {ergebnis.darstellung !== 'tabelle' && ergebnis.darstellung !== 'ring' && ergebnis.zeitachse && !ergebnis.leer && (
                <details className="aw-werte">
                  <summary>Alle Werte als Tabelle</summary>
                  <Diagramm ergebnis={{ ...ergebnis, darstellung: 'tabelle' }} onWert={setWert} offen={offen} onUmschalten={umschalten} onRechenweg={setRechenweg} />
                </details>
              )}
              <p className="karte__hinweis aw-karte__fuss">
                {ergebnis.buchungen_moeglich
                  ? 'Einen Wert anklicken zeigt die Buchungen dahinter. Umbuchungen zwischen eigenen Konten zählen nie mit.'
                  : 'Einen Wert anklicken zeigt, woraus der Stand besteht.'}
                <Hilfe titel="Wie wird gerechnet?">
                  Ausgaben sind alle Buchungen unter null, Einnahmen alle über null – wie in Geld › Buchungen. Aufgeteilte Buchungen zählen mit ihren
                  Teilen. „Vorläufig“ heißt: Für den Zeitraum fehlt noch ein Kontoauszug. Die KI übersetzt Fragen nur in diese Filter; gerechnet
                  wird immer im Programm.
                </Hilfe>
              </p>
            </>
          )}
        </section>
      </div>}

      {wert && ergebnis && (
        <WertDialog
          abfrage={ergebnis.abfrage}
          ziel={wert}
          buchungenMoeglich={ergebnis.buchungen_moeglich}
          onSchliessen={() => setWert(null)}
          onHineinsehen={
            drillAnsicht
              ? (pfad) => {
                  setWert(null);
                  setDrillStart(pfad);
                  setStand((s) => ({ ...s, auswahl: drillAnsicht.kennung }));
                }
              : undefined
          }
        />
      )}
      {rechenweg && (
        <Seitenpanel titel={`${rechenweg.titel} – wie gerechnet?`} untertitel="Rechenweg" onSchliessen={() => setRechenweg(null)}>
          <Rechenweg zeilen={rechenweg.rechenweg} ergebnisTitel={rechenweg.titel} ergebnis={rechenweg.betrag} schluessel={rechenweg.schluessel} />
        </Seitenpanel>
      )}
      {aufStart && ergebnis && <AufDenStart abfrage={ergebnis.abfrage} vorschlag={titelVorschlag} onSchliessen={() => setAufStart(false)} />}
      {loeschen && <Loeschen auswertung={loeschen} onSchliessen={() => setLoeschen(null)} />}
      {vergleich && <VergleichDialog onSchliessen={() => setVergleich(false)} />}
    </div>
  );
}

function AufDenStart({ abfrage, vorschlag, onSchliessen }: { abfrage: Abfrage; vorschlag: string; onSchliessen: () => void }) {
  const id = useId();
  const [titel, setTitel] = useState(vorschlag.slice(0, 80));
  const [fehler, setFehler] = useState<string | null>(null);
  const [laeuft, setLaeuft] = useState(false);
  const speichern = () => {
    setLaeuft(true);
    setFehler(null);
    aufrufen('auswertung_speichern', { titel, abfrage })
      .then((r) => {
        onSchliessen();
        datenGeaendert();
        melden(r.meldung, 'gut', { text: 'Zum Start →', tun: () => springen({ seite: 'start', reiter: null, id: null }) });
      })
      .catch((g: unknown) => setFehler(fehlertext(g)))
      .finally(() => setLaeuft(false));
  };
  return (
    <Dialog
      titel="Auf den Start legen"
      untertitel="Als eigene Kachel – gerechnet wird bei jedem Öffnen neu"
      breite="schmal"
      onSchliessen={onSchliessen}
      merkmale={{ 'data-auf-start': '' }}
      fuss={
        <>
          <button type="button" className="knopf" onClick={onSchliessen}>
            Abbrechen
          </button>
          <button type="button" className="knopf knopf--haupt" disabled={laeuft} onClick={speichern}>
            Auf den Start legen
          </button>
        </>
      }
    >
      <form
        onSubmit={(e) => {
          e.preventDefault();
          speichern();
        }}
      >
        <label className="feld" htmlFor={id}>
          <span>Titel der Kachel</span>
          <input id={id} className="eingabe" value={titel} maxLength={80} onChange={(e) => setTitel(e.target.value)} />
        </label>
        <p className="leise">Zeitraum, Filter und Darstellung werden mitgespeichert. Ausblenden oder verschieben lässt sich die Kachel auf dem Start unter „Start anpassen“.</p>
        {fehler && (
          <p className="hinweis hinweis--fehler" role="alert">
            {fehler}
          </p>
        )}
      </form>
    </Dialog>
  );
}

function Loeschen({ auswertung, onSchliessen }: { auswertung: GespeicherteAuswertung; onSchliessen: () => void }) {
  const [fehler, setFehler] = useState<string | null>(null);
  return (
    <Dialog
      titel="Gespeicherte Auswertung löschen?"
      breite="schmal"
      onSchliessen={onSchliessen}
      fuss={
        <>
          <button type="button" className="knopf" onClick={onSchliessen}>
            Abbrechen
          </button>
          <button
            type="button"
            className="knopf knopf--haupt"
            onClick={() =>
              aufrufen('auswertung_loeschen', { id: auswertung.id })
                .then((m) => {
                  onSchliessen();
                  datenGeaendert();
                  melden(m);
                })
                .catch((g: unknown) => setFehler(fehlertext(g)))
            }
          >
            Löschen
          </button>
        </>
      }
    >
      <p>
        „{auswertung.titel}“ verschwindet aus der Liste und vom Start. Die Buchungen bleiben, wie sie sind.
      </p>
      {fehler && (
        <p className="hinweis hinweis--fehler" role="alert">
          {fehler}
        </p>
      )}
    </Dialog>
  );
}
