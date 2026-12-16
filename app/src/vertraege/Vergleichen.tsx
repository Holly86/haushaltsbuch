// T2 · Reiter „Vergleichen“: Versicherungen neben ihren Angeboten, eigene Kredite neben dem Markt.
// Alle Zahlen und Sätze kommen fertig aus dem Kern (kern::vertraege::vergleich). Hier wird nichts
// gerechnet und nichts geschätzt: Fehlt ein Beitrag, steht „Angebot erforderlich“ da.
import { useCallback, useId, useState, type FormEvent, type ReactNode } from 'react';
import { datenGeaendert, useAnsicht } from '../ansicht';
import { aufrufen, fehlertext, imProgramm } from '../api';
import { Abschnitt } from '../teile/Abschnitt';
import { Hilfe } from '../teile/Hilfe';
import { Seitenpanel } from '../teile/Seitenpanel';
import type { Kennzahl } from '../vertrag';
import type {
  BundesbankBericht,
  DurchschnittVergleich,
  MarktEingabe,
  VergleichAnsicht,
  VergleichSpalte,
  VersicherungAngabenEingabe,
  VersicherungVergleich,
} from '../vertrag/vertraege';
import { MarktFormular } from './MarktFormular';
import { Feld, Meldung, Pille, ausfuehren, type Rueckmeldung } from './teile';

type Panel = { art: 'markt'; eingabe: MarktEingabe } | { art: 'angaben'; eingabe: VersicherungAngabenEingabe; name: string };

/** Eine Kennzahl als Knopf: Ein Klick zeigt den Rechenweg. */
export function ZahlKnopf({ kennzahl, onRechenweg }: { kennzahl: Kennzahl; onRechenweg: (k: Kennzahl) => void }) {
  return (
    <button type="button" className="vt-wertknopf zahl" title="Wie gerechnet?" onClick={() => onRechenweg(kennzahl)}>
      <span data-kennzahl={kennzahl.schluessel}>{kennzahl.betrag.text}</span>
      <span className="nur-vorlesen"> – wie gerechnet?</span>
    </button>
  );
}

function AngabenFormular({
  start,
  name,
  onSchliessen,
}: {
  start: VersicherungAngabenEingabe;
  name: string;
  onSchliessen: () => void;
}) {
  const [e, setE] = useState(start);
  const [meldung, setMeldung] = useState<Rueckmeldung | null>(null);
  const formId = useId();
  const speichern = (ereignis: FormEvent) => {
    ereignis.preventDefault();
    ausfuehren('versicherung_angaben_speichern', { angaben: e }, setMeldung, () => {
      if (imProgramm) onSchliessen();
    });
  };
  return (
    <Seitenpanel
      titel={`${name}: Leistung`}
      onSchliessen={onSchliessen}
      fuss={
        <>
          
          <button type="button" className="knopf" onClick={onSchliessen}>
            Abbrechen
          </button>
          <button type="submit" form={formId} className="knopf knopf--haupt">
            Speichern
          </button>
        </>
      }
    >
      <form id={formId} className="vt-formular" onSubmit={speichern}>
        <Meldung meldung={meldung} />
        <Feld titel="Leistung" hilfe="Was versichert ist, in Stichworten aus dem Versicherungsschein.">
          {(id) => (
            <textarea
              id={id}
              className="eingabe"
              rows={3}
              value={e.leistung}
              onChange={(x) => setE({ ...e, leistung: x.target.value })}
            />
          )}
        </Feld>
        <Feld titel="Selbstbehalt in €" hilfe="Leer = nicht angegeben; 0,00 = kein Selbstbehalt.">
          {(id) => (
            <input
              id={id}
              className="eingabe zahl"
              inputMode="decimal"
              value={e.selbstbehalt}
              onChange={(x) => setE({ ...e, selbstbehalt: x.target.value })}
            />
          )}
        </Feld>
        <Feld titel="Ausschlüsse" hilfe="Was nicht versichert ist.">
          {(id) => (
            <textarea
              id={id}
              className="eingabe"
              rows={3}
              value={e.ausschluesse}
              onChange={(x) => setE({ ...e, ausschluesse: x.target.value })}
            />
          )}
        </Feld>
        <span className="vt-hilfe">Beitrag, Zahlweise und Kündigungsfrist stehen am Vertrag selbst (Reiter „Verträge“).</span>
      </form>
    </Seitenpanel>
  );
}

function Versicherung({
  v,
  onRechenweg,
  onPanel,
  melden,
}: {
  v: VersicherungVergleich;
  onRechenweg: (k: Kennzahl) => void;
  onPanel: (panel: Panel) => void;
  melden: (m: Rueckmeldung | null) => void;
}) {
  const zeile = (titel: string, inhalt: (s: VergleichSpalte) => ReactNode, stark = false) => (
    <tr>
      <th scope="row">{titel}</th>
      {v.spalten.map((s, nummer) => (
        <td key={nummer} className={`${s.im_vergleich ? '' : 'vt-vergleich__veraltet'}${stark ? ' vt-tabelle__stark' : ''}`}>
          {inhalt(s)}
        </td>
      ))}
    </tr>
  );
  return (
    <Abschnitt
      titel={v.name}
      merken={`vergleich.${v.vertrag_id}`}
      offen={v.spalten.some((s) => s.ersparnis !== null)}
      status={<span className="vt-unter">{v.unter}</span>}
      kurz={<span data-vergleich-satz>{v.satz}</span>}
      aktionen={
        <>
          <button
            type="button"
            className="knopf knopf--klein"
            onClick={() => onPanel({ art: 'angaben', eingabe: v.angaben, name: v.name })}
          >
            Leistung bearbeiten
          </button>
          <button type="button" className="knopf knopf--klein" onClick={() => onPanel({ art: 'markt', eingabe: v.neu })}>
            Angebot eintragen
          </button>
        </>
      }
      merkmale={{ 'aria-label': `Vergleich ${v.name}`, 'data-vergleich': String(v.vertrag_id) }}
    >
      <div className="schiebekasten">
        <table className="vt-tabelle vt-vergleich">
          <thead>
            <tr>
              <td />
              {v.spalten.map((s, nummer) => (
                <th key={nummer} scope="col" data-spalte={s.art}>
                  <span className="vt-vergleich__titel">{s.titel}</span>
                  <Pille pille={s.status} />
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {zeile('Beitrag im Jahr', (s) => (s.im_jahr ? <ZahlKnopf kennzahl={s.im_jahr} onRechenweg={onRechenweg} /> : 'Angebot erforderlich'))}
            {zeile('Beitrag', (s) => s.beitrag)}
            {zeile('Leistung', (s) => s.leistung)}
            {zeile('Selbstbehalt', (s) => s.selbstbehalt)}
            {zeile('Ausschlüsse', (s) => s.ausschluesse)}
            {zeile('Kündigungsfrist', (s) => s.kuendigungsfrist)}
            {zeile('Beleg', (s) => (
              <>
                {s.beleg}
                {s.quelle_adresse && <span className="vt-buchung vt-adresse">{s.quelle_adresse}</span>}
              </>
            ))}
            {zeile('Ersparnis im ersten Jahr', (s) =>
              s.ersparnis ? (
                <ZahlKnopf kennzahl={s.ersparnis} onRechenweg={onRechenweg} />
              ) : s.art === 'eigen' ? (
                '–'
              ) : (
                <span className="vt-unter">{s.ersparnis_text}</span>
              ),
            )}
            <tr>
              <td />
              {v.spalten.map((s, nummer) => (
                <td key={nummer}>
                  {s.eingabe && s.kondition_id !== null && (
                    <span className="vt-vergleich__knoepfe">
                      {s.bestaetigbar && (
                        <label className="vt-formular__haken">
                          <input
                            type="checkbox"
                            checked={s.vergleichbar}
                            onChange={(x) =>
                              s.kondition_id !== null &&
                              ausfuehren(
                                'markt_vergleichbar_setzen',
                                { id: s.kondition_id, vergleichbar: x.target.checked },
                                melden,
                              )
                            }
                          />
                          Leistung vergleichbar
                        </label>
                      )}
                      <button
                        type="button"
                        className="knopf knopf--klein"
                        onClick={() => s.eingabe && onPanel({ art: 'markt', eingabe: s.eingabe })}
                      >
                        Bearbeiten<span className="nur-vorlesen"> {s.titel}</span>
                      </button>
                    </span>
                  )}
                </td>
              ))}
            </tr>
          </tbody>
        </table>
      </div>
      <p className="vt-satz vt-satz--neutral" data-vergleich-satz>
        {v.satz}
      </p>
    </Abschnitt>
  );
}

/** Schritt 9 · K: ein eigener Kredit neben dem Durchschnitt der Bundesbank. */
function ZinsZeile({
  v,
  onRechenweg,
  melden,
}: {
  v: DurchschnittVergleich;
  onRechenweg: (k: Kennzahl) => void;
  melden: (m: Rueckmeldung | null) => void;
}) {
  const artId = useId();
  return (
    <Abschnitt
      titel={`${v.name}: Ihr Zins und der Durchschnitt`}
      merken={`vergleich.durchschnitt.${v.vertrag_id}`}
      offen
      kurz={<span className={`vt-satz--${v.ton}`}>{v.satz}</span>}
      merkmale={{ 'aria-label': `${v.name}: Ihr Zins und der Durchschnitt`, 'data-durchschnitt': String(v.vertrag_id) }}
    >
      <dl className="vt-zinsvergleich">
        <dt>Ihr Zins</dt>
        <dd>
          {v.eigener_zins}
          <span className="vt-unter vt-zinsvergleich__unter">{v.bindung}</span>
        </dd>
        <dt>Durchschnitt</dt>
        <dd>{v.durchschnitt ?? '–'}</dd>
        {v.unterschied && (
          <>
            <dt>Unterschied</dt>
            <dd data-unterschied>{v.unterschied}</dd>
          </>
        )}
        {v.wirkung && (
          <>
            <dt>Unterschied bis zum Ende</dt>
            <dd>
              <ZahlKnopf kennzahl={v.wirkung} onRechenweg={onRechenweg} />
              <span className="vt-unter vt-zinsvergleich__unter">
                Zinsen mit Ihrem Zins minus Zinsen zum Durchschnitt, gleiche Rate (Klick zeigt die Rechnung)
              </span>
            </dd>
          </>
        )}
        <dt>
          <label htmlFor={artId}>Art des Kredits</label>
        </dt>
        <dd>
          <select
            id={artId}
            className="eingabe vt-zinsvergleich__art"
            value={v.kreditart}
            onChange={(x) =>
              ausfuehren(
                'vertrag_kreditart_setzen',
                { vertragId: v.vertrag_id, art: x.target.value },
                melden,
                undefined,
                'Art des Kredits gespeichert.',
              )
            }
          >
            {v.kreditarten.map((a) => (
              <option key={a.wert} value={a.wert}>
                {a.text}
              </option>
            ))}
          </select>
        </dd>
      </dl>
      <p className={`vt-satz vt-satz--${v.ton}`} data-durchschnitt-satz>
        {v.satz}
      </p>
    </Abschnitt>
  );
}

/** Schritt 9 · K: Durchschnittszinsen der Bundesbank abrufen und je eigenem Kredit vergleichen. */
function Durchschnitt({
  ansicht,
  onRechenweg,
  melden,
}: {
  ansicht: VergleichAnsicht;
  onRechenweg: (k: Kennzahl) => void;
  melden: (m: Rueckmeldung | null) => void;
}) {
  const [bericht, setBericht] = useState<BundesbankBericht | null>(null);
  const [laeuft, setLaeuft] = useState(false);
  const bb = ansicht.bundesbank;
  const abrufen = () => {
    setLaeuft(true);
    melden(null);
    aufrufen('markt_bundesbank_abrufen')
      .then((b) => {
        // Der Bericht steht im Abschnitt (mit den Reihen, die nicht klappten) – keine zweite Meldung.
        setBericht(b);
        datenGeaendert();
      })
      .catch((grund: unknown) => melden({ art: 'fehler', text: fehlertext(grund) }))
      .finally(() => setLaeuft(false));
  };
  return (
    <section className="vt-durchschnitt" aria-label="Ihr Zins und der Durchschnitt" data-bundesbank>
      <div className="vt-kopfzeile vt-kopfzeile--links">
        <span className="vt-kopfzeile__text">
          <span data-bundesbank-stand>{bb.text}</span> · {bb.automatisch}{' '}
          <Hilfe titel="Durchschnittszinsen der Bundesbank">{bb.hinweis}</Hilfe>
        </span>
        <button type="button" className="knopf" onClick={abrufen} disabled={laeuft} aria-busy={laeuft}>
          {laeuft ? 'Wird abgerufen …' : 'Marktzinsen abrufen'}
        </button>
      </div>
      {bericht && (
        <div
          className={`hinweis hinweis--${bericht.ton === 'achtung' ? 'achtung' : bericht.ton === 'gut' ? 'gut' : 'info'} vt-meldung`}
          role="status"
          data-bundesbank-bericht={bericht.ton}
        >
          {bericht.text}
          {bericht.zeilen.length > 0 && (
            <ul className="vt-bericht-liste">
              {bericht.zeilen.map((z) => (
                <li key={z}>{z}</li>
              ))}
            </ul>
          )}
        </div>
      )}
      {bb.warnungen.map((w) => (
        <div key={w} data-hinweis-stufe="achtung" className="hw hw--achtung hw--kasten vt-meldung" role="note" data-bundesbank-warnung>
          {w}
        </div>
      ))}
      {ansicht.durchschnitt.length === 0 ? (
        <section className="karte">
          <p className="karte__leer">Kein laufender Kredit mit Zinsen – nichts zu vergleichen.</p>
        </section>
      ) : (
        ansicht.durchschnitt.map((v) => <ZinsZeile key={v.vertrag_id} v={v} onRechenweg={onRechenweg} melden={melden} />)
      )}
    </section>
  );
}

function Kredite({ ansicht, onRechenweg }: { ansicht: VergleichAnsicht; onRechenweg: (k: Kennzahl) => void }) {
  return (
    <>
      {ansicht.kredite.map((k) => (
        <Abschnitt
          key={k.vertrag_id}
          titel={`${k.name} gegen den Markt`}
          merken={`vergleich.kredit.${k.vertrag_id}`}
          offen
          kurz={k.unter}
          merkmale={{ 'aria-label': `${k.name} gegen den Markt`, 'data-kredit-markt': String(k.vertrag_id) }}
        >
          <p className="vt-satz vt-satz--neutral vt-satz--oben">{k.unter}</p>
          {k.zeilen.length > 0 && (
            <div className="schiebekasten">
              <table className="vt-tabelle">
                <thead>
                  <tr>
                    <th scope="col">Marktkondition</th>
                    <th scope="col">Zins</th>
                    <th scope="col" className="rechts">
                      Zinsersparnis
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
                  {k.zeilen.map((z) => (
                    <tr key={z.kondition_id}>
                      <td>
                        <span className="vt-tabelle__stark">{z.titel}</span>
                        <span className="vt-buchung">{z.satz}</span>
                      </td>
                      <td>{z.zins}</td>
                      <td className="rechts">{z.grenze ? <ZahlKnopf kennzahl={z.grenze} onRechenweg={onRechenweg} /> : '–'}</td>
                      <td className="rechts zahl">{z.kosten ? z.kosten.text : '–'}</td>
                      <td className="rechts">
                        {z.ersparnis ? <ZahlKnopf kennzahl={z.ersparnis} onRechenweg={onRechenweg} /> : '–'}
                      </td>
                      <td>
                        <Pille pille={z.bewertung} />
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}
          <p className="vt-satz vt-satz--neutral">{k.satz}</p>
        </Abschnitt>
      ))}
    </>
  );
}

export function Vergleichen({ onRechenweg }: { onRechenweg: (k: Kennzahl) => void }) {
  const { daten, fehler } = useAnsicht('vergleich_ansicht');
  const [panel, setPanel] = useState<Panel | null>(null);
  const [meldung, setMeldung] = useState<Rueckmeldung | null>(null);
  const schliessen = useCallback(() => setPanel(null), []);

  if (!daten) {
    return fehler ? (
      <div className="hinweis hinweis--fehler" role="alert">
        {fehler}
      </div>
    ) : null;
  }

  return (
    <div className="vt-stapel" data-vergleichen>
      <div className="vt-kopfzeile">
        <span className="vt-kopfzeile__text">
          Angebote und Marktdaten immer mit Quelle <Hilfe titel="Woher die Angebote kommen">{daten.hinweis}</Hilfe>
        </span>
        <button
          type="button"
          className="knopf knopf--haupt"
          onClick={() => setPanel({ art: 'markt', eingabe: daten.neu_kredit })}
        >
          Marktkondition eintragen
        </button>
      </div>
      <Meldung meldung={meldung} />

      <h2 className="vt-abschnitt">Versicherungen</h2>
      {daten.versicherungen.length === 0 ? (
        <section className="karte">
          <p className="karte__leer">{daten.leer_versicherungen}</p>
        </section>
      ) : (
        daten.versicherungen.map((v) => (
          <Versicherung key={v.vertrag_id} v={v} onRechenweg={onRechenweg} onPanel={setPanel} melden={setMeldung} />
        ))
      )}

      <h2 className="vt-abschnitt">Kredite und Markt</h2>
      <Durchschnitt ansicht={daten} onRechenweg={onRechenweg} melden={setMeldung} />
      <Kredite ansicht={daten} onRechenweg={onRechenweg} />
      <Abschnitt
        titel="Am Markt"
        merken="vergleich.markt"
        rechts={daten.markt.length === 1 ? '1 Eintrag' : `${daten.markt.length} Einträge`}
        kurz="Marktkonditionen mit Quelle und „gültig bis“"
        merkmale={{ 'aria-label': 'Markt', 'data-markt': '' }}
      >
        <div className="schiebekasten">
        {daten.markt.length === 0 ? (
          <p className="karte__leer">{daten.leer_markt}</p>
        ) : (
          <table className="vt-tabelle">
            <thead>
              <tr>
                <th scope="col">Am Markt</th>
                <th scope="col">Beleg</th>
                <th scope="col">Stand</th>
                <th scope="col" />
              </tr>
            </thead>
            <tbody>
              {daten.markt.map((m) => (
                <tr key={m.id} data-markt-zeile={m.id}>
                  <td>
                    <span className="vt-tabelle__stark">{m.titel}</span>
                    <span className="vt-buchung">{m.unter}</span>
                  </td>
                  <td>
                    {m.beleg}
                    {m.quelle_adresse && <span className="vt-buchung vt-adresse">{m.quelle_adresse}</span>}
                  </td>
                  <td>
                    <Pille pille={m.status} />
                  </td>
                  <td className="rechts">
                    <button
                      type="button"
                      className="knopf knopf--klein"
                      onClick={() => setPanel({ art: 'markt', eingabe: m.eingabe })}
                    >
                      Bearbeiten<span className="nur-vorlesen"> {m.titel}</span>
                    </button>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
        </div>
      </Abschnitt>

      {panel?.art === 'markt' && (
        <MarktFormular
          key={`${panel.eingabe.id ?? 'neu'}:${panel.eingabe.art}:${panel.eingabe.vertrag_id ?? ''}`}
          start={panel.eingabe}
          versicherungen={daten.versicherungen_wahl}
          kiBereit={daten.ki_bereit}
          onSchliessen={schliessen}
        />
      )}
      {panel?.art === 'angaben' && (
        <AngabenFormular key={panel.eingabe.vertrag_id} start={panel.eingabe} name={panel.name} onSchliessen={schliessen} />
      )}
    </div>
  );
}
