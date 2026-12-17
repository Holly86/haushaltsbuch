// Schritt 10 · B2a: „Ausgaben durchsehen“ – der Drill-down der Auswertungen.
// Oben die Summe und der Weg (Brotkrumen), darunter die Monate (ein Abschnitt lässt sich ziehen),
// dann die Aufteilung der Ebene: Bereich → Unterbereich → Gegenpartei → Buchungen.
// Jede Zeile führt per Klick tiefer; „…“ oder Rechtsklick öffnet die Aktionen (Buchungen zeigen,
// Budget festlegen, Regel anlegen, Erklären lassen). Esc geht eine Ebene zurück.
// Alle Zahlen, Breiten und Texte kommen fertig aus dem Kern (`auswertung_drill`).
import { useCallback, useEffect, useRef, useState } from 'react';
import { aufrufen, fehlertext } from '../api';
import { datenGeaendert, useAnsicht } from '../ansicht';
import { BuchungPanel } from '../buchungen/BuchungPanel';
import { RegelPanel } from '../buchungen/RegelPanel';
import { BudgetDialog } from '../plan/Budget';
import { Dialog } from '../teile/Dialog';
import { Hilfe } from '../teile/Hilfe';
import { Hinweis, Hinweise } from '../teile/Hinweis';
import { melden } from '../teile/Meldungen';
import { Rechenweg } from '../teile/Rechenweg';
import { Vorlaeufig } from '../teile/Vorlaeufig';
import type { Kennzahl } from '../vertrag';
import type { DrillAnfrage, DrillErgebnis, DrillMonat, DrillZeile } from '../vertrag/auswertung';
import { AktionsMenue, type AktionsPunkt, type MenueOrt } from './AktionsMenue';
import { ErklaerLeiste } from './ErklaerLeiste';
import { Monatswahl } from './Monatswahl';
import './durchsehen.css';

interface Eigenschaften {
  /** Aus der Kopfleiste. */
  zeitraum: string;
  konto: number | null;
  person: string;
  /** Sprung von außen: gleich in diesen Weg hinein (z. B. „Hineinsehen“ an einem Wert). */
  start?: string[];
}

// Was zuletzt offen war – nur für diese Sitzung.
let gemerkt: { pfad: string[]; von: string; bis: string; vergleich: string } | null = null;

interface Menue {
  /** Wozu das Menü gehört (Glied der Zeile oder Monat) – für `aria-expanded` am „…“-Knopf. */
  quelle: string;
  ort: MenueOrt;
  titel: string;
  punkte: AktionsPunkt[];
}

function RegelDialog({ gegenpartei, kategorieId, onSchliessen }: { gegenpartei: string; kategorieId: number | null; onSchliessen: () => void }) {
  const ansicht = useAnsicht('kategorien_ansicht');
  if (!ansicht.daten) {
    return (
      <Dialog titel="Neue Regel" onSchliessen={onSchliessen}>
        {ansicht.fehler ? (
          <p className="hinweis hinweis--fehler" role="alert">
            {ansicht.fehler}
          </p>
        ) : (
          <p className="leise">Lädt …</p>
        )}
      </Dialog>
    );
  }
  return (
    <RegelPanel
      regel={null}
      ansicht={ansicht.daten}
      vorlage={{ art: 'gegenpartei', muster: gegenpartei, kategorie_id: kategorieId }}
      kopf={<p className="karte__hinweis">Vorbelegt aus der Auswertung: Buchungen von „{gegenpartei}“ bekommen künftig diese Kategorie.</p>}
      onSchliessen={onSchliessen}
      onGeaendert={(antwort) => {
        onSchliessen();
        datenGeaendert();
        melden(antwort.meldung);
      }}
    />
  );
}

export function Durchsehen({ zeitraum, konto, person, start }: Eigenschaften) {
  const [wahl, setWahl] = useState(() => (start ? { pfad: start, von: '', bis: '', vergleich: gemerkt?.vergleich ?? '' } : (gemerkt ?? { pfad: [] as string[], von: '', bis: '', vergleich: '' })));
  const [alle, setAlle] = useState(false);
  const [ergebnis, setErgebnis] = useState<DrillErgebnis | null>(null);
  const [laedt, setLaedt] = useState(false);
  const [fehler, setFehler] = useState<string | null>(null);
  // Richtung des letzten Schritts – nur für die Bewegung („tiefer“ schiebt von rechts, „zurück“ von links).
  const [richtung, setRichtung] = useState<'tiefer' | 'zurueck' | 'gleich'>('gleich');
  const [menue, setMenue] = useState<Menue | null>(null);
  const [rechenweg, setRechenweg] = useState<Kennzahl | null>(null);
  const [buchung, setBuchung] = useState<number | null>(null);
  const [budget, setBudget] = useState<number | null>(null);
  const [regel, setRegel] = useState<{ gegenpartei: string; kategorieId: number | null } | null>(null);
  const [erklaeren, setErklaeren] = useState<DrillAnfrage | null>(null);
  const [stand, setStand] = useState(0);
  const aufteilung = useRef<HTMLElement>(null);
  const fokusNachLaden = useRef(false);

  const anfrage: DrillAnfrage = { kennzahl: 'ausgaben', zeitraum, konto, person, pfad: wahl.pfad, von: wahl.von, bis: wahl.bis, vergleich: wahl.vergleich, alle };
  const anfrageText = JSON.stringify(anfrage);

  useEffect(() => {
    gemerkt = wahl;
  }, [wahl]);

  // Der Zeitraum der Kopfleiste hat gewechselt: Der Abschnitt der Monate passt nicht mehr.
  const zeitraumVorher = useRef(zeitraum);
  useEffect(() => {
    if (zeitraumVorher.current === zeitraum) return;
    zeitraumVorher.current = zeitraum;
    setWahl((w) => ({ ...w, von: '', bis: '' }));
  }, [zeitraum]);

  // Nach einer Änderung (Budget, Regel, Buchung) neu rechnen lassen.
  useEffect(() => {
    const neu = () => setStand((s) => s + 1);
    window.addEventListener('hhb-daten-geaendert', neu);
    return () => window.removeEventListener('hhb-daten-geaendert', neu);
  }, []);

  useEffect(() => {
    let aktuell = true;
    setLaedt(true);
    setFehler(null);
    aufrufen('auswertung_drill', { anfrage: JSON.parse(anfrageText) as DrillAnfrage })
      .then((e) => {
        if (!aktuell) return;
        setErgebnis(e);
      })
      .catch((g: unknown) => aktuell && setFehler(fehlertext(g)))
      .finally(() => aktuell && setLaedt(false));
    return () => {
      aktuell = false;
    };
  }, [anfrageText, stand]);

  // Nach einem Schritt mit der Tastatur steht der Fokus wieder in der Aufteilung.
  useEffect(() => {
    if (!ergebnis || !fokusNachLaden.current) return;
    fokusNachLaden.current = false;
    aufteilung.current?.querySelector<HTMLElement>('[data-drill-zeile], [data-buchung]')?.focus({ preventScroll: true });
  }, [ergebnis]);

  const gehen = useCallback((pfad: string[], wie: 'tiefer' | 'zurueck') => {
    setRichtung(wie);
    setAlle(false);
    setMenue(null);
    setWahl((w) => ({ ...w, pfad }));
  }, []);

  const zurueck = useCallback(() => {
    setWahl((w) => {
      if (w.pfad.length === 0) return w;
      setRichtung('zurueck');
      setAlle(false);
      fokusNachLaden.current = true;
      return { ...w, pfad: w.pfad.slice(0, -1) };
    });
  }, []);

  // Esc: eine Ebene zurück – wenn kein Dialog und kein Menü offen ist und niemand tippt.
  const pfadLaenge = wahl.pfad.length;
  useEffect(() => {
    if (pfadLaenge === 0) return;
    const beiTaste = (e: KeyboardEvent) => {
      if (e.key !== 'Escape' || e.defaultPrevented) return;
      if (document.querySelector('dialog[open], [role="menu"], [popover]:popover-open')) return;
      const ziel = e.target as HTMLElement | null;
      if (ziel && ['INPUT', 'TEXTAREA', 'SELECT'].includes(ziel.tagName)) return;
      e.preventDefault();
      zurueck();
    };
    window.addEventListener('keydown', beiTaste);
    return () => window.removeEventListener('keydown', beiTaste);
  }, [pfadLaenge, zurueck]);

  if (!ergebnis) {
    return (
      <section className="karte ds" aria-label="Ausgaben durchsehen" aria-busy={laedt}>
        {fehler ? (
          <p className="hinweis hinweis--fehler" role="alert">
            {fehler}
          </p>
        ) : (
          <p className="leise aw-laedt">Lädt …</p>
        )}
      </section>
    );
  }

  const e = ergebnis;
  const knoten = e.anfrage.pfad.filter((g) => g !== 'buchungen');

  const zeilenMenue = (z: DrillZeile, x: number, y: number, ausloeser: HTMLElement) => {
    const pfad = [...knoten, z.schluessel];
    const punkte: AktionsPunkt[] = [];
    for (const a of z.aktionen) {
      if (a === 'buchungen') {
        punkte.push({ kennung: a, text: 'Buchungen zeigen', onWahl: () => gehen(e.ebene === 'gegenpartei' ? pfad : [...pfad, 'buchungen'], 'tiefer') });
      } else if (a === 'budget' && z.kategorie_id !== null) {
        const id = z.kategorie_id;
        punkte.push({ kennung: a, text: 'Budget festlegen …', onWahl: () => setBudget(id) });
      } else if (a === 'regel' && z.gegenpartei) {
        const gegenpartei = z.gegenpartei;
        // Die Kategorie des Wegs (Unterbereich, sonst Bereich) als Vorschlag.
        const kategorie = [...knoten].reverse().find((g) => /^(unter)?kategorie:\d+$/.test(g));
        punkte.push({ kennung: a, text: 'Regel anlegen …', onWahl: () => setRegel({ gegenpartei, kategorieId: kategorie ? Number(kategorie.split(':')[1]) : null }) });
      } else if (a === 'erklaeren') {
        punkte.push({ kennung: a, text: 'Erklären lassen', weiter: true, onWahl: () => setErklaeren({ ...e.anfrage, pfad, alle: false }) });
      }
    }
    punkte.splice(punkte.length - (z.aktionen.includes('erklaeren') ? 1 : 0), 0, { kennung: 'rechenweg', text: 'Wie gerechnet?', onWahl: () => setRechenweg(z.wert) });
    setMenue({ quelle: z.schluessel, ort: { x, y, ausloeser }, titel: `Aktionen für ${z.text}`, punkte });
  };

  const monatMenue = (m: DrillMonat, x: number, y: number, ausloeser: HTMLElement) => {
    setMenue({
      quelle: `monat:${m.monat}`,
      ort: { x, y, ausloeser },
      titel: `Aktionen für ${m.text}`,
      punkte: [
        {
          kennung: 'buchungen',
          text: 'Buchungen zeigen',
          onWahl: () => {
            setRichtung('tiefer');
            setWahl((w) => ({ ...w, von: m.monat, bis: m.monat, pfad: e.ebene === 'buchungen' ? w.pfad : [...knoten, 'buchungen'] }));
          },
        },
        { kennung: 'nur', text: `Nur ${m.text} zeigen`, onWahl: () => setWahl((w) => ({ ...w, von: m.monat, bis: m.monat })) },
        { kennung: 'rechenweg', text: 'Wie gerechnet?', onWahl: () => setRechenweg(m.wert) },
        { kennung: 'erklaeren', text: 'Erklären lassen', weiter: true, onWahl: () => setErklaeren({ ...e.anfrage, pfad: knoten, von: m.monat, bis: m.monat, alle: false }) },
      ],
    });
  };

  return (
    <section className="karte ds" aria-label="Ausgaben durchsehen" aria-busy={laedt} data-durchsehen data-ebene={e.ebene}>
      <header className="ds-kopf">
        <div className="ds-kopf__zahl">
          <span className="etikett ds-kopf__etikett">
            {e.titel} · {e.untertitel}
            {e.vorlaeufig && (
              <>
                {' '}
                <Vorlaeufig kurzinfo={e.vorlaeufig_text ?? 'Für diesen Zeitraum fehlt noch ein Kontoauszug; der Wert kann sich ändern.'} />
              </>
            )}
          </span>
          <button
            type="button"
            className="kennzahl__wert kennzahl__wert--knopf ds-kopf__wert"
            title="Wie gerechnet?"
            aria-label={`${e.summe.titel}: ${e.summe.betrag.text} – Wie gerechnet?`}
            onClick={() => setRechenweg(e.summe)}
          >
            <span className="zahl" data-kennzahl={e.summe.schluessel} data-drill-summe>
              {e.summe.betrag.text}
            </span>
          </button>
          {e.summe_vergleich && (
            <span className="ds-kopf__vergleich" data-drill-summe-vergleich>
              <span className="zahl">{e.summe_vergleich.text}</span> · {e.summe_vergleich.titel}
            </span>
          )}
        </div>
        <div className="ds-kopf__rechts">
          {e.vergleiche.length > 1 && (
            <div className="aw-umschalter" role="group" aria-label="Vergleich">
              {e.vergleiche.map((v) => (
                <button key={v.wert} type="button" className="aw-umschalter__knopf" aria-pressed={e.anfrage.vergleich === v.wert} data-vergleich={v.wert || 'ohne'} onClick={() => setWahl((w) => ({ ...w, vergleich: v.wert }))}>
                  {v.text}
                </button>
              ))}
            </div>
          )}
          <button type="button" className="knopf knopf--klein knopf--text knopf--weiter" data-drill-erklaeren onClick={() => setErklaeren({ ...e.anfrage, pfad: knoten, alle: false })}>
            Erklären lassen
          </button>
        </div>
      </header>

      {e.hinweise.length > 0 && (
        <Hinweise merkmale={{ 'data-aw-hinweise': '' }}>
          {e.hinweise.map((h) => (
            <Hinweis key={h.text} stufe={h.ton === 'achtung' ? 'achtung' : 'hinweis'} kennung={h.kennung}>
              {h.text}
            </Hinweis>
          ))}
        </Hinweise>
      )}

      <nav className="ds-krumen" aria-label="Weg">
        {e.krumen.map((k, nr) => {
          const letzte = nr === e.krumen.length - 1;
          return (
            <span key={k.pfad.join('/') || 'alle'} className="ds-krumen__glied">
              {nr > 0 && (
                <span className="ds-krumen__trenner" aria-hidden="true">
                  /
                </span>
              )}
              {letzte ? (
                <span className="ds-krumen__hier" aria-current="location">
                  {k.text}
                </span>
              ) : (
                <button type="button" className="knopf knopf--klein knopf--text knopf--weiter" data-krume={nr} onClick={() => gehen(k.pfad, 'zurueck')}>
                  {k.text}
                </button>
              )}
            </span>
          );
        })}
        {e.krumen.length > 1 && (
          <button type="button" className="knopf knopf--klein ds-krumen__zurueck" data-drill-zurueck onClick={zurueck}>
            Eine Ebene zurück <kbd className="kuerzel" aria-hidden="true">Esc</kbd>
          </button>
        )}
      </nav>

      {e.monate.length > 1 && (
        <section className="ds-je-monat" aria-label="Je Monat">
          <div className="ds-je-monat__kopf">
            <span>
              <span className="etikett">Je Monat</span>{' '}
              <span className="ds-hinweis" data-monatswahl-hinweis>
                Ziehen wählt einen Zeitraum. Tastatur: Pfeile bewegen, Eingabe wählt, Umschalt + Pfeil erweitert, Esc hebt auf.
              </span>
            </span>
            {e.abschnitt && (
              <span className="ds-je-monat__wahl">
                <span className="ds-abschnitt" data-abschnitt>
                  {e.abschnitt_text}
                </span>
                <button type="button" className="knopf knopf--klein knopf--text knopf--weiter" data-abschnitt-aufheben onClick={() => setWahl((w) => ({ ...w, von: '', bis: '' }))}>
                  Ganzen Zeitraum zeigen
                </button>
              </span>
            )}
          </div>
          <Monatswahl monate={e.monate} abschnitt={e.abschnitt} beschriftung="Ausgaben je Monat – Zeitraum wählen" onWahl={(von, bis) => setWahl((w) => ({ ...w, von, bis }))} onMenue={monatMenue} />
          {e.vergleich_text && e.anfrage.vergleich === 'vorjahr' && e.monate.some((m) => m.vergleich?.marke != null) && (
            <p className="dg-legende ds-legende">
              <span>
                <span className="dg-vergleich ds-legende__strich" aria-hidden="true" />
                Vorjahr
              </span>
              {e.monate.some((m) => m.laeuft) && (
                <span>
                  <span className="dg-balken dg-balken--offen dg-legende__farbe" aria-hidden="true" />
                  läuft noch
                </span>
              )}
            </p>
          )}
        </section>
      )}

      {e.vergleich_text && (
        <p className="ds-hinweis" data-vergleich-text>
          {e.vergleich_text}
        </p>
      )}

      <section
        ref={aufteilung}
        key={`${e.anfrage.pfad.join('/')}|${e.anfrage.alle}`}
        className={`ds-ebene ds-ebene--${richtung}${laedt ? ' aw-alt' : ''}`}
        aria-label={e.ebene_text}
        data-drill-ebene={e.ebene}
      >
        <h3 className="etikett ds-ebene__titel">
          {e.ebene_text}
          {e.abschnitt && ` · ${e.abschnitt_text}`}
          <Hilfe titel="So geht es weiter">
            {e.ebene === 'buchungen'
              ? 'Eine Zeile anklicken öffnet die Buchung.'
              : 'Eine Zeile anklicken führt tiefer hinein – vom Bereich über Unterbereich und Gegenpartei bis zur einzelnen Buchung. Rechtsklick oder „…“ öffnet die Aktionen: Buchungen zeigen, Budget festlegen, Regel anlegen, Erklären lassen. Esc geht eine Ebene zurück. Die Zeilen einer Ebene ergeben zusammen genau die Summe oben.'}
          </Hilfe>
        </h3>
        {e.leer && <p className="leise">{e.leer}</p>}
        {e.zeilen.map((z) => (
          <div key={z.schluessel} className={`ds-zeile${z.rest ? ' ds-zeile--rest' : ''}`}>
            <button
              type="button"
              className="ds-zeile__knopf"
              data-drill-zeile={z.schluessel}
              aria-label={`${z.text}: ${z.wert.betrag.text}${z.anteil ? `, ${z.anteil}` : ''}, ${z.anzahl_text}${z.vorlaeufig ? ', vorläufig' : ''}${z.vergleich ? `. ${z.vergleich.titel}` : ''} – ${z.rest ? 'alle einzeln zeigen' : 'hineinsehen'}`}
              onClick={(ereignis) => {
                fokusNachLaden.current = ereignis.detail === 0;
                if (z.rest) {
                  setRichtung('gleich');
                  setAlle(true);
                } else gehen([...knoten, z.schluessel], 'tiefer');
              }}
              onContextMenu={(ereignis) => {
                if (z.rest) return;
                ereignis.preventDefault();
                zeilenMenue(z, ereignis.clientX, ereignis.clientY, ereignis.currentTarget);
              }}
            >
              <span className="ds-zeile__name">{z.text}</span>
              <span className="ds-zeile__schiene" aria-hidden="true">
                <span className="dg-balken ds-zeile__balken" style={{ width: `${z.breite / 10}%` }} />
                {z.vergleich?.marke != null && <span className="dg-vergleich ds-zeile__marke" style={{ left: `${z.vergleich.marke / 10}%` }} data-vergleich-marke />}
              </span>
              <span className="zahl ds-zeile__wert" data-kennzahl={z.wert.schluessel}>
                {z.wert.betrag.text}
              </span>
              <span className="ds-zeile__neben" title={z.vergleich?.titel}>
                {z.vergleich ? <span data-drill-vergleich>{z.vergleich.text}</span> : z.anteil}
                {z.vorlaeufig && !e.vorlaeufig && <span className="pille pille--achtung">vorläufig</span>}
              </span>
            </button>
            {z.aktionen.length > 0 && (
              <button
                type="button"
                className="ds-zeile__mehr"
                aria-label={`Aktionen für ${z.text}`}
                aria-haspopup="menu"
                aria-expanded={menue?.quelle === z.schluessel}
                title="Aktionen"
                data-drill-mehr={z.schluessel}
                onClick={(ereignis) => {
                  const r = ereignis.currentTarget.getBoundingClientRect();
                  zeilenMenue(z, r.right - 8, r.bottom, ereignis.currentTarget);
                }}
              >
                …
              </button>
            )}
          </div>
        ))}
        {e.ebene === 'buchungen' && e.buchungen.length > 0 && (
          <>
            {e.buchungen_hinweis && <Hinweis>{e.buchungen_hinweis}</Hinweis>}
            <div className="schiebekasten">
              <table className="aw-tabelle aw-buchungen ds-buchungen">
                <thead>
                  <tr>
                    <th scope="col">Datum</th>
                    <th scope="col">Gegenpartei</th>
                    <th scope="col">Kategorie</th>
                    <th scope="col">Konto</th>
                    <th scope="col" className="rechts">
                      Betrag
                    </th>
                  </tr>
                </thead>
                <tbody>
                  {e.buchungen.map((b) => (
                    <tr
                      key={`${b.id}-${b.betrag.cent}`}
                      className="aw-buchungen__zeile"
                      tabIndex={0}
                      data-buchung={b.id}
                      onClick={() => setBuchung(b.id)}
                      onKeyDown={(ereignis) => {
                        if (ereignis.key === 'Enter') setBuchung(b.id);
                      }}
                    >
                      <td className="zahl">{b.datum}</td>
                      <td>
                        <span className="fett">{b.name}</span>
                        {b.zweck && <span className="aw-buchungen__zweck">{b.zweck}</span>}
                      </td>
                      <td>
                        <span className={`pille ${b.kategorie.art === 'ohne' ? 'pille--achtung' : 'pille--neutral'}`}>{b.kategorie.text}</span>
                      </td>
                      <td>{b.konto}</td>
                      <td className="rechts zahl">{b.betrag.text}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </>
        )}
      </section>

      {fehler && (
        <p className="hinweis hinweis--fehler" role="alert">
          {fehler}
        </p>
      )}

      {menue && <AktionsMenue titel={menue.titel} ort={menue.ort} punkte={menue.punkte} onSchliessen={() => setMenue(null)} />}
      {rechenweg && (
        <Dialog titel={`${rechenweg.titel} – wie gerechnet?`} untertitel="Rechenweg" onSchliessen={() => setRechenweg(null)} merkmale={{ 'data-seitenpanel': '' }}>
          <Rechenweg zeilen={rechenweg.rechenweg} ergebnisTitel={rechenweg.titel} ergebnis={rechenweg.betrag} schluessel={rechenweg.schluessel} />
        </Dialog>
      )}
      {buchung !== null && <BuchungPanel id={buchung} onSchliessen={() => setBuchung(null)} />}
      {budget !== null && <BudgetDialog ziel={{ posten_id: null, kategorie_id: budget }} onSchliessen={() => setBudget(null)} />}
      {regel && <RegelDialog gegenpartei={regel.gegenpartei} kategorieId={regel.kategorieId} onSchliessen={() => setRegel(null)} />}
      {erklaeren && (
        <ErklaerLeiste
          anfrage={erklaeren}
          onSchliessen={() => setErklaeren(null)}
          onPfad={(pfad) => {
            setRichtung('tiefer');
            setAlle(false);
            setWahl((w) => ({ ...w, pfad, von: erklaeren.von, bis: erklaeren.bis }));
          }}
          onBuchung={setBuchung}
        />
      )}
    </section>
  );
}
