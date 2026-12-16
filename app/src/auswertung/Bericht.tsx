// Schritt 10 · R: Berichte unter Überblick › Auswertungen – Jahresrückblick und Monatsbericht.
// Hier wird nichts gerechnet oder formatiert: Jede Zahl kommt fertig aus dem Kern
// (`kern::berichte`), trägt `data-kennzahl` und öffnet ihren Rechenweg. Jahr bzw. Monat stehen in
// der Kopfleiste. „Vorläufig“ und Fehler stehen sichtbar über den Zahlen. Der Begleittext ist der
// feste Textbaustein oder – mit KI – ein gegengeprüfter Text, der im Hintergrund entsteht.
import { useCallback, useEffect, useId, useRef, useState, type ReactNode } from 'react';
import './berichte.css';
import { aufrufen, fehlertext } from '../api';
import { datenGeaendert } from '../ansicht';
import { KopfKontext } from '../plan/MonatImKopf';
import { kontextSetzen } from '../teile/ImKopf';
import { springen } from '../springen';
import { Abschnitt } from '../teile/Abschnitt';
import { Kennzahl } from '../teile/Kennzahl';
import { melden } from '../teile/Meldungen';
import { Rechenweg } from '../teile/Rechenweg';
import { Seitenpanel } from '../teile/Seitenpanel';
import type { Kennzahl as KennzahlTyp } from '../vertrag';
import type { Begleittext, BerichtArt, BerichtZeile, Jahresrueckblick, Monatsbericht } from '../vertrag/berichte';
import { alsPng, alsSvg } from './Bild';
import { Diagramm } from './Diagramm';
import type { WertZiel } from './gemeinsam';
import { WertDialog } from './WertDialog';
import { Hinweis } from '../teile/Hinweis';
import { Vorlaeufig } from '../teile/Vorlaeufig';

const DATEN_GEAENDERT = 'hhb-daten-geaendert';

// Zuletzt gewählt – nur für diese Sitzung (wie die übrigen Werte der Kopfleiste).
let gemerktesJahr: number | null = null;
let gemerkterMonat: string | null = null;

/** Lädt einen Bericht und hält ihn aktuell, wenn sich Daten ändern. */
function useBericht<T>(holen: () => Promise<T>, schluessel: string): { daten: T | null; fehler: string | null; setzen: (d: T) => void } {
  const [daten, setDaten] = useState<T | null>(null);
  const [fehler, setFehler] = useState<string | null>(null);
  const holenRef = useRef(holen);
  holenRef.current = holen;
  useEffect(() => {
    let aktuell = true;
    const laden = () =>
      holenRef
        .current()
        .then((d) => {
          if (!aktuell) return;
          setDaten(d);
          setFehler(null);
        })
        .catch((g: unknown) => aktuell && setFehler(fehlertext(g)));
    laden();
    window.addEventListener(DATEN_GEAENDERT, laden);
    return () => {
      aktuell = false;
      window.removeEventListener(DATEN_GEAENDERT, laden);
    };
  }, [schluessel]);
  return { daten, fehler, setzen: setDaten };
}

/** Wert einer Kennzahl als Knopf: öffnet den Rechenweg. */
function Zahl({ k, onRechenweg, vorzeichen }: { k: KennzahlTyp; onRechenweg: (k: KennzahlTyp) => void; vorzeichen?: boolean }) {
  return (
    <button
      type="button"
      className="bericht__zahl zahl"
      title="Wie gerechnet?"
      aria-label={`${k.titel}: ${k.betrag.text} – Wie gerechnet?`}
      onClick={() => onRechenweg(k)}
    >
      <span data-kennzahl={k.schluessel}>
        {vorzeichen && k.betrag.cent > 0 ? '+' : ''}
        {k.betrag.text}
      </span>
    </button>
  );
}

function Liste({ zeilen, leer }: { zeilen: BerichtZeile[]; leer: string }) {
  if (zeilen.length === 0) return <p className="leise bericht__leer">{leer}</p>;
  return (
    <ul className="bericht__liste">
      {zeilen.map((z, i) => (
        <li key={`${z.titel}-${i}`} className="bericht__zeile">
          <span className="bericht__zeile-text">
            <span className="bericht__zeile-titel">{z.titel}</span>
            <span className="bericht__zeile-unter">{z.text}</span>
          </span>
          {z.betrag && <span className="zahl bericht__zeile-betrag">{z.betrag}</span>}
        </li>
      ))}
    </ul>
  );
}

/** Begleittext: fester Textbaustein oder Text der KI; mit KI im Hintergrund schreiben lassen. */
function Text({ art, zeitraum, text, onText }: { art: BerichtArt; zeitraum: string; text: Begleittext; onText: (t: Begleittext) => void }) {
  const [laeuft, setLaeuft] = useState(false);
  const [fehler, setFehler] = useState<string | null>(null);
  const versucht = useRef<string | null>(null);
  const onTextRef = useRef(onText);
  onTextRef.current = onText;

  const schreiben = useCallback(
    (neu: boolean) => {
      setLaeuft(true);
      setFehler(null);
      aufrufen('bericht_text_schreiben', { art, zeitraum, neu })
        .then((t) => onTextRef.current(t))
        .catch((g: unknown) => setFehler(fehlertext(g)))
        .finally(() => setLaeuft(false));
    },
    [art, zeitraum],
  );

  // Noch nie geschrieben und die KI ist bereit: einmal je Bericht von selbst schreiben lassen.
  const faellig = text.schreiben_faellig;
  useEffect(() => {
    const kennung = `${art}:${zeitraum}`;
    if (!faellig || versucht.current === kennung) return;
    versucht.current = kennung;
    schreiben(false);
  }, [faellig, art, zeitraum, schreiben]);

  return (
    <div className="bericht__text" data-bericht-text={text.quelle} aria-busy={laeuft}>
      <p className="bericht__text-inhalt">{text.text}</p>
      <p className="bericht__text-fuss">
        <span className="leise" data-bericht-text-hinweis>
          {laeuft ? 'Die KI schreibt gerade einen Begleittext – solange steht hier der feste Text.' : text.hinweis}
        </span>
        {text.ki_bereit && (
          <button type="button" className="knopf knopf--klein" disabled={laeuft} data-bericht-neu onClick={() => schreiben(true)}>
            Neu schreiben
          </button>
        )}
      </p>
      {fehler && (
        <p className="hinweis hinweis--fehler" role="alert">
          {fehler}
        </p>
      )}
    </div>
  );
}

function Kopf({ titel, untertitel, titelId, children }: { titel: string; untertitel: string; titelId: string; children: ReactNode }) {
  return (
    <div className="aw-karte__kopf">
      <div>
        <h2 id={titelId} className="karte__titel">
          {titel}
        </h2>
        <p className="aw-karte__unter">{untertitel}</p>
      </div>
      <div className="aw-karte__aktionen">
        <div className="aw-export" role="group" aria-label="Speichern als">
          {children}
        </div>
      </div>
    </div>
  );
}

function RechenwegPanel({ k, onSchliessen }: { k: KennzahlTyp; onSchliessen: () => void }) {
  return (
    <Seitenpanel titel={`${k.titel} – wie gerechnet?`} untertitel="Rechenweg" onSchliessen={onSchliessen}>
      <Rechenweg zeilen={k.rechenweg} ergebnisTitel={k.titel} ergebnis={k.betrag} schluessel={k.schluessel} />
    </Seitenpanel>
  );
}

function csvSpeichern(art: BerichtArt, zeitraum: string, setLaeuft: (l: boolean) => void) {
  setLaeuft(true);
  aufrufen('bericht_csv_speichern', { art, zeitraum })
    .then((m) => m && melden(m))
    .catch((g: unknown) => melden(fehlertext(g), 'fehler'))
    .finally(() => setLaeuft(false));
}

/** Kurzer Name einer Summe: „Einnahmen vom 01.01.2026 bis …“ → „Einnahmen“. */
function kurz(titel: string): string {
  return titel.split(' vom ')[0]!.split(' · ')[0]!;
}

// ── Jahresrückblick ─────────────────────────────────────────────────────────

export function JahresrueckblickAnsicht() {
  const ids = useId();
  const [jahr, setJahr] = useState<number | null>(gemerktesJahr);
  const { daten: r, fehler, setzen } = useBericht<Jahresrueckblick>(() => aufrufen('bericht_jahr', { jahr }), `jahr:${jahr ?? ''}`);
  const [rechenweg, setRechenweg] = useState<KennzahlTyp | null>(null);
  const [wert, setWert] = useState<WertZiel | null>(null);
  const [exportiert, setExportiert] = useState(false);
  const diagramm = useRef<HTMLDivElement>(null);

  const waehlen = (neu: number) => {
    gemerktesJahr = neu;
    setJahr(neu);
  };

  const bild = () => {
    if (!r?.verlauf || !diagramm.current) return;
    const svg = alsSvg(diagramm.current, r.verlauf);
    if (!svg) {
      melden('Das Diagramm ließ sich nicht als Bild speichern.', 'fehler');
      return;
    }
    setExportiert(true);
    alsPng(svg)
      .then((inhalt) => aufrufen('bild_speichern', { titel: `${r.titel} Überschuss je Monat`, art: 'png', inhalt }))
      .then((m) => m && melden(m))
      .catch((g: unknown) => melden(fehlertext(g), 'fehler'))
      .finally(() => setExportiert(false));
  };

  const vertraege = r ? [r.teurer.length && `${r.teurer.length} teurer`, r.vertraege_neu.length && `${r.vertraege_neu.length} neu`, r.vertraege_beendet.length && `${r.vertraege_beendet.length} beendet`].filter(Boolean).join(' · ') : '';

  return (
    <div className="aw-haupt bericht" data-bericht="jahr">
      {r && r.jahre.length > 0 && (
        <KopfKontext>
          <label htmlFor={`${ids}-jahr`}>
            <span className="aw-kopftext">Jahr</span>
            <select id={`${ids}-jahr`} className="auswahl aw-kopfwahl aw-kopfwahl--schmal" aria-label="Jahr" value={String(r.jahr)} data-bericht-jahr onChange={(e) => waehlen(Number(e.target.value))}>
              {r.jahre.map((j) => (
                <option key={j.wert} value={j.wert}>
                  {j.text}
                </option>
              ))}
            </select>
          </label>
        </KopfKontext>
      )}
      {fehler && (
        <p className="hinweis hinweis--fehler" role="alert">
          {fehler}
        </p>
      )}
      {!r && !fehler && <p className="leise aw-laedt">Lädt …</p>}
      {r && (
        <>
          <section className="karte aw-karte" aria-labelledby={`${ids}-titel`}>
            <Kopf titel={r.titel} untertitel={r.untertitel} titelId={`${ids}-titel`}>
              <button type="button" className="knopf knopf--klein" disabled={exportiert || r.leer !== null} data-export="csv" onClick={() => csvSpeichern('jahr', String(r.jahr), setExportiert)}>
                Tabelle (CSV)
              </button>
              <button type="button" className="knopf knopf--klein" disabled={exportiert || !r.verlauf || r.verlauf.leer !== null} data-export="png" onClick={bild}>
                Bild (PNG)
              </button>
            </Kopf>
            {/* Schritt 10 · A: „vorläufig“ als Zeichen mit Kurzinfo; „Das Jahr läuft noch“ als ausblendbarer Hinweis. */}
            {r.vorlaeufig && (
              <p className="be-vorlaeufig">
                <Vorlaeufig kurzinfo={r.vorlaeufig} merkmale={{ 'data-bericht-vorlaeufig': '' }} />
              </p>
            )}
            {r.laeuft && (
              <Hinweis kennung="bericht.laeuft" merkmale={{ 'data-bericht-laeuft': '' }}>
                {r.laeuft}
              </Hinweis>
            )}
            {r.leer ? (
              <p className="karte__leer" data-bericht-leer>
                {r.leer}
              </p>
            ) : (
              <>
                <Text art="jahr" zeitraum={String(r.jahr)} text={r.text} onText={(t) => setzen({ ...r, text: t })} />
                <div className="kennzahlen aw-kennzahlen">
                  {r.kennzahlen.map((k) => (
                    <Kennzahl
                      key={k.schluessel}
                      titel={kurz(k.titel)}
                      wert={k.betrag}
                      schluessel={k.schluessel}
                      marke={r.vorlaeufig ? <span className="pille pille--achtung">vorläufig</span> : undefined}
                      untertitel={k.schluessel.endsWith(':sparquote') ? k.untertitel : undefined}
                      onRechenweg={() => setRechenweg(k)}
                    />
                  ))}
                </div>
              </>
            )}
          </section>

          {!r.leer && (
            <>
              {r.verlauf && (
                <Abschnitt
                  titel="Überschuss je Monat"
                  merken="bericht.jahr.verlauf"
                  offen
                  kurz={r.bester_monat ? `höchster im ${r.bester_monat.monat}` : undefined}
                >
                  <div ref={diagramm} data-bericht-diagramm>
                    <Diagramm ergebnis={r.verlauf} onWert={setWert} onRechenweg={setRechenweg} />
                  </div>
                  {(r.bester_monat || r.schwaechster_monat) && (
                    <dl className="bericht__paare">
                      {[r.bester_monat, r.schwaechster_monat].map(
                        (m) =>
                          m && (
                            <div key={m.titel} className="bericht__paar">
                              <dt>
                                {m.titel} · {m.monat}
                              </dt>
                              <dd>
                                <Zahl k={m.kennzahl} onRechenweg={setRechenweg} />
                              </dd>
                            </div>
                          ),
                      )}
                    </dl>
                  )}
                </Abschnitt>
              )}

              <Abschnitt
                titel="Größte Bereiche"
                merken="bericht.jahr.bereiche"
                offen
                status={r.vorjahr_titel ? <span className="pille pille--neutral">mit {r.vorjahr_titel}</span> : undefined}
              >
                {r.vorjahr_hinweis && (
                  <p className="leise bericht__satz" data-bericht-vorjahr-hinweis>
                    {r.vorjahr_hinweis}
                  </p>
                )}
                <div className="schiebekasten">
                  <table className="aw-tabelle bericht__tabelle" data-bericht-bereiche>
                    <thead>
                      <tr>
                        <th scope="col">Bereich</th>
                        <th scope="col" className="rechts">
                          Ausgaben
                        </th>
                        <th scope="col" className="rechts">
                          Anteil
                        </th>
                        {r.vorjahr_titel && (
                          <>
                            <th scope="col" className="rechts">
                              Vorjahr
                            </th>
                            <th scope="col" className="rechts">
                              Veränderung
                            </th>
                          </>
                        )}
                      </tr>
                    </thead>
                    <tbody>
                      {r.bereiche.map((b) => (
                        <tr key={b.kennzahl.schluessel}>
                          <th scope="row">{b.name}</th>
                          <td className="rechts">
                            <Zahl k={b.kennzahl} onRechenweg={setRechenweg} />
                          </td>
                          <td className="rechts zahl">{b.anteil}</td>
                          {r.vorjahr_titel && (
                            <>
                              <td className="rechts">{b.vorjahr && <Zahl k={b.vorjahr} onRechenweg={setRechenweg} />}</td>
                              <td className="rechts">
                                {b.differenz && (
                                  <span className="bericht__veraenderung">
                                    <Zahl k={b.differenz} onRechenweg={setRechenweg} vorzeichen />
                                    {b.richtung && <span className={`pille pille--${b.ton === 'achtung' ? 'achtung' : b.ton === 'gut' ? 'gut' : 'neutral'}`}>{b.richtung}</span>}
                                  </span>
                                )}
                              </td>
                            </>
                          )}
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
                {r.vorjahr_summen.length > 0 && (
                  <dl className="bericht__paare" data-bericht-vorjahr>
                    {r.vorjahr_summen.map((k) => (
                      <div key={k.schluessel} className="bericht__paar">
                        <dt>{k.titel.split(' vom ')[0]}</dt>
                        <dd>
                          <Zahl k={k} onRechenweg={setRechenweg} />
                        </dd>
                      </div>
                    ))}
                  </dl>
                )}
              </Abschnitt>

              <Abschnitt titel="Verträge" merken="bericht.jahr.vertraege" kurz={vertraege || 'nichts Neues'} merkmale={{ 'data-bericht-vertraege': '' }}>
                <h3 className="bericht__zwischen">Teurer geworden</h3>
                <Liste zeilen={r.teurer} leer="Kein Vertrag ist in diesem Jahr teurer geworden." />
                <h3 className="bericht__zwischen">Neu</h3>
                <Liste zeilen={r.vertraege_neu} leer="Kein neuer Vertrag in diesem Jahr." />
                <h3 className="bericht__zwischen">Beendet</h3>
                <Liste zeilen={r.vertraege_beendet} leer="Kein Vertrag ist in diesem Jahr zu Ende gegangen." />
                <p className="bericht__sprung">
                  <button type="button" className="knopf knopf--klein knopf--text knopf--weiter" onClick={() => springen({ seite: 'vertraege', reiter: null, id: null })}>
                    Zu den Verträgen →
                  </button>
                </p>
              </Abschnitt>

              <Abschnitt
                titel="Erstattungen und größte Einzelausgaben"
                merken="bericht.jahr.einzel"
                rechts={r.erstattungen ? <span className="zahl">{r.erstattungen.betrag.text} erstattet</span> : undefined}
                merkmale={{ 'data-bericht-einzel': '' }}
              >
                {r.erstattungen ? (
                  <dl className="bericht__paare">
                    <div className="bericht__paar">
                      <dt>
                        Erstattungen
                        <span className="bericht__paar-unter">{r.erstattungen.untertitel}</span>
                      </dt>
                      <dd>
                        <Zahl k={r.erstattungen} onRechenweg={setRechenweg} />
                      </dd>
                    </div>
                  </dl>
                ) : (
                  <p className="leise bericht__leer">Keine Gutschrift ist in diesem Jahr einem Kauf zugeordnet.</p>
                )}
                <h3 className="bericht__zwischen">Größte Einzelausgaben</h3>
                <Liste zeilen={r.einzelausgaben} leer="Keine einmaligen Ausgaben in diesem Jahr." />
              </Abschnitt>

              {r.hinweise.length > 0 && (
                <Abschnitt titel="Zum Datenstand" merken="bericht.jahr.stand" kurz={`${r.hinweise.length} ${r.hinweise.length === 1 ? 'Hinweis' : 'Hinweise'}`}>
                  <ul className="bericht__hinweise">
                    {r.hinweise.map((h) => (
                      <li key={h}>{h}</li>
                    ))}
                  </ul>
                </Abschnitt>
              )}
            </>
          )}
        </>
      )}
      {wert && r?.verlauf && <WertDialog abfrage={r.verlauf.abfrage} ziel={wert} buchungenMoeglich={r.verlauf.buchungen_moeglich} onSchliessen={() => setWert(null)} />}
      {rechenweg && <RechenwegPanel k={rechenweg} onSchliessen={() => setRechenweg(null)} />}
    </div>
  );
}

// ── Monatsbericht ───────────────────────────────────────────────────────────

/** Monat aus dem Sprung (`?id=202611`) als „2026-11“. Nur lesen und umstellen, nicht rechnen. */
function monatAusId(id: number | null): string | null {
  if (id === null) return null;
  const text = String(id);
  return /^\d{6}$/.test(text) ? `${text.slice(0, 4)}-${text.slice(4)}` : null;
}

export function MonatsberichtAnsicht({ sprungId }: { sprungId: number | null }) {
  const ids = useId();
  const [monat, setMonat] = useState<string | null>(() => monatAusId(sprungId) ?? gemerkterMonat);
  const { daten: b, fehler, setzen } = useBericht<Monatsbericht>(() => aufrufen('bericht_monat', { monat }), `monat:${monat ?? ''}`);
  const [rechenweg, setRechenweg] = useState<KennzahlTyp | null>(null);
  const [exportiert, setExportiert] = useState(false);

  // Geöffnet heißt gelesen: Der Punkt in „Zu erledigen“ verschwindet.
  const ungelesen = b?.ungelesen ? b.monat : null;
  useEffect(() => {
    if (!ungelesen) return;
    aufrufen('bericht_monat_gelesen', { monat: ungelesen })
      .then(() => datenGeaendert())
      .catch(() => undefined); // Nur zum Ansehen geöffnet: Der Punkt bleibt einfach stehen.
  }, [ungelesen]);

  const waehlen = (neu: string) => {
    gemerkterMonat = neu;
    setMonat(neu);
  };

  const zumBlatt = () => {
    if (!b) return;
    kontextSetzen('zeitraum', b.monat);
    springen({ seite: 'plan', reiter: 'monatsblatt', id: null });
  };

  const auffaellig = b ? b.neue_zahlungen.length + b.teurer.length : 0;

  return (
    <div className="aw-haupt bericht" data-bericht="monat">
      {b && b.monate.length > 0 && (
        <KopfKontext>
          <label htmlFor={`${ids}-monat`}>
            <span className="aw-kopftext">Monat</span>
            <select id={`${ids}-monat`} className="auswahl aw-kopfwahl" aria-label="Monat" value={b.monat} data-bericht-monat onChange={(e) => waehlen(e.target.value)}>
              {b.monate.map((m) => (
                <option key={m.wert} value={m.wert}>
                  {m.text}
                </option>
              ))}
            </select>
          </label>
        </KopfKontext>
      )}
      {fehler && (
        <p className="hinweis hinweis--fehler" role="alert">
          {fehler}
        </p>
      )}
      {!b && !fehler && <p className="leise aw-laedt">Lädt …</p>}
      {b && (
        <>
          <section className="karte aw-karte" aria-labelledby={`${ids}-titel`}>
            <Kopf titel={b.titel} untertitel={b.untertitel} titelId={`${ids}-titel`}>
              <button type="button" className="knopf knopf--klein" disabled={exportiert || b.leer !== null} data-export="csv" onClick={() => csvSpeichern('monat', b.monat, setExportiert)}>
                Tabelle (CSV)
              </button>
            </Kopf>
            {b.vorlaeufig && (
              <p className="be-vorlaeufig">
                <Vorlaeufig kurzinfo={b.vorlaeufig} merkmale={{ 'data-bericht-vorlaeufig': '' }} />
              </p>
            )}
            {b.leer ? (
              <p className="karte__leer" data-bericht-leer>
                {b.leer}
              </p>
            ) : (
              <>
                <Text art="monat" zeitraum={b.monat} text={b.text} onText={(t) => setzen({ ...b, text: t })} />
                <div className="kennzahlen aw-kennzahlen">
                  {b.kennzahlen.map((k) => (
                    <Kennzahl
                      key={k.schluessel}
                      titel={kurz(k.titel)}
                      wert={k.betrag}
                      schluessel={k.schluessel}
                      marke={b.vorlaeufig ? <span className="pille pille--achtung">vorläufig</span> : undefined}
                      onRechenweg={() => setRechenweg(k)}
                    />
                  ))}
                </div>
                {b.ohne_plan && (
                  <p className="leise bericht__satz" data-bericht-ohne-plan>
                    {b.ohne_plan}
                  </p>
                )}
              </>
            )}
          </section>

          {!b.leer && !b.ohne_plan && (
            <Abschnitt
              titel="Plan und Ist"
              merken="bericht.monat.plan"
              offen
              status={
                b.abweichungen.length > 0 ? (
                  <span className="pille pille--neutral">{b.abweichungen.length === 1 ? '1 Abweichung' : `${b.abweichungen.length} Abweichungen`}</span>
                ) : (
                  <span className="pille pille--gut">wie geplant</span>
                )
              }
              aktionen={
                <button type="button" className="knopf knopf--klein knopf--text knopf--weiter" onClick={zumBlatt}>
                  Zum Monatsblatt →
                </button>
              }
            >
              <div className="schiebekasten">
                <table className="aw-tabelle bericht__tabelle" data-bericht-plan>
                  <thead>
                    <tr>
                      <th scope="col">Gruppe</th>
                      <th scope="col" className="rechts">
                        Plan
                      </th>
                      <th scope="col" className="rechts">
                        Ist
                      </th>
                    </tr>
                  </thead>
                  <tbody>
                    {b.plan_ist.map((g) => (
                      <tr key={g.schluessel}>
                        <th scope="row">{g.titel}</th>
                        <td className="rechts zahl" data-kennzahl={`${g.schluessel}:plan`}>
                          {g.plan.text}
                        </td>
                        <td className="rechts zahl" data-kennzahl={`${g.schluessel}:ist`}>
                          {g.ist.text}
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
              <h3 className="bericht__zwischen">Größte Abweichungen</h3>
              {b.abweichungen.length === 0 ? (
                <p className="leise bericht__leer">Alle Planposten liefen wie geplant.</p>
              ) : (
                <div className="schiebekasten">
                  <table className="aw-tabelle bericht__tabelle" data-bericht-abweichungen>
                    <thead>
                      <tr>
                        <th scope="col">Planposten</th>
                        <th scope="col" className="rechts">
                          Plan
                        </th>
                        <th scope="col" className="rechts">
                          Ist
                        </th>
                        <th scope="col">Stand</th>
                      </tr>
                    </thead>
                    <tbody>
                      {b.abweichungen.map((a) => (
                        <tr key={a.posten_id}>
                          <th scope="row">{a.name}</th>
                          <td className="rechts zahl" data-kennzahl={`${a.schluessel}:plan`}>
                            {a.plan.text}
                          </td>
                          <td className="rechts zahl" data-kennzahl={a.ist ? `${a.schluessel}:ist` : undefined}>
                            {a.ist ? a.ist.text : '–'}
                          </td>
                          <td>
                            <span className={`pille pille--${a.ton}`}>{a.stand}</span>
                          </td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
              )}
            </Abschnitt>
          )}

          {!b.leer && (
            <Abschnitt
              titel="Auffälliges"
              merken="bericht.monat.auffaellig"
              offen={auffaellig > 0}
              kurz={auffaellig === 0 ? 'nichts Auffälliges' : undefined}
              status={auffaellig > 0 ? <span className="pille pille--info">{auffaellig}</span> : undefined}
              merkmale={{ 'data-bericht-auffaellig': '' }}
            >
              <h3 className="bericht__zwischen">Neue wiederkehrende Zahlungen</h3>
              <Liste zeilen={b.neue_zahlungen} leer="Keine neue wiederkehrende Zahlung in diesem Monat." />
              <h3 className="bericht__zwischen">Teurer geworden</h3>
              <Liste zeilen={b.teurer} leer="Kein Vertrag ist in diesem Monat teurer geworden." />
              {auffaellig > 0 && (
                <p className="bericht__sprung">
                  <button type="button" className="knopf knopf--klein knopf--text knopf--weiter" onClick={() => springen({ seite: 'vertraege', reiter: 'wächter', id: null })}>
                    Zum Wächter →
                  </button>
                </p>
              )}
            </Abschnitt>
          )}
        </>
      )}
      {rechenweg && <RechenwegPanel k={rechenweg} onSchliessen={() => setRechenweg(null)} />}
    </div>
  );
}
