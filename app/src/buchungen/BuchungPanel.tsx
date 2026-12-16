import { useId, useState, type FormEvent } from 'react';
import { datenGeaendert } from '../ansicht';
import { folgefrageNachKategorie } from '../vorschlaege/oeffnen';
import { aufrufen, fehlertext } from '../api';
import { springen } from '../springen';
import { melden, type MeldungAktion } from '../teile/Meldungen';
import { Rechenweg } from '../teile/Rechenweg';
import { Seitenpanel } from '../teile/Seitenpanel';
import type {
  Aenderung,
  BuchungDetail,
  ErstattungKandidat,
  ErstattungRueckweg,
  KategorieRueckweg,
  SchlagwortVorschlag,
  TeilWunsch,
} from '../vertrag/buchungen';
import { useLaden } from './laden';
import { SchlagwortFeld, Vorschlaege } from './Schlagwoerter';

type Modus = 'ansehen' | 'kategorie' | 'aufteilen' | 'notiz' | 'umbuchung' | 'schlagwoerter' | 'erstattung' | 'erstattung-rechenweg';

interface Eigenschaften {
  id: number;
  onSchliessen: () => void;
}

interface TeilFeld {
  wert: string;
  kategorie: string;
  person: string;
}

const LEERER_TEIL: TeilFeld = { wert: '', kategorie: '', person: '' };

/**
 * Buchung im Dialog: ansehen und ändern (Kategorie mit „künftig immer so“ = Regel, Aufteilen, Notiz, Umbuchung).
 * Die Knöpfe stehen in der Fußleiste; beim Bearbeiten ist „Speichern“ der eine Hauptknopf.
 * Schritt 6 (R1): Jede gespeicherte Änderung schließt den Dialog; die Meldung des Kerns steht unten rechts.
 * Fehler bleiben im Dialog. „Ändern“ ohne Pfeil – es öffnet nur das Feld hier (Pfeil heißt Sprung).
 */
export function BuchungPanel({ id, onSchliessen }: Eigenschaften) {
  const { daten: geladen, fehler: ladefehler } = useLaden('buchung_detail', { id });
  const [modus, setModus] = useState<Modus>('ansehen');
  const [fehler, setFehler] = useState<string | null>(null);
  const [beschaeftigt, setBeschaeftigt] = useState(false);

  const [kategorie, setKategorie] = useState('');
  const [kuenftig, setKuenftig] = useState(false);
  const [notiz, setNotiz] = useState('');
  const [art, setArt] = useState<'betrag' | 'prozent'>('betrag');
  // Schritt 9: Suchwort in der Auswahl „Kauf wählen“ (grenzt nur die gezeigten Zeilen ein).
  const [erstattungSuche, setErstattungSuche] = useState('');
  const [teile, setTeile] = useState<TeilFeld[]>([LEERER_TEIL, LEERER_TEIL]);
  // Schritt 8 · S: Schlagwörter der ganzen Buchung und je Teil; Vorschlag der KI (setzt nichts).
  const [swGanz, setSwGanz] = useState<string[]>([]);
  const [swTeile, setSwTeile] = useState<string[][]>([]);
  const [kiVorschlag, setKiVorschlag] = useState<SchlagwortVorschlag | null>(null);
  const [kiFragt, setKiFragt] = useState(false);

  const d = geladen;
  const formId = useId();

  function oeffnen(neu: Modus) {
    if (!d) return;
    setFehler(null);
    if (neu === 'kategorie') {
      setKategorie(d.kategorie_wahl);
      setKuenftig(false);
    }
    if (neu === 'notiz') setNotiz(d.notiz);
    if (neu === 'erstattung') setErstattungSuche('');
    if (neu === 'schlagwoerter') {
      setSwGanz(d.schlagwoerter ?? []);
      setSwTeile(d.teile.map((t) => t.schlagwoerter ?? []));
      setKiVorschlag(null);
    }
    if (neu === 'aufteilen') {
      setArt('betrag');
      setTeile([LEERER_TEIL, LEERER_TEIL]);
    }
    setModus(neu);
  }

  async function ausfuehren<A extends Aenderung<BuchungDetail>>(
    arbeit: () => Promise<A>,
    aktion?: (antwort: A) => MeldungAktion | undefined,
  ) {
    setBeschaeftigt(true);
    setFehler(null);
    try {
      const antwort = await arbeit();
      datenGeaendert();
      onSchliessen();
      melden(antwort.meldung, 'gut', aktion?.(antwort));
    } catch (grund) {
      setFehler(fehlertext(grund));
    } finally {
      setBeschaeftigt(false);
    }
  }

  const kategorieSpeichern = (e: FormEvent) => {
    e.preventDefault();
    void ausfuehren(() =>
      aufrufen('buchung_kategorie_setzen', {
        id,
        kategorie: kategorie === '' ? null : Number(kategorie),
        kuenftig,
      }).then((antwort) => {
        // R3: kurze Folgefrage – steckt ein Vertrag dahinter?
        void folgefrageNachKategorie(id);
        return antwort;
      }),
      (antwort) => (antwort.rueckweg ? { text: 'Rückgängig', tun: () => zuruecknehmen(antwort.rueckweg!) } : undefined),
    );
  };

  /** „Rückgängig“ aus der Meldung: Der Dialog ist dann schon zu, Fehler kommen als Meldung. */
  const zuruecknehmen = (rueckweg: KategorieRueckweg) => {
    aufrufen('buchung_kategorie_zuruecknehmen', { id, rueckweg })
      .then((antwort) => {
        datenGeaendert();
        melden(antwort.meldung);
      })
      .catch((grund: unknown) => melden(fehlertext(grund), 'fehler'));
  };

  // Schritt 9 · G: Gutschrift ↔ Kauf verbinden und lösen.
  const erstattungVerbinden = (k: ErstattungKandidat) =>
    void ausfuehren(() =>
      aufrufen('erstattung_verbinden', { id, gutschriftId: k.gutschrift_id, ausgabeId: k.ausgabe_id, teilId: k.teil_id }),
    );

  const erstattungLoesen = (gutschriftId: number) =>
    void ausfuehren(
      () => aufrufen('erstattung_loesen', { id, gutschriftId }),
      (antwort) => ({ text: 'Rückgängig', tun: () => erstattungZuruecknehmen(gutschriftId, antwort.rueckweg) }),
    );

  /** „Rückgängig“ aus der Meldung: Der Dialog ist dann schon zu, Fehler kommen als Meldung. */
  const erstattungZuruecknehmen = (gutschriftId: number, rueckweg: ErstattungRueckweg) => {
    aufrufen('erstattung_zuruecknehmen', { id, gutschriftId, rueckweg })
      .then((antwort) => {
        datenGeaendert();
        melden(antwort.meldung);
      })
      .catch((grund: unknown) => melden(fehlertext(grund), 'fehler'));
  };

  const schlagwoerterSpeichern = (e: FormEvent) => {
    e.preventDefault();
    void ausfuehren(() => aufrufen('buchung_schlagwoerter_setzen', { id, ganz: swGanz, teile: d?.aufgeteilt ? swTeile : [] }));
  };

  const kiFragen = () => {
    setKiFragt(true);
    setFehler(null);
    aufrufen('buchung_schlagwort_vorschlag', { id })
      .then(setKiVorschlag)
      .catch((g: unknown) => setFehler(fehlertext(g)))
      .finally(() => setKiFragt(false));
  };

  const notizSpeichern = (e: FormEvent) => {
    e.preventDefault();
    void ausfuehren(() => aufrufen('buchung_notiz_setzen', { id, notiz }));
  };

  const aufteilenSpeichern = (e: FormEvent) => {
    e.preventDefault();
    const wunsch: TeilWunsch[] = teile.map((t) => ({
      wert: t.wert,
      kategorie: t.kategorie === '' ? null : Number(t.kategorie),
      person: t.person === '' ? null : Number(t.person),
      notiz: '',
    }));
    void ausfuehren(() => aufrufen('buchung_aufteilen', { id, art, teile: wunsch }));
  };

  const teilAendern = (nummer: number, teil: Partial<TeilFeld>) =>
    setTeile((alt) => alt.map((t, i) => (i === nummer ? { ...t, ...teil } : t)));

  // Eigene Schlüssel je Knopf: Sonst würde React den geklickten Knopf „Kategorie ändern“ als
  // „Speichern“ weiterverwenden und das Formular sofort absenden.
  const abbrechen = (
    <button key="abbrechen" type="button" className="knopf" onClick={() => setModus('ansehen')}>
      Abbrechen
    </button>
  );
  const fuss = !d ? undefined : modus === 'ansehen' ? (
    <>
      {d.umbuchung === null && !d.kategorie_vom_kauf && (
        <button key="aufteilen" type="button" className="knopf" onClick={() => oeffnen('aufteilen')}>
          {d.aufgeteilt ? 'Neu aufteilen' : 'Aufteilen'}
        </button>
      )}
    </>
  ) : modus === 'umbuchung' || modus === 'erstattung' ? (
    abbrechen
  ) : modus === 'erstattung-rechenweg' ? (
    <button key="zurueck" type="button" className="knopf" onClick={() => setModus('ansehen')}>
      Zurück
    </button>
  ) : (
    <>
      {abbrechen}
      <button key="speichern" type="submit" form={formId} className="knopf knopf--haupt" disabled={beschaeftigt}>
        Speichern
      </button>
    </>
  );

  return (
    <Seitenpanel titel={d?.titel ?? 'Buchung'} onSchliessen={onSchliessen} fuss={fuss}>
      {ladefehler && (
        <div className="hinweis hinweis--fehler bu-meldung" role="alert">
          {ladefehler}
        </div>
      )}
      {d && (
        <>
          <div className="seitenpanel__gross">
            <span className={`kennzahl__wert zahl${d.betrag.cent > 0 ? ' bu-eingang' : ''}`}>{d.betrag.text}</span>
            <span className="tabellenzeile__unter">{d.unterzeile}</span>
          </div>

          <h3 className="abschnitt-titel">Originaltext</h3>
          <div className="bu-abschnitt">
            <div className="pfad">{d.originaltext}</div>
            <p className="bu-abschnitt__notiz">
              {d.herkunft} · {d.stufe_text}
            </p>
          </div>

          {modus === 'ansehen' && (
            <>
              <div className="angabe">
                <span className="angabe__name">Kategorie</span>
                <span className="angabe__wert">
                  <strong>
                    {d.kategorie.wert}{' '}
                    {d.von_der_ki && (
                      <span className="pille pille--info" data-von-der-ki>
                        von der KI
                      </span>
                    )}
                    {!d.von_der_ki && d.herkunft_marke && (
                      <span className="pille pille--neutral" data-herkunft-marke={d.herkunft_marke.art}>
                        Händlerwissen
                      </span>
                    )}
                  </strong>
                  <span className="angabe__notiz">
                    {d.kategorie.notiz}
                    {(d.von_der_ki || d.herkunft_marke) && ' · Stimmt nicht? „Ändern“ – auf Wunsch künftig immer so.'}
                  </span>
                </span>
                {/* „Stimmt so“ bestätigt eine Zuordnung der KI oder des Händlerwissens. */}
                {(d.bestaetigen_text ?? (d.vorschlag ? 'Übernehmen' : null)) && (
                  <button
                    type="button"
                    className="knopf knopf--klein bu-angabe-knopf"
                    data-zuordnung-bestaetigen
                    disabled={beschaeftigt}
                    onClick={() => void ausfuehren(() => aufrufen('buchung_vorschlag_bestaetigen', { id }))}
                  >
                    {d.bestaetigen_text ?? 'Übernehmen'}
                  </button>
                )}
                {!d.aufgeteilt && !d.kategorie_vom_kauf && (
                  <button
                    type="button"
                    className="knopf knopf--klein bu-angabe-knopf"
                    aria-label="Kategorie ändern"
                    onClick={() => oeffnen('kategorie')}
                  >
                    Ändern
                  </button>
                )}
              </div>

              {d.aufgeteilt && (
                <div className="angabe">
                  <span className="angabe__name">Aufgeteilt</span>
                  <span className="angabe__wert">
                    <strong>{d.teile_text}</strong>
                    <ul className="bu-teile">
                      {d.teile.map((t, i) => (
                        <li key={i}>
                          <span>
                            {t.kategorie} · {t.person}
                          </span>
                          <span className="zahl">{t.betrag.text}</span>
                        </li>
                      ))}
                    </ul>
                  </span>
                  <button
                    type="button"
                    className="knopf knopf--klein bu-angabe-knopf"
                    disabled={beschaeftigt}
                    onClick={() => void ausfuehren(() => aufrufen('buchung_aufteilung_aufheben', { id }))}
                  >
                    Aufheben
                  </button>
                </div>
              )}

              {(d.umbuchung || d.kandidaten.length > 0) && (
                <div className="angabe">
                  <span className="angabe__name">Umbuchung</span>
                  <span className="angabe__wert">
                    {d.umbuchung ? (
                      <>
                        <strong>{d.umbuchung.wert}</strong>
                        <span className="angabe__notiz">{d.umbuchung.notiz}</span>
                      </>
                    ) : (
                      <span className="angabe__notiz">
                        Nicht verbunden. Auf anderen eigenen Konten gibt es passende Gegenbeträge.
                      </span>
                    )}
                  </span>
                  {d.umbuchung && (
                    <button
                      type="button"
                      className="knopf knopf--klein bu-angabe-knopf"
                      disabled={beschaeftigt}
                      onClick={() => void ausfuehren(() => aufrufen('umbuchung_loesen', { id }))}
                    >
                      Lösen
                    </button>
                  )}
                  {!d.umbuchung && d.kandidaten.length > 0 && (
                    <button
                      type="button"
                      className="knopf knopf--klein bu-angabe-knopf"
                      onClick={() => oeffnen('umbuchung')}
                    >
                      Verbinden
                    </button>
                  )}
                </div>
              )}

              {d.erstattung && (
                <div className="angabe" data-angabe-erstattung>
                  <span className="angabe__name">Erstattung</span>
                  <span className="angabe__wert">
                    <strong>{d.erstattung.wert}</strong>
                    {d.erstattung.notiz && <span className="angabe__notiz">{d.erstattung.notiz}</span>}
                    {d.erstattung.hinweis && (
                      <span className="hinweis hinweis--info bu-erstattung__hinweis" role="note">
                        {d.erstattung.hinweis}
                      </span>
                    )}
                    {d.erstattung.rolle === 'ausgabe' && d.erstattung.zeilen.length > 0 && (
                      <ul className="bu-teile" data-erstattung-gutschriften>
                        {d.erstattung.zeilen.map((z) => (
                          <li key={z.gutschrift_id}>
                            <span>
                              {z.text} <span className="leise">· {z.herkunft}</span>
                            </span>
                            <span className="bu-erstattung__rechts">
                              <span className="zahl">{z.betrag.text}</span>
                              <button
                                type="button"
                                className="knopf knopf--klein"
                                disabled={beschaeftigt}
                                aria-label={`Lösen: ${z.text}`}
                                onClick={() => erstattungLoesen(z.gutschrift_id)}
                              >
                                Lösen
                              </button>
                            </span>
                          </li>
                        ))}
                      </ul>
                    )}
                    {d.erstattung.netto && (
                      <span className="bu-erstattung__netto">
                        {d.erstattung.netto.titel}{' '}
                        <button
                          type="button"
                          className="bu-summe-knopf zahl"
                          data-kennzahl={d.erstattung.netto.schluessel}
                          title="Wie gerechnet?"
                          aria-label={`${d.erstattung.netto.titel}: ${d.erstattung.netto.betrag.text} – Wie gerechnet?`}
                          onClick={() => setModus('erstattung-rechenweg')}
                        >
                          {d.erstattung.netto.betrag.text}
                        </button>
                      </span>
                    )}
                  </span>
                  {d.erstattung.rolle === 'gutschrift' && d.erstattung.verbunden && (
                    <button
                      type="button"
                      className="knopf knopf--klein bu-angabe-knopf"
                      disabled={beschaeftigt}
                      data-erstattung-loesen
                      onClick={() => erstattungLoesen(id)}
                    >
                      Lösen
                    </button>
                  )}
                  {d.erstattung.kandidaten.length > 0 && (
                    <button
                      type="button"
                      className="knopf knopf--klein bu-angabe-knopf"
                      data-erstattung-verbinden
                      onClick={() => oeffnen('erstattung')}
                    >
                      {d.erstattung.verbunden && d.erstattung.rolle === 'gutschrift' ? 'Teil wählen' : 'Verbinden'}
                    </button>
                  )}
                </div>
              )}

              <div className="angabe" data-angabe-schlagwoerter>
                <span className="angabe__name">Schlagwörter</span>
                <span className="angabe__wert">
                  {(d.schlagwoerter ?? []).length === 0 && !d.teile.some((t) => (t.schlagwoerter ?? []).length > 0) ? (
                    <span className="angabe__notiz">keine</span>
                  ) : (
                    <span className="bu-schlagwoerter bu-schlagwoerter--umbruch">
                      {(d.schlagwoerter ?? []).map((n) => (
                        <span key={n} className="bu-schlagwort bu-schlagwort--gross">
                          {n}
                        </span>
                      ))}
                      {d.teile.map((t, i) =>
                        (t.schlagwoerter ?? []).map((n) => (
                          <span key={`${i}-${n}`} className="bu-schlagwort bu-schlagwort--gross" title={`nur Teil ${i + 1}`}>
                            {n} <span className="leise">(Teil {i + 1})</span>
                          </span>
                        )),
                      )}
                    </span>
                  )}
                </span>
                <button
                  type="button"
                  className="knopf knopf--klein bu-angabe-knopf"
                  aria-label="Schlagwörter ändern"
                  onClick={() => oeffnen('schlagwoerter')}
                >
                  Ändern
                </button>
              </div>

              <div className="angabe">
                <span className="angabe__name">Notiz</span>
                <span className="angabe__wert">
                  {d.notiz ? <strong>{d.notiz}</strong> : <span className="angabe__notiz">keine</span>}
                </span>
                <button
                  type="button"
                  className="knopf knopf--klein bu-angabe-knopf"
                  aria-label="Notiz ändern"
                  onClick={() => oeffnen('notiz')}
                >
                  Ändern
                </button>
              </div>
              <Formularfehler text={fehler} />
            </>
          )}

          {modus === 'kategorie' && (
            <form id={formId} className="bu-formular" onSubmit={kategorieSpeichern} aria-label="Kategorie ändern">
              <label className="bu-filter__feld">
                Kategorie
                <select className="auswahl" value={kategorie} onChange={(e) => setKategorie(e.target.value)} autoFocus>
                  <option value="">ohne Kategorie</option>
                  {d.kategorien.map((k) => (
                    <option key={k.wert} value={k.wert}>
                      {k.text}
                    </option>
                  ))}
                </select>
              </label>
              {d.kuenftig_text && (
                <label className="bu-haken">
                  <input type="checkbox" checked={kuenftig} onChange={(e) => setKuenftig(e.target.checked)} />
                  <span>
                    {d.kuenftig_text}
                    <span className="angabe__notiz">Legt eine Regel an. Von Hand Zugeordnetes bleibt, wie es ist.</span>
                  </span>
                </label>
              )}
              <div>
                <button
                  type="button"
                  className="knopf knopf--klein knopf--text knopf--weiter"
                  onClick={() => springen({ seite: 'einstellungen', reiter: 'kategorien-und-regeln', id: null })}
                >
                  Regeln ansehen →
                </button>
              </div>
              <Formularfehler text={fehler} />
            </form>
          )}

          {modus === 'schlagwoerter' && (
            <form id={formId} className="bu-formular" onSubmit={schlagwoerterSpeichern} aria-label="Schlagwörter ändern">
              <p className="klein leise">
                Schlagwörter markieren zusammengehörige Buchungen quer zu den Kategorien, z. B. einen Urlaub oder ein Fest. Auswertungen zeigen
                sie unter „Ausgaben nach Schlagwort“.
              </p>
              <SchlagwortFeld
                titel={d.aufgeteilt ? 'Ganze Buchung (gilt für alle Teile)' : 'Schlagwörter'}
                werte={swGanz}
                onWerte={setSwGanz}
                alle={d.alle_schlagwoerter ?? []}
                autoFocus
              />
              <Vorschlaege
                namen={d.schlagwort_vorschlaege ?? []}
                vorhanden={swGanz}
                merkmal="data-sw-vorschlaege"
                titel="Wie bei früheren Buchungen dieser Gegenpartei:"
                onWahl={(n) => setSwGanz((alt) => [...alt, n])}
              />
              {d.aufgeteilt &&
                d.teile.map((t, i) => (
                  <SchlagwortFeld
                    key={i}
                    titel={`Nur Teil ${i + 1} · ${t.kategorie} · ${t.betrag.text}`}
                    werte={swTeile[i] ?? []}
                    onWerte={(w) => setSwTeile((alt) => alt.map((x, j) => (j === i ? w : x)))}
                    alle={d.alle_schlagwoerter ?? []}
                  />
                ))}
              <div className="bu-sw-ki">
                <button type="button" className="knopf knopf--klein" disabled={kiFragt} data-sw-ki onClick={kiFragen}>
                  {kiFragt ? 'Die KI überlegt …' : 'Vorschlag der KI'}
                </button>
                {kiVorschlag && (
                  <div className={`hinweis hinweis--${kiVorschlag.ton === 'achtung' ? 'achtung' : 'info'}`} role="status" data-sw-ki-antwort>
                    <p>{kiVorschlag.text}</p>
                    <Vorschlaege
                      namen={kiVorschlag.schlagwoerter}
                      vorhanden={swGanz}
                      merkmal="data-sw-ki-vorschlaege"
                      onWahl={(n) => setSwGanz((alt) => [...alt, n])}
                    />
                  </div>
                )}
              </div>
              <Formularfehler text={fehler} />
            </form>
          )}

          {modus === 'notiz' && (
            <form id={formId} className="bu-formular" onSubmit={notizSpeichern} aria-label="Notiz ändern">
              <label className="bu-filter__feld">
                Notiz
                <textarea className="eingabe" value={notiz} onChange={(e) => setNotiz(e.target.value)} autoFocus />
              </label>
              <Formularfehler text={fehler} />
            </form>
          )}

          {modus === 'aufteilen' && (
            <form id={formId} className="bu-formular" onSubmit={aufteilenSpeichern} aria-label="Aufteilen">
              <fieldset className="bu-art">
                <legend>Aufteilen nach</legend>
                <label className="bu-haken">
                  <input type="radio" name="bu-art" checked={art === 'betrag'} onChange={() => setArt('betrag')} />
                  Beträgen
                </label>
                <label className="bu-haken">
                  <input type="radio" name="bu-art" checked={art === 'prozent'} onChange={() => setArt('prozent')} />
                  Prozent
                </label>
              </fieldset>
              {teile.map((t, i) => (
                <div className="bu-teil" key={i}>
                  <label className="bu-filter__feld">
                    {art === 'betrag' ? `Teil ${i + 1} · Betrag` : `Teil ${i + 1} · Prozent`}
                    <input
                      className="eingabe zahl"
                      inputMode="decimal"
                      placeholder={art === 'betrag' ? '0,00' : '0'}
                      value={t.wert}
                      onChange={(e) => teilAendern(i, { wert: e.target.value })}
                    />
                  </label>
                  <label className="bu-filter__feld">
                    Kategorie
                    <select
                      className="auswahl"
                      value={t.kategorie}
                      onChange={(e) => teilAendern(i, { kategorie: e.target.value })}
                    >
                      <option value="">ohne Kategorie</option>
                      {d.kategorien.map((k) => (
                        <option key={k.wert} value={k.wert}>
                          {k.text}
                        </option>
                      ))}
                    </select>
                  </label>
                  <label className="bu-filter__feld">
                    Person
                    <select
                      className="auswahl"
                      value={t.person}
                      onChange={(e) => teilAendern(i, { person: e.target.value })}
                    >
                      {d.personen.map((p) => (
                        <option key={p.wert} value={p.wert}>
                          {p.text}
                        </option>
                      ))}
                    </select>
                  </label>
                </div>
              ))}
              <div className="reihe">
                <button
                  type="button"
                  className="knopf knopf--klein"
                  onClick={() => setTeile((alt) => [...alt, LEERER_TEIL])}
                >
                  + Weiterer Teil
                </button>
                {teile.length > 2 && (
                  <button
                    type="button"
                    className="knopf knopf--klein"
                    onClick={() => setTeile((alt) => alt.slice(0, -1))}
                  >
                    Letzten Teil entfernen
                  </button>
                )}
              </div>
              <p className="klein leise">
                {art === 'betrag'
                  ? 'Beträge ohne Vorzeichen eingeben. Zusammen müssen sie die Buchung centgenau ergeben.'
                  : 'Die Prozente müssen zusammen 100 ergeben. Rest-Cent verteilt das Programm.'}
              </p>
              <Formularfehler text={fehler} />
            </form>
          )}

          {modus === 'erstattung' && d.erstattung && (
            <div className="bu-formular" role="group" aria-label={d.erstattung.rolle === 'gutschrift' ? 'Kauf wählen' : 'Gutschrift wählen'}>
              <p className="klein leise">
                {d.erstattung.rolle === 'gutschrift'
                  ? d.erstattung.verbunden
                    ? 'In welchem Teil des Kaufs zählt die Gutschrift?'
                    : 'Zu welchem Kauf gehört die Gutschrift? Danach zählt sie in dessen Kategorie und nicht als Einnahme.'
                  : 'Welche Gutschrift gehört zu diesem Kauf? Sie zählt danach in seiner Kategorie, im Monat der Gutschrift.'}
              </p>
              <ErstattungAuswahl
                kandidaten={d.erstattung.kandidaten}
                suche={erstattungSuche}
                onSuche={setErstattungSuche}
                aus={beschaeftigt}
                onWahl={erstattungVerbinden}
              />
              <Formularfehler text={fehler} />
            </div>
          )}

          {modus === 'erstattung-rechenweg' && d.erstattung?.netto && (
            <div className="bu-formular" role="group" aria-label={d.erstattung.netto.titel}>
              <h3 className="abschnitt-titel">Wie gerechnet?</h3>
              <Rechenweg
                zeilen={d.erstattung.netto.rechenweg}
                ergebnisTitel={d.erstattung.netto.titel}
                ergebnis={d.erstattung.netto.betrag}
                schluessel={d.erstattung.netto.schluessel}
              />
            </div>
          )}

          {modus === 'umbuchung' && (
            <div className="bu-formular" role="group" aria-label="Gegenstück wählen">
              <p className="klein leise">
                Gegenstück auf einem anderen eigenen Konto wählen. Beide Seiten zählen danach nicht mehr als Einnahme
                oder Ausgabe.
              </p>
              {d.kandidaten.map((k) => (
                <button
                  key={k.id}
                  type="button"
                  className="bu-kandidat"
                  disabled={beschaeftigt}
                  onClick={() => void ausfuehren(() => aufrufen('umbuchung_verbinden', { id, gegenId: k.id }))}
                >
                  <span>{k.text}</span>
                  <span className="zahl fett">{k.betrag.text}</span>
                </button>
              ))}
              <Formularfehler text={fehler} />
            </div>
          )}
        </>
      )}
    </Seitenpanel>
  );
}

/** So viele Zeilen je Gruppe stehen höchstens in der Auswahl; mehr findet das Suchfeld. */
const ERSTATTUNG_ZEILEN = 12;

/**
 * Auswahl „Kauf wählen“: gleiche Gegenpartei zuerst, dann weitere Ausgaben. Bei vielen Ausgaben
 * grenzt ein Suchfeld die Zeilen ein (Name, Tag oder Betrag, wie sie in der Zeile stehen).
 */
function ErstattungAuswahl({
  kandidaten,
  suche,
  onSuche,
  aus,
  onWahl,
}: {
  kandidaten: ErstattungKandidat[];
  suche: string;
  onSuche: (text: string) => void;
  aus: boolean;
  onWahl: (k: ErstattungKandidat) => void;
}) {
  const wort = suche.trim().toLowerCase();
  const passt = (k: ErstattungKandidat) => wort === '' || `${k.text} ${k.betrag.text}`.toLowerCase().includes(wort);
  const gleiche = kandidaten.filter((k) => k.passend && passt(k));
  const weitere = kandidaten.filter((k) => !k.passend && passt(k));
  const beideGruppen = kandidaten.some((k) => k.passend) && kandidaten.some((k) => !k.passend);
  const gruppe = (titel: string | null, liste: ErstattungKandidat[]) =>
    liste.length > 0 && (
      <>
        {titel && <h4 className="bu-erstattung__gruppe">{titel}</h4>}
        {liste.slice(0, ERSTATTUNG_ZEILEN).map((k) => (
          <ErstattungKnopf key={`${k.ausgabe_id}-${k.gutschrift_id}-${k.teil_id ?? 0}`} k={k} aus={aus} onWahl={onWahl} />
        ))}
        {liste.length > ERSTATTUNG_ZEILEN && (
          <p className="klein leise bu-erstattung__mehr" data-erstattung-mehr>
            {liste.length - ERSTATTUNG_ZEILEN} weitere – mit dem Suchfeld eingrenzen.
          </p>
        )}
      </>
    );
  return (
    <>
      {kandidaten.length > ERSTATTUNG_ZEILEN && (
        <label className="bu-filter__feld">
          Suchen (Name, Tag oder Betrag)
          <input
            className="eingabe"
            type="search"
            value={suche}
            data-erstattung-suche
            onChange={(e) => onSuche(e.target.value)}
          />
        </label>
      )}
      {gruppe(beideGruppen ? 'Gleiche Gegenpartei' : null, gleiche)}
      {gruppe(kandidaten.some((k) => !k.passend) ? 'Weitere Ausgaben' : null, weitere)}
      {wort !== '' && gleiche.length + weitere.length === 0 && (
        <p className="klein leise" role="status">
          Nichts gefunden für „{suche.trim()}“.
        </p>
      )}
    </>
  );
}

/** Ein Kauf (bzw. eine Gutschrift) zum Verbinden – ein Klick verbindet. */
function ErstattungKnopf({ k, aus, onWahl }: { k: ErstattungKandidat; aus: boolean; onWahl: (k: ErstattungKandidat) => void }) {
  return (
    <button type="button" className="bu-kandidat" disabled={aus} data-erstattung-kandidat onClick={() => onWahl(k)}>
      <span>{k.text}</span>
      <span className="zahl fett">{k.betrag.text}</span>
    </button>
  );
}

function Formularfehler({ text }: { text: string | null }) {
  if (!text) return null;
  return (
    <div className="hinweis hinweis--fehler" role="alert">
      {text}
    </div>
  );
}
