// T2 · Reiter „Maßnahmen“: mehrere Maßnahmen gemeinsam über die Vorschau aller Konten rechnen und die
// Wirkung umgesetzter Maßnahmen messen. Gerechnet wird nur im Kern (kern::vertraege::massnahmen);
// das Programm überweist, kündigt und ändert dabei nichts.
import { useCallback, useId, useState, type FormEvent } from 'react';
import { useAnsicht } from '../ansicht';
import { aufrufen, fehlertext, imProgramm } from '../api';
import { Abschnitt } from '../teile/Abschnitt';
import { Hilfe } from '../teile/Hilfe';
import { Kennzahl as KennzahlKachel } from '../teile/Kennzahl';
import { Seitenpanel } from '../teile/Seitenpanel';
import type { Kennzahl } from '../vertrag';
import type {
  MassnahmeEingabe,
  MassnahmeFeld,
  MassnahmeMoeglich,
  MassnahmenAnsicht,
  MassnahmenErgebnis,
  Ton,
  UmgesetztEingabe,
  WirkungArt,
} from '../vertrag/vertraege';
import { ZahlKnopf } from './Vergleichen';
import { Feld, Meldung, Pille, ausfuehren, type Rueckmeldung } from './teile';
import { DatumFeld } from '../teile/DatumFeld';

const FELD_TITEL: Record<MassnahmeFeld, { titel: string; platz: string }> = {
  betrag: { titel: 'Betrag in €', platz: '0,00' },
  datum: { titel: 'Zahlung am', platz: 'TT.MM.JJJJ' },
  zins: { titel: 'Neuer Sollzins in %', platz: 'z. B. 3,82' },
  kosten: { titel: 'Wechselkosten in €', platz: 'leer = keine' },
};

/** Zustand der Vorschau („Was wäre wenn“) → Farbe des Etiketts. */
const TON: Record<string, Ton> = { engpass: 'wichtig', achtung: 'achtung', gut: 'gut', neutral: 'neutral' };

function UmgesetztFormular({
  ansicht,
  start,
  onSchliessen,
}: {
  ansicht: MassnahmenAnsicht;
  start: UmgesetztEingabe;
  onSchliessen: () => void;
}) {
  const [e, setE] = useState(start);
  const kredit = e.art !== 'wechsel';
  const [meldung, setMeldung] = useState<Rueckmeldung | null>(null);
  const formId = useId();
  const setze = (teil: Partial<UmgesetztEingabe>) => setE({ ...e, ...teil });
  const speichern = (ereignis: FormEvent) => {
    ereignis.preventDefault();
    ausfuehren('massnahme_umgesetzt_speichern', { massnahme: e }, setMeldung, () => {
      if (imProgramm) onSchliessen();
    });
  };
  const feld = (
    name: Exclude<keyof UmgesetztEingabe, 'id' | 'vertrag_id' | 'folge_vertrag_id' | 'art'>,
    titel: string,
    platz = '',
    hilfe?: string,
    zahl = false,
    pflicht = false,
  ) => (
    <Feld titel={titel} hilfe={hilfe}>
      {(id) =>
        platz === 'TT.MM.JJJJ' ? (
          <DatumFeld id={id} wert={e[name]} required={pflicht} onWert={(wert) => setze({ [name]: wert })} />
        ) : (
          <input
            id={id}
            className={zahl ? 'eingabe zahl' : 'eingabe'}
            inputMode={zahl ? 'decimal' : undefined}
            value={e[name]}
            placeholder={platz}
            required={pflicht}
            onChange={(x) => setze({ [name]: x.target.value })}
          />
        )
      }
    </Feld>
  );
  return (
    <Seitenpanel
      titel={e.id === null ? 'Umgesetzte Maßnahme' : 'Maßnahme bearbeiten'}
      onSchliessen={onSchliessen}
      fuss={
        <>
          {e.id !== null && (
            <button
              type="button"
              className="knopf vt-fuss-links"
              onClick={() =>
                e.id !== null &&
                ausfuehren('massnahme_umgesetzt_loeschen', { id: e.id }, setMeldung, () => {
                  if (imProgramm) onSchliessen();
                })
              }
            >
              Löschen
            </button>
          )}
          <button type="button" className="knopf" onClick={onSchliessen}>
            Abbrechen
          </button>
          <button type="submit" form={formId} className="knopf knopf--haupt">
            Speichern
          </button>
        </>
      }
    >
      <form id={formId} className="vt-formular" onSubmit={speichern} data-umgesetzt-formular>
        <Meldung meldung={meldung} />
        {feld('name', 'Was wurde umgesetzt', 'z. B. Stromtarif gewechselt', undefined, false, true)}
        {/* U4: auch Sondertilgung, Ablösen und Umschulden – gemessen am Tilgungsplan. */}
        <Feld titel="Art der Maßnahme">
          {(id) => (
            <select
              id={id}
              className="auswahl"
              value={e.art}
              onChange={(x) => {
                const art = x.target.value as WirkungArt;
                // Ein Kredit lässt sich nur für Kreditmaßnahmen wählen und umgekehrt.
                const liste = art === 'wechsel' ? ansicht.vertraege : ansicht.kredite;
                setze({ art, vertrag_id: liste.some((v) => v.id === e.vertrag_id) ? e.vertrag_id : null });
              }}
            >
              {ansicht.arten.map((a) => (
                <option key={a.wert} value={a.wert}>
                  {a.text}
                </option>
              ))}
            </select>
          )}
        </Feld>
        <Feld
          titel={kredit ? 'Kredit' : 'Gemessen an den Abbuchungen von'}
          hilfe={
            kredit
              ? 'Grundlage ist sein Tilgungsplan, wie er jetzt eingetragen ist. Das Programm hält ihn beim Speichern fest.'
              : 'Nach einem Wechsel: der neue Vertrag.'
          }
        >
          {(id) => (
            <select
              id={id}
              className="auswahl"
              required
              value={e.vertrag_id ?? ''}
              onChange={(x) => setze({ vertrag_id: x.target.value === '' ? null : Number(x.target.value) })}
            >
              <option value="">bitte wählen</option>
              {(kredit ? ansicht.kredite : ansicht.vertraege).map((v) => (
                <option key={v.id} value={v.id}>
                  {v.name}
                </option>
              ))}
            </select>
          )}
        </Feld>
        {feld(
          'umgesetzt_am',
          'Umgesetzt am',
          'TT.MM.JJJJ',
          kredit ? 'Die Maßnahme wirkt mit der ersten Rate an oder nach diesem Tag.' : 'Abbuchungen ab diesem Tag zählen.',
          false,
          true,
        )}
        {e.art === 'sondertilgung' && feld('sondertilgung', 'Sondertilgung in €', '0,00', undefined, true, true)}
        {e.art === 'umschulden' && (
          <div className="vt-formular__paar">
            {feld('zins', 'Neuer Sollzins in %', 'z. B. 3,82', undefined, true, true)}
            <Feld titel="Neuer Kredit" hilfe="Falls angelegt: Seine Abbuchungen zählen mit.">
              {(id) => (
                <select
                  id={id}
                  className="auswahl"
                  value={e.folge_vertrag_id ?? ''}
                  onChange={(x) => setze({ folge_vertrag_id: x.target.value === '' ? null : Number(x.target.value) })}
                >
                  <option value="">nicht angelegt</option>
                  {ansicht.kredite
                    .filter((v) => v.id !== e.vertrag_id)
                    .map((v) => (
                      <option key={v.id} value={v.id}>
                        {v.name}
                      </option>
                    ))}
                </select>
              )}
            </Feld>
          </div>
        )}
        {!kredit && (
          <div className="vt-formular__paar">
            {feld('vorher', 'Zahlung vorher in €', '0,00', 'je Abbuchung', true, true)}
            {feld('geplant', 'Geplant danach in €', '0,00', 'je Abbuchung', true, true)}
          </div>
        )}
        <div className="vt-formular__paar">
          {feld('wechselkosten_geplant', 'Wechselkosten geplant in €', 'leer = keine', undefined, true)}
          {feld('wechselkosten_ist', 'Wechselkosten tatsächlich in €', 'leer = unbekannt', undefined, true)}
        </div>
        {feld('notiz', 'Notiz')}
        <span className="vt-hilfe">
          {kredit
            ? 'Festgehalten wird der Tilgungsplan vorher und nachher: welche Raten wegfallen, wie viel kürzer der Kredit läuft und wie viel Zinsen er spart. Realisiert ist eine Rate erst, wenn sie laut Kontoauszug wirklich ausbleibt. Am Vertrag und am Plan ändert das nichts.'
            : 'Festgehalten wird nur, was geplant war. Am Vertrag und am Plan ändert das nichts; die realisierte Ersparnis rechnet das Programm aus den gebuchten Abbuchungen.'}
        </span>
      </form>
    </Seitenpanel>
  );
}

function Ergebnis({ e, onRechenweg }: { e: MassnahmenErgebnis; onRechenweg: (k: Kennzahl) => void }) {
  const betroffen = e.wirkung.wirkung.filter((w) => w.konto_id === null || w.geaendert);
  return (
    <div data-massnahmen-ergebnis>
      <section className="kennzahlen vt-kennzahlen vt-kennzahlen--innen" aria-label="Ergebnis der gemeinsamen Rechnung">
        <KennzahlKachel
          titel={`Niedrigster Stand · ${e.tiefster_konto}`}
          wert={e.tiefster.betrag}
          schluessel={e.tiefster.schluessel}
          untertitel={`${e.tiefster.untertitel ?? ''} · mit Sicherheit gerechnet`}
          onRechenweg={() => onRechenweg(e.tiefster)}
        />
        <KennzahlKachel
          titel="Ersparnis zusammen"
          wert={e.ersparnis.betrag}
          schluessel={e.ersparnis.schluessel}
          untertitel={e.ersparnis.untertitel}
          onRechenweg={() => onRechenweg(e.ersparnis)}
        />
      </section>
      <p className={`vt-satz vt-satz--${e.wirkung.zustand === 'engpass' ? 'wichtig' : 'neutral'}`} data-tiefster-satz>
        <Pille pille={{ text: e.wirkung.bewertung, ton: TON[e.wirkung.zustand] ?? 'neutral' }} />{' '}
        <Pille pille={{ text: 'simuliert', ton: 'info' }} /> {e.tiefster_satz}
      </p>
      <div className="schiebekasten">
        <table className="vt-tabelle">
          <thead>
            <tr>
              <th scope="col">Maßnahme</th>
              <th scope="col" className="rechts">
                Ersparnis
              </th>
              <th scope="col">Bewertung</th>
            </tr>
          </thead>
          <tbody>
            {e.massnahmen.map((m) => (
              <tr key={m.kennung} data-gerechnet={m.kennung}>
                <td>
                  <span className="vt-tabelle__stark">{m.titel}</span>
                  <span className="vt-buchung">{m.satz}</span>
                </td>
                <td className="rechts">
                  <ZahlKnopf kennzahl={m.ersparnis} onRechenweg={onRechenweg} />
                </td>
                <td>
                  <Pille pille={m.bewertung} />
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      <div className="schiebekasten">
        <table className="vt-tabelle" data-wirkung-konten>
          <thead>
            <tr>
              <th scope="col">Konto</th>
              <th scope="col" className="rechts">
                Niedrigster Stand bisher
              </th>
              <th scope="col" className="rechts">
                mit den Maßnahmen
              </th>
              <th scope="col" className="rechts">
                Frei bis zum Eingang bisher
              </th>
              <th scope="col" className="rechts">
                mit den Maßnahmen
              </th>
            </tr>
          </thead>
          <tbody>
            {betroffen.map((w) => (
              <tr key={w.konto_id ?? 'gesamt'}>
                <td>
                  <span className="vt-tabelle__stark">{w.name}</span>
                  {w.engpass_nachher && <span className="vt-buchung">{w.engpass_nachher}</span>}
                </td>
                <td className="rechts">
                  <span className="zahl" data-kennzahl={w.niedrigster_vorher.schluessel}>
                    {w.niedrigster_vorher.betrag.text}
                  </span>
                  <span className="vt-buchung">{w.niedrigster_vorher.untertitel}</span>
                </td>
                <td className="rechts">
                  <ZahlKnopf kennzahl={w.niedrigster_nachher} onRechenweg={onRechenweg} />
                  <span className="vt-buchung">{w.niedrigster_nachher.untertitel}</span>
                </td>
                <td className="rechts">
                  <span className="zahl" data-kennzahl={w.frei_vorher.schluessel}>
                    {w.frei_vorher.betrag.text}
                  </span>
                </td>
                <td className="rechts">
                  <ZahlKnopf kennzahl={w.frei_nachher} onRechenweg={onRechenweg} />
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      <ul className="vt-saetze">
        {e.wirkung.saetze.map((satz) => (
          <li key={satz}>{satz}</li>
        ))}
      </ul>
    </div>
  );
}

function Gemeinsam({ ansicht, onRechenweg }: { ansicht: MassnahmenAnsicht; onRechenweg: (k: Kennzahl) => void }) {
  const [gewaehlt, setGewaehlt] = useState<Record<string, MassnahmeEingabe>>({});
  const [ergebnis, setErgebnis] = useState<MassnahmenErgebnis | null>(null);
  const [fehler, setFehler] = useState<string | null>(null);
  const anzahl = Object.keys(gewaehlt).length;

  const waehlen = (m: MassnahmeMoeglich, an: boolean) => {
    const neu = { ...gewaehlt };
    if (an) neu[m.kennung] = m.eingabe;
    else delete neu[m.kennung];
    setGewaehlt(neu);
    setErgebnis(null);
    setFehler(null);
  };
  const aendern = (kennung: string, teil: Partial<MassnahmeEingabe>) => {
    const alt = gewaehlt[kennung];
    if (!alt) return;
    setGewaehlt({ ...gewaehlt, [kennung]: { ...alt, ...teil } });
    setErgebnis(null);
  };
  const rechnen = (ereignis: FormEvent) => {
    ereignis.preventDefault();
    setFehler(null);
    aufrufen('massnahmen_rechnen', { massnahmen: Object.values(gewaehlt) })
      .then(setErgebnis)
      .catch((grund: unknown) => {
        setErgebnis(null);
        setFehler(fehlertext(grund));
      });
  };

  return (
    <Abschnitt
      titel="Maßnahmen zusammen rechnen"
      merken="massnahmen.gemeinsam"
      offen
      aktionen={
        <Hilfe titel="Maßnahmen zusammen rechnen">
          Gerechnet wird über die Vorschau aller Konten – mit dem niedrigsten Stand und seinem Tag. Sich ausschließende
          Varianten desselben Kredits sind nur einzeln wählbar.
        </Hilfe>
      }
      kurz={`${ansicht.moeglich.length} mögliche Maßnahmen`}
      merkmale={{ 'aria-label': 'Maßnahmen gemeinsam rechnen', 'data-massnahmen': '' }}
    >
      {ansicht.moeglich.length === 0 ? (
        <p className="karte__leer">{ansicht.leer_moeglich}</p>
      ) : (
        <form onSubmit={rechnen}>
          <ul className="vt-wahl">
            {ansicht.moeglich.map((m) => {
              const an = m.kennung in gewaehlt;
              // Sich ausschließende Varianten: Ist eine der Gruppe gewählt, sind die anderen gesperrt.
              const gesperrt =
                !an && ansicht.moeglich.some((x) => x.gruppe === m.gruppe && x.kennung !== m.kennung && x.kennung in gewaehlt);
              const e = gewaehlt[m.kennung];
              return (
                <li key={m.kennung} className="vt-wahl__zeile" data-massnahme={m.kennung} data-gruppe={m.gruppe}>
                  <label className="vt-wahl__kopf">
                    <input type="checkbox" checked={an} disabled={gesperrt} onChange={(x) => waehlen(m, x.target.checked)} />
                    <span>
                      <span className="vt-tabelle__stark">{m.titel}</span>
                      <span className="vt-buchung">{m.unter}</span>
                      {m.ausschluss && (
                        <span className={`vt-buchung${gesperrt ? ' vt-wahl__gesperrt' : ''}`}>
                          {gesperrt ? 'Gesperrt: ' : ''}
                          {m.ausschluss}
                        </span>
                      )}
                    </span>
                  </label>
                  {an && e && (
                    <div className="vt-eingabezeile vt-wahl__felder">
                      {m.felder.map((f) => (
                        <Feld key={f} titel={FELD_TITEL[f].titel}>
                          {(id) =>
                            f === 'datum' ? (
                              <DatumFeld id={id} wert={e[f]} onWert={(wert) => aendern(m.kennung, { [f]: wert })} />
                            ) : (
                              <input
                                id={id}
                                className="eingabe zahl"
                                inputMode="decimal"
                                placeholder={
                                  f === 'kosten' && m.gruppe.startsWith('kredit') ? 'leer = Obergrenze' : FELD_TITEL[f].platz
                                }
                                value={e[f]}
                                onChange={(x) => aendern(m.kennung, { [f]: x.target.value })}
                              />
                            )
                          }
                        </Feld>
                      ))}
                    </div>
                  )}
                </li>
              );
            })}
          </ul>
          {ansicht.im_plan.length > 0 && (
            <ul className="vt-saetze">
              {ansicht.im_plan.map((satz) => (
                <li key={satz}>{satz}</li>
              ))}
            </ul>
          )}
          <div className="vt-karte__fuss">
            <button type="submit" className="knopf knopf--haupt" disabled={anzahl === 0}>
              Gemeinsam rechnen
            </button>
            <span>{anzahl === 0 ? 'Bitte mindestens eine Maßnahme wählen.' : `${anzahl} gewählt. ${ansicht.hinweis}`}</span>
          </div>
        </form>
      )}
      {fehler && (
        <div className="karte__inhalt">
          <div className="hinweis hinweis--fehler" role="alert">
            {fehler}
          </div>
        </div>
      )}
      {ergebnis && <Ergebnis e={ergebnis} onRechenweg={onRechenweg} />}
    </Abschnitt>
  );
}

export function Massnahmen({ onRechenweg }: { onRechenweg: (k: Kennzahl) => void }) {
  const { daten, fehler } = useAnsicht('massnahmen_ansicht');
  const [formular, setFormular] = useState<UmgesetztEingabe | null>(null);
  const schliessen = useCallback(() => setFormular(null), []);

  if (!daten) {
    return fehler ? (
      <div className="hinweis hinweis--fehler" role="alert">
        {fehler}
      </div>
    ) : null;
  }

  const zahl = (k: Kennzahl | null) => (k ? <ZahlKnopf kennzahl={k} onRechenweg={onRechenweg} /> : 'noch zu früh');

  return (
    <div className="vt-stapel">
      <Gemeinsam ansicht={daten} onRechenweg={onRechenweg} />

      <Abschnitt
        titel="Wirkung messen"
        merken="massnahmen.wirkung"
        offen

        kurz={daten.umgesetzt.length === 1 ? '1 umgesetzte Maßnahme' : `${daten.umgesetzt.length} umgesetzte Maßnahmen`}
        aktionen={
          <>
            <Hilfe titel="Wirkung messen">
              Was war geplant, was haben die Abbuchungen seitdem wirklich gebracht – und wie weit lag die Prognose daneben?
            </Hilfe>
            <button type="button" className="knopf knopf--klein" onClick={() => setFormular(daten.neu_umgesetzt)}>
              Umgesetzte Maßnahme festhalten
            </button>
          </>
        }
        merkmale={{ 'aria-label': 'Wirkung umgesetzter Maßnahmen', 'data-wirkung': '' }}
      >
        <div className="schiebekasten">
        {daten.umgesetzt.length === 0 ? (
          <p className="karte__leer">{daten.leer_umgesetzt}</p>
        ) : (
          <table className="vt-tabelle">
            <thead>
              <tr>
                <th scope="col">Umgesetzt</th>
                <th scope="col" className="rechts">
                  Geplant
                </th>
                <th scope="col" className="rechts">
                  Geplant bis heute
                </th>
                <th scope="col" className="rechts">
                  Realisiert bis heute
                </th>
                <th scope="col" className="rechts">
                  Prognosefehler
                </th>
                <th scope="col">Stand</th>
                <th scope="col" />
              </tr>
            </thead>
            <tbody>
              {daten.umgesetzt.map((w) => (
                <tr key={w.id} data-wirkung-zeile={w.id}>
                  <td>
                    <span className="vt-tabelle__stark">{w.name}</span>
                    <span className="vt-buchung">{w.unter}</span>
                    {w.tilgung && (
                      <span className="vt-buchung" data-tilgung-laufzeit>
                        {w.tilgung.laufzeit} Wegfallende Raten:{' '}
                        <ZahlKnopf kennzahl={w.tilgung.raten} onRechenweg={onRechenweg} />
                      </span>
                    )}
                    <span className="vt-buchung">{w.satz}</span>
                  </td>
                  <td className="rechts">
                    {zahl(w.geplant_im_jahr)}
                    <span className="vt-buchung">{w.geplant_text}</span>
                  </td>
                  <td className="rechts">{w.geplant ? zahl(w.geplant) : '–'}</td>
                  <td className="rechts">{zahl(w.realisiert)}</td>
                  <td className="rechts">{zahl(w.prognosefehler)}</td>
                  <td>
                    <Pille pille={w.status} />
                  </td>
                  <td className="rechts">
                    <button type="button" className="knopf knopf--klein" onClick={() => setFormular(w.eingabe)}>
                      Bearbeiten<span className="nur-vorlesen"> {w.name}</span>
                    </button>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
        </div>
      </Abschnitt>

      {formular && (
        <UmgesetztFormular key={formular.id ?? 'neu'} ansicht={daten} start={formular} onSchliessen={schliessen} />
      )}
    </div>
  );
}
