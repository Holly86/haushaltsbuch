// P3 · Einzelheiten eines Vertrags (Vorlage KITTEN): Kopf mit Kennzahlen, darunter je Teil ein
// aufklappbarer Abschnitt mit Kurzzeile (Varianten, frei werdende Rate, Zahlungen, Tilgungsplan,
// Fristen, Angaben). Eingaben (Status, Frist, Varianten, Zuordnen) und der ganze Tilgungsplan öffnen
// als Dialog. Zeigt nur an, was der Kern liefert.
import { useEffect, useId, useState, type FormEvent } from 'react';
import { aufrufen, fehlertext } from '../api';
import { useGeladen } from '../plan/laden';
import { springen } from '../springen';
import { Abschnitt } from '../teile/Abschnitt';
import { Dialog } from '../teile/Dialog';
import { Kennzahl as KennzahlKachel } from '../teile/Kennzahl';
import type { Kennzahl } from '../vertrag';
import type { Schreiben } from '../vertrag/schreiben';
import type {
  BuchungZeile,
  FristEingabe,
  TilgungAnsicht,
  TilgungZeile,
  VariantenAnsicht,
  VariantenEingabe,
  VertraegeAnsicht,
  VertragDetail,
  VertragEingabe,
  VertragStatus,
} from '../vertrag/vertraege';
import { Feld, Meldung, Pille, ausfuehren, type Rueckmeldung } from './teile';

interface Eigenschaften {
  ansicht: VertraegeAnsicht;
  id: number;
  onRechenweg: (kennzahl: Kennzahl) => void;
  onBearbeiten: (eingabe: VertragEingabe) => void;
  onSchreiben: (schreiben: Schreiben) => void;
}

function Buchungen({ liste }: { liste: BuchungZeile[] }) {
  return (
    <>
      {liste.map((b) => (
        <span key={b.umsatz_id} className="vt-buchung">
          {b.datum} · <span className="zahl">{b.betrag.text}</span> · {b.text}
          {b.zusatz && ` · ${b.zusatz}`}
        </span>
      ))}
    </>
  );
}

/** Ergebnis der Varianten: Tabelle und Sätze. Steht im Abschnitt und im Dialog „Varianten rechnen“. */
function VariantenTabelle({ v, onRechenweg }: { v: VariantenAnsicht; onRechenweg: (kennzahl: Kennzahl) => void }) {
  return (
    <>
      <div className="schiebekasten">
        <table className="vt-tabelle">
          <thead>
            <tr>
              <th scope="col">Variante</th>
              <th scope="col" className="rechts">
                Raten
              </th>
              <th scope="col" className="rechts">
                Zinsen bis Ende
              </th>
              <th scope="col" className="rechts">
                Wechselkosten
              </th>
              <th scope="col" className="rechts">
                Ersparnis
              </th>
              <th scope="col">Bewertung</th>
            </tr>
          </thead>
          <tbody>
            {v.zeilen.map((z) => (
              <tr key={z.kennung} data-variante={z.kennung}>
                <td>
                  <span className="vt-tabelle__stark">{z.titel}</span>
                  <span className="vt-buchung">{z.unter}</span>
                </td>
                <td className="rechts zahl">{z.raten}</td>
                <td className="rechts zahl" data-kennzahl={z.zinsen.schluessel}>
                  {z.zinsen.betrag.text}
                </td>
                <td className="rechts zahl">{z.kosten ? z.kosten.text : '–'}</td>
                <td className="rechts">
                  {z.ersparnis ? (
                    <button
                      type="button"
                      className="vt-wertknopf zahl"
                      title="Wie gerechnet?"
                      onClick={() => z.ersparnis && onRechenweg(z.ersparnis)}
                    >
                      <span data-kennzahl={z.ersparnis.schluessel}>{z.ersparnis.betrag.text}</span>
                      <span className="nur-vorlesen"> – wie gerechnet?</span>
                    </button>
                  ) : (
                    '–'
                  )}
                </td>
                <td>
                  <Pille pille={z.bewertung} />
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      <ul className="vt-saetze">
        {v.saetze.map((satz) => (
          <li key={satz}>{satz}</li>
        ))}
      </ul>
    </>
  );
}

function Varianten({
  vertragId,
  start,
  onRechenweg,
}: {
  vertragId: number;
  start: VariantenAnsicht;
  onRechenweg: (kennzahl: Kennzahl) => void;
}) {
  const [v, setV] = useState(start);
  const [eingabe, setEingabe] = useState<VariantenEingabe>(start.eingabe);
  const [fehler, setFehler] = useState<string | null>(null);
  const [offen, setOffen] = useState(false);
  const formId = useId();
  useEffect(() => {
    setV(start);
    setEingabe(start.eingabe);
    setFehler(null);
  }, [start]);

  const rechnen = (ereignis: FormEvent) => {
    ereignis.preventDefault();
    aufrufen('vertrag_varianten', { id: vertragId, eingabe })
      .then((neu) => {
        setV(neu);
        setFehler(null);
      })
      .catch((grund: unknown) => setFehler(fehlertext(grund)));
  };

  return (
    <>
      <Abschnitt
        titel={`Varianten zum Stichtag ${v.stichtag}`}
        merken="vertrag.varianten"
        rechts={`Restschuld dann ${v.restschuld.text}`}
        aktionen={
          <button type="button" className="knopf knopf--klein" onClick={() => setOffen(true)}>
            Varianten rechnen
          </button>
        }
        merkmale={{ 'aria-label': 'Varianten zum Stichtag', 'data-varianten': '' }}
      >
        <VariantenTabelle v={v} onRechenweg={onRechenweg} />
      </Abschnitt>
      {offen && (
        <Dialog
          titel="Varianten rechnen"
          untertitel={`Stichtag ${v.stichtag} · Restschuld dann ${v.restschuld.text} · vom Programm gerechnet, centgenau`}
          breite="breit"
          onSchliessen={() => setOffen(false)}
          merkmale={{ 'data-varianten-dialog': '' }}
          fuss={
            <>
              <button type="button" className="knopf" onClick={() => setOffen(false)}>
                Schließen
              </button>
              <button type="submit" form={formId} className="knopf knopf--haupt">
                Neu rechnen
              </button>
            </>
          }
        >
          <form id={formId} className="vt-eingabezeile" onSubmit={rechnen}>
            <Feld titel="Sondertilgung in €">
              {(id) => (
                <input
                  id={id}
                  className="eingabe zahl"
                  inputMode="decimal"
                  value={eingabe.sondertilgung}
                  onChange={(x) => setEingabe({ ...eingabe, sondertilgung: x.target.value })}
                />
              )}
            </Feld>
            <Feld titel="Wechselkosten in €">
              {(id) => (
                <input
                  id={id}
                  className="eingabe zahl"
                  inputMode="decimal"
                  placeholder="leer = gesetzliche Obergrenze"
                  value={eingabe.kosten}
                  onChange={(x) => setEingabe({ ...eingabe, kosten: x.target.value })}
                />
              )}
            </Feld>
            <Feld titel="Umschulden zu % Sollzins">
              {(id) => (
                <input
                  id={id}
                  className="eingabe zahl"
                  inputMode="decimal"
                  placeholder="leer = nicht rechnen"
                  value={eingabe.neuer_zins}
                  onChange={(x) => setEingabe({ ...eingabe, neuer_zins: x.target.value })}
                />
              )}
            </Feld>
          </form>
          {fehler && (
            <div className="vt-panel-inhalt">
              <div className="hinweis hinweis--fehler" role="alert">
                {fehler}
              </div>
            </div>
          )}
          <VariantenTabelle v={v} onRechenweg={onRechenweg} />
        </Dialog>
      )}
    </>
  );
}

/** Tabelle der Raten; im Abschnitt die nächsten, im Dialog alle. */
function RatenTabelle({ plan, raten, mitSumme }: { plan: TilgungAnsicht; raten: TilgungZeile[]; mitSumme: boolean }) {
  return (
    <div className="schiebekasten">
      <table className="vt-tabelle">
        <thead>
          <tr>
            <th scope="col">Nr.</th>
            <th scope="col">Fällig</th>
            <th scope="col" className="rechts">
              Rate
            </th>
            <th scope="col" className="rechts">
              Zins
            </th>
            {plan.mit_gebuehr && (
              <th scope="col" className="rechts">
                Gebühr
              </th>
            )}
            <th scope="col" className="rechts">
              Tilgung
            </th>
            <th scope="col" className="rechts">
              Restschuld
            </th>
          </tr>
        </thead>
        <tbody>
          {raten.map((z) => (
            <tr key={z.nr} className={z.naechste ? 'vt-tabelle__naechste' : z.vorbei ? 'vt-tabelle__vorbei' : undefined}>
              <td>
                {z.nr}
                {z.naechste && <span className="nur-vorlesen"> – nächste Rate</span>}
              </td>
              <td>{z.datum}</td>
              <td className="rechts zahl">{z.rate.text}</td>
              <td className="rechts zahl">{z.zins.text}</td>
              {plan.mit_gebuehr && <td className="rechts zahl">{z.gebuehr.text}</td>}
              <td className="rechts zahl">{z.tilgung.text}</td>
              <td className="rechts zahl">{z.rest.text}</td>
            </tr>
          ))}
        </tbody>
        {mitSumme && (
          <tfoot>
            <tr>
              <td colSpan={2}>Alle {plan.zeilen.length} Raten</td>
              <td className="rechts zahl">{plan.summe_rate.text}</td>
              <td className="rechts zahl">{plan.summe_zins.text}</td>
              {plan.mit_gebuehr && <td className="rechts zahl">{plan.summe_gebuehr.text}</td>}
              <td className="rechts zahl">{plan.summe_tilgung.text}</td>
              <td />
            </tr>
          </tfoot>
        )}
      </table>
    </div>
  );
}

/** So viele Raten zeigt der Tilgungsplan zuerst: die nächste und ihre Nachbarn. */
const RATEN_KURZ = 6;

/** Fristen mit diesem Ton stehen auch im zugeklappten Abschnitt sichtbar da. */
const DRINGEND = new Set(['wichtig', 'achtung']);

export function Einzelheiten({ ansicht, id, onRechenweg, onBearbeiten, onSchreiben }: Eigenschaften) {
  const [jahr, setJahr] = useState<number | null>(null);
  const [alleRaten, setAlleRaten] = useState(false);
  const [meldung, setMeldung] = useState<Rueckmeldung | null>(null);
  const [zuordnen, setZuordnen] = useState(false);
  const [frist, setFrist] = useState<FristEingabe | null>(null);
  const [status, setStatus] = useState<{ status: VertragStatus; zum: string } | null>(null);
  const fristForm = useId();
  const statusForm = useId();
  const { daten, fehler } = useGeladen(() => aufrufen('vertrag_detail', { id, jahr }), `${id}:${jahr ?? ''}`);

  useEffect(() => {
    setJahr(null);
    setAlleRaten(false);
    setMeldung(null);
    setZuordnen(false);
    setFrist(null);
    setStatus(null);
  }, [id]);

  if (!daten || daten.id !== id) {
    return (
      <section className="karte">
        {fehler ? (
          <div className="karte__inhalt">
            <div className="hinweis hinweis--fehler" role="alert">
              {fehler}
            </div>
          </div>
        ) : (
          <p className="karte__leer">Vertrag wird geladen …</p>
        )}
      </section>
    );
  }
  const d: VertragDetail = daten;
  const plan = d.tilgungsplan;
  const naechsteNr = plan ? Math.max(0, plan.zeilen.findIndex((z) => z.naechste)) : 0;
  const naechsteRate = plan?.zeilen.find((z) => z.naechste) ?? null;
  const raten = plan ? plan.zeilen.slice(Math.max(0, naechsteNr - 2), Math.max(0, naechsteNr - 2) + RATEN_KURZ) : [];
  const dringend = d.fristen.filter((f) => DRINGEND.has(f.ton));

  const kuendigung = () => {
    aufrufen('vertrag_kuendigung_entwerfen', { id })
      .then(onSchreiben)
      .catch((grund: unknown) => setMeldung({ art: 'fehler', text: fehlertext(grund) }));
  };

  return (
    <>
      <section className="karte" aria-label={d.titel} data-vertrag-kopf>
        <div className="vt-kopf">
          <div className="vt-kopf__text">
            <h2 className="vt-kopf__titel">{d.titel}</h2>
            <div className="vt-kopf__unter">
              {d.unter} · <Pille pille={d.status} />
            </div>
          </div>
          <div className="vt-knoepfe">
            {d.laeuft && (
              <button type="button" className="knopf" onClick={kuendigung}>
                Kündigung entwerfen
              </button>
            )}
            <button
              type="button"
              className="knopf"
              onClick={() => setStatus({ status: d.laeuft ? 'gekuendigt' : 'laeuft', zum: '' })}
            >
              Status ändern
            </button>
            <button type="button" className="knopf knopf--dunkel" onClick={() => onBearbeiten(d.eingabe)}>
              Bearbeiten
            </button>
          </div>
        </div>
        <div className="vt-kacheln">
          {d.kacheln.map((k) => (
            <KennzahlKachel
              key={k.titel}
              titel={k.titel}
              wert={k.wert}
              schluessel={k.kennzahl?.schluessel}
              untertitel={k.unter}
              onRechenweg={k.kennzahl ? () => k.kennzahl && onRechenweg(k.kennzahl) : undefined}
            />
          ))}
        </div>
        <div className="vt-saetze-kopf">
          <p className={`vt-satz vt-satz--${d.abgleich.ton}`} data-abgleich>
            {d.abgleich.text}
          </p>
          <p className="vt-satz vt-satz--neutral">{d.plan}</p>
          {plan && <p className={`vt-satz vt-satz--${plan.pruefung.ton}`}>{plan.pruefung.text}</p>}
          {d.tilgung_fehlt && <p className="vt-satz vt-satz--achtung">{d.tilgung_fehlt}</p>}
        </div>
      </section>

      <Meldung meldung={meldung} />

      {d.frei && d.frei.antworten.length === 0 && (
        <Abschnitt titel={d.frei.titel} merken="vertrag.frei" merkmale={{ 'aria-label': 'Frei werdende Rate', 'data-frei': '' }}>
          <p className="vt-satz vt-satz--neutral">{d.frei.text}</p>
        </Abschnitt>
      )}
      {d.frei && d.frei.antworten.length > 0 && (
        <section className="karte vt-frei" aria-label="Frei werdende Rate" data-frei>
          <div className="vt-kopf">
            <div className="vt-kopf__text">
              <h3 className="karte__titel">{d.frei.titel}</h3>
              <div className="vt-kopf__unter">{d.frei.text}</div>
            </div>
            <div className="vt-knoepfe" role="group" aria-label="Verteilung festlegen">
              {d.frei.antworten.map((a, i) => (
                <button
                  key={a.kennung}
                  type="button"
                  className={`knopf knopf--klein${i === 0 ? ' knopf--dunkel' : ''}`}
                  onClick={() => ausfuehren('vertrag_frei_entscheiden', { id, entscheidung: a.kennung }, setMeldung)}
                >
                  {a.text}
                </button>
              ))}
            </div>
          </div>
        </section>
      )}

      {d.varianten && <Varianten vertragId={id} start={d.varianten} onRechenweg={onRechenweg} />}

      <Abschnitt
        titel={`Zahlungen ${d.zahlungen.jahr}`}
        merken="vertrag.zahlungen"
        kurz="laut Vertrag gegen belastet"
        rechts={
          <>
            Unterschied{' '}
            <span className="zahl" data-kennzahl={d.zahlungen.unterschied.schluessel}>
              {d.zahlungen.unterschied.betrag.text}
            </span>
          </>
        }
        aktionen={
          <button type="button" className="knopf knopf--klein" onClick={() => setZuordnen(true)}>
            Buchung von Hand zuordnen
          </button>
        }
        merkmale={{ 'aria-label': 'Zahlungen', 'data-zahlungen': '' }}
      >
        {d.zahlungen.jahre.length > 1 && (
          <div className="vt-leiste">
            <label className="vt-unter">
              Jahr{' '}
              <select className="auswahl" value={d.zahlungen.jahr} onChange={(x) => setJahr(Number(x.target.value))}>
                {d.zahlungen.jahre.map((j) => (
                  <option key={j} value={j}>
                    {j}
                  </option>
                ))}
              </select>
            </label>
          </div>
        )}
        <div className="schiebekasten">
          <table className="vt-tabelle">
            <thead>
              <tr>
                <th scope="col">Fällig</th>
                <th scope="col" className="rechts">
                  Laut Vertrag
                </th>
                <th scope="col" className="rechts">
                  Belastet
                </th>
                <th scope="col">Stand</th>
                <th scope="col">Buchungen</th>
              </tr>
            </thead>
            <tbody>
              {d.zahlungen.zeilen.length === 0 && (
                <tr>
                  <td colSpan={5}>In diesem Jahr ist nichts fällig.</td>
                </tr>
              )}
              {d.zahlungen.zeilen.map((z) => (
                <tr key={z.faellig}>
                  <td>{z.faellig}</td>
                  <td className="rechts zahl">{z.soll.text}</td>
                  <td className="rechts zahl">{z.ist ? z.ist.text : '–'}</td>
                  <td>
                    <Pille pille={z.zustand} />
                  </td>
                  <td>
                    {z.buchungen.map((b) => (
                      <span key={b.umsatz_id} className="vt-buchung">
                        {b.datum} · <span className="zahl">{b.betrag.text}</span>
                        {b.zusatz && ` · ${b.zusatz}`}{' '}
                        <button
                          type="button"
                          className="knopf knopf--klein"
                          onClick={() => ausfuehren('vertrag_zahlung_loesen', { umsatzId: b.umsatz_id }, setMeldung)}
                        >
                          Lösen
                        </button>
                      </span>
                    ))}
                  </td>
                </tr>
              ))}
            </tbody>
            <tfoot>
              <tr>
                <td>Verglichen</td>
                <td className="rechts zahl">{d.zahlungen.soll.text}</td>
                <td className="rechts zahl">{d.zahlungen.ist.text}</td>
                <td colSpan={2}>
                  <button type="button" className="knopf knopf--klein" onClick={() => onRechenweg(d.zahlungen.unterschied)}>
                    Unterschied{' '}
                    <span className="zahl" data-kennzahl={d.zahlungen.unterschied.schluessel}>
                      {d.zahlungen.unterschied.betrag.text}
                    </span>{' '}
                    · wie gerechnet?
                  </button>
                </td>
              </tr>
            </tfoot>
          </table>
        </div>
        {d.zahlungen.ohne_termin.length > 0 && (
          <div className="karte__inhalt">
            <strong className="vt-unter">Zugeordnet, aber ohne passende Fälligkeit</strong>
            <Buchungen liste={d.zahlungen.ohne_termin} />
          </div>
        )}
        {d.zahlungen.hinweis && <div className="vt-karte__fuss">{d.zahlungen.hinweis}</div>}
      </Abschnitt>

      {plan && (
        <Abschnitt
          titel="Tilgungsplan"
          merken="vertrag.tilgungsplan"
          kurz={naechsteRate ? `nächste Rate ${naechsteRate.datum}` : undefined}
          rechts={naechsteRate ? `danach Restschuld ${naechsteRate.rest.text}` : undefined}
          aktionen={
            plan.zeilen.length > RATEN_KURZ ? (
              <button type="button" className="knopf knopf--klein" onClick={() => setAlleRaten(true)}>
                Alle {plan.zeilen.length} Raten zeigen
              </button>
            ) : undefined
          }
          merkmale={{ 'aria-label': 'Tilgungsplan', 'data-tilgungsplan': '' }}
        >
          <RatenTabelle plan={plan} raten={raten} mitSumme />
        </Abschnitt>
      )}

      <Abschnitt
        key={`fristen:${d.id}`}
        titel="Fristen"
        offen={dringend.length > 0}
        status={
          d.fristen.length === 0 ? (
            <span className="pille">keine bekannt</span>
          ) : (
            (dringend.length > 0 ? dringend : d.fristen.slice(0, 1)).map((f) => (
              <span key={`${f.etikett}:${f.datum}`} className={`pille pille--${f.ton} vt-pille--${f.ton}`}>
                {f.ton === 'wichtig' && <span className="nur-vorlesen">Achtung: </span>}
                {f.etikett} {f.datum}
              </span>
            ))
          )
        }
        rechts={d.fristen.length > 1 ? `${d.fristen.length} Fristen` : undefined}
        aktionen={
          <button type="button" className="knopf knopf--klein" onClick={() => setFrist(d.neue_frist)}>
            Frist eintragen
          </button>
        }
        merkmale={{ 'aria-label': 'Fristen', 'data-fristen': '' }}
      >
        {d.fristen.length === 0 && (
          <p className="karte__leer">
            Keine Frist bekannt. Kündigung, Zinsbindung und 0-%-Phase rechnet das Programm aus den Vertragsangaben.
          </p>
        )}
        <ul className="vt-eintraege">
          {d.fristen.map((f) => (
            <li key={`${f.etikett}:${f.datum}`} className="vt-eintrag">
              <span className={`pille vt-eintrag__etikett pille--${f.ton} vt-pille--${f.ton}`}>{f.etikett}</span>
              <div>
                <div className="vt-eintrag__titel">{f.datum}</div>
                <div className="vt-eintrag__text">
                  {f.text}
                  {f.fundstelle && ` Fundstelle: ${f.fundstelle}.`}
                </div>
              </div>
              <div className="vt-eintrag__knoepfe">
                {f.dokument_id !== null && f.dokument && (
                  <button
                    type="button"
                    className="knopf knopf--klein"
                    onClick={() => springen({ seite: 'eingang', reiter: null, id: f.dokument_id })}
                  >
                    {f.dokument} <span aria-hidden="true">→</span>
                  </button>
                )}
                {f.eingabe && (
                  <>
                    <button type="button" className="knopf knopf--klein" onClick={() => setFrist(f.eingabe)}>
                      Ändern
                    </button>
                    <button
                      type="button"
                      className="knopf knopf--klein"
                      onClick={() => ausfuehren('vertrag_frist_loeschen', { id: f.eingabe?.id ?? 0 }, setMeldung)}
                    >
                      Entfernen
                    </button>
                  </>
                )}
              </div>
            </li>
          ))}
        </ul>
      </Abschnitt>

      <Abschnitt
        titel="Angaben zum Vertrag"
        merken="vertrag.angaben"
        kurz={d.angaben
          .slice(0, 2)
          .map((a) => a.wert)
          .join(' · ')}
        rechts={d.konditionen.length === 1 ? '1 Kondition' : `${d.konditionen.length} Konditionen`}
        merkmale={{ 'aria-label': 'Angaben zum Vertrag', 'data-angaben': '' }}
      >
        <dl className="vt-angaben">
          {d.angaben.map((a) => (
            <div key={a.name} className="vt-angaben__paar">
              <dt>{a.name}</dt>
              <dd>{a.wert}</dd>
            </div>
          ))}
        </dl>
        <h4 className="abschnitt-titel">Konditionen mit Gültigkeit</h4>
        <ul className="vt-liste-schlicht">
          {d.konditionen.map((k) => (
            <li key={k.id}>
              <span>{k.text}</span>
              {k.loeschbar && (
                <button
                  type="button"
                  className="knopf knopf--klein"
                  onClick={() => ausfuehren('vertrag_kondition_loeschen', { id: k.id }, setMeldung)}
                >
                  Entfernen
                </button>
              )}
            </li>
          ))}
        </ul>
        {d.dokumente.length > 0 && (
          <>
            <h4 className="abschnitt-titel">Dokumente</h4>
            <ul className="vt-liste-schlicht">
              {d.dokumente.map((dok) => (
                <li key={dok.id}>
                  <span>{dok.name}</span>
                  <button
                    type="button"
                    className="knopf knopf--klein"
                    onClick={() => springen({ seite: 'eingang', reiter: null, id: dok.id })}
                  >
                    Im Eingang zeigen <span aria-hidden="true">→</span>
                  </button>
                </li>
              ))}
            </ul>
          </>
        )}
        <h4 className="abschnitt-titel">Verlauf</h4>
        <ul className="vt-liste-schlicht">
          {d.historie.map((zeile) => (
            <li key={zeile}>{zeile}</li>
          ))}
        </ul>
      </Abschnitt>

      {status && (
        <Dialog
          titel="Status ändern"
          untertitel={d.titel}
          breite="schmal"
          onSchliessen={() => setStatus(null)}
          merkmale={{ 'data-status-dialog': '' }}
          fuss={
            <>
              <button type="button" className="knopf" onClick={() => setStatus(null)}>
                Abbrechen
              </button>
              <button type="submit" form={statusForm} className="knopf knopf--haupt">
                Übernehmen
              </button>
            </>
          }
        >
          <form
            id={statusForm}
            className="vt-formular"
            onSubmit={(ereignis) => {
              ereignis.preventDefault();
              ausfuehren('vertrag_status_setzen', { id, status: status.status, zum: status.zum }, setMeldung, () =>
                setStatus(null),
              );
            }}
          >
            <Feld titel="Neuer Status">
              {(feldId) => (
                <select
                  id={feldId}
                  className="auswahl"
                  value={status.status}
                  onChange={(x) => setStatus({ ...status, status: x.target.value as VertragStatus })}
                >
                  <option value="laeuft">läuft</option>
                  <option value="gekuendigt">gekündigt zum …</option>
                  <option value="abgezahlt">abgezahlt oder beendet am …</option>
                </select>
              )}
            </Feld>
            {status.status !== 'laeuft' && (
              <Feld titel="Datum">
                {(feldId) => (
                  <input
                    id={feldId}
                    className="eingabe"
                    placeholder="TT.MM.JJJJ"
                    value={status.zum}
                    required
                    onChange={(x) => setStatus({ ...status, zum: x.target.value })}
                  />
                )}
              </Feld>
            )}
            <Meldung meldung={meldung} />
          </form>
        </Dialog>
      )}

      {frist && (
        <Dialog
          titel={frist.id === null ? 'Frist eintragen' : 'Frist ändern'}
          untertitel={d.titel}
          onSchliessen={() => setFrist(null)}
          merkmale={{ 'data-frist-dialog': '' }}
          fuss={
            <>
              <button type="button" className="knopf" onClick={() => setFrist(null)}>
                Abbrechen
              </button>
              <button type="submit" form={fristForm} className="knopf knopf--haupt">
                Frist speichern
              </button>
            </>
          }
        >
          <form
            id={fristForm}
            className="vt-formular"
            onSubmit={(ereignis) => {
              ereignis.preventDefault();
              ausfuehren('vertrag_frist_speichern', { frist }, setMeldung, () => setFrist(null));
            }}
          >
            <div className="vt-formular__paar">
              <Feld titel="Art">
                {(feldId) => (
                  <select
                    id={feldId}
                    className="auswahl"
                    value={frist.art}
                    onChange={(x) => setFrist({ ...frist, art: x.target.value as FristEingabe['art'] })}
                  >
                    <option value="angebot">Angebot gültig bis</option>
                    <option value="kuendigung">Kündigung</option>
                    <option value="zinsbindung">Zinsbindung endet</option>
                    <option value="null_prozent">0-%-Phase endet</option>
                    <option value="sonstiges">Sonstige Frist</option>
                  </select>
                )}
              </Feld>
              <Feld titel="Datum">
                {(feldId) => (
                  <input
                    id={feldId}
                    className="eingabe"
                    placeholder="TT.MM.JJJJ"
                    required
                    value={frist.datum}
                    onChange={(x) => setFrist({ ...frist, datum: x.target.value })}
                  />
                )}
              </Feld>
            </div>
            <Feld titel="Worum es geht">
              {(feldId) => (
                <input id={feldId} className="eingabe" value={frist.titel} onChange={(x) => setFrist({ ...frist, titel: x.target.value })} />
              )}
            </Feld>
            <div className="vt-formular__paar">
              <Feld titel="Fundstelle im Dokument">
                {(feldId) => (
                  <input
                    id={feldId}
                    className="eingabe"
                    placeholder="z. B. Seite 2"
                    value={frist.fundstelle}
                    onChange={(x) => setFrist({ ...frist, fundstelle: x.target.value })}
                  />
                )}
              </Feld>
              {ansicht.dokumente.length > 0 && (
                <Feld titel="Dokument">
                  {(feldId) => (
                    <select
                      id={feldId}
                      className="auswahl"
                      value={frist.dokument_id ?? ''}
                      onChange={(x) => setFrist({ ...frist, dokument_id: x.target.value === '' ? null : Number(x.target.value) })}
                    >
                      <option value="">keines</option>
                      {ansicht.dokumente.map((dok) => (
                        <option key={dok.id} value={dok.id}>
                          {dok.name}
                        </option>
                      ))}
                    </select>
                  )}
                </Feld>
              )}
            </div>
            <Meldung meldung={meldung} />
          </form>
        </Dialog>
      )}

      {zuordnen && (
        <Dialog
          titel="Buchung von Hand zuordnen"
          untertitel={`${d.titel} · freie Buchungen auf dem Belastungskonto`}
          onSchliessen={() => setZuordnen(false)}
          merkmale={{ 'data-zuordnen-dialog': '' }}
        >
          <Meldung meldung={meldung} />
          <ul className="vt-liste-schlicht vt-liste-schlicht--dialog" aria-label="Mögliche Buchungen">
            {d.zahlungen.moegliche.length === 0 && <li>Auf diesem Konto gibt es keine freie Buchung.</li>}
            {d.zahlungen.moegliche.map((b) => (
              <li key={b.umsatz_id}>
                <span>
                  {b.datum} · <span className="zahl">{b.betrag.text}</span> · {b.text}
                </span>
                <button
                  type="button"
                  className="knopf knopf--klein"
                  onClick={() => ausfuehren('vertrag_zahlung_zuordnen', { id, umsatzId: b.umsatz_id }, setMeldung)}
                >
                  Zuordnen
                </button>
              </li>
            ))}
          </ul>
        </Dialog>
      )}

      {alleRaten && plan && (
        <Dialog
          titel="Tilgungsplan"
          untertitel={`${d.titel} · Zins, Tilgung und Restschuld je Rate`}
          breite="breit"
          onSchliessen={() => setAlleRaten(false)}
          merkmale={{ 'data-tilgungsplan-dialog': '' }}
        >
          <RatenTabelle plan={plan} raten={plan.zeilen} mitSumme />
        </Dialog>
      )}
    </>
  );
}
