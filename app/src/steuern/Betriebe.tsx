// S2 · Betriebe und EÜR (docs/PLAN-SCHRITT-3.md). Nur dieses Arbeitspaket ändert diese Datei.
// Reiter Steuern › Betriebe: Betrieb und Jahr wählen, Kennzahlen mit Rechenweg, darunter
// Journal, Forderungen, Anlagen und Rücklage. Bearbeitet wird im Seitenpanel; die Liste bleibt sichtbar.
// ?id=<Betrieb> in der Adresse wählt den Betrieb (Sprung aus „Zu erledigen“).
import { useCallback, useState } from 'react';
import { aufrufen } from '../api';
import '../betrieb/betrieb.css';
import { AnlagePanel, leereAnlage } from '../betrieb/AnlagePanel';
import { BetriebPanel, leererBetrieb } from '../betrieb/BetriebPanel';
import { JournalPanel } from '../betrieb/JournalPanel';
import { PostenFormular } from '../betrieb/PostenFormular';
import { RechnungPanel, leereRechnung } from '../betrieb/RechnungPanel';
import { SteuerPanel, TopfPanel, leereSteuer } from '../betrieb/SteuerPanel';
import { SuchePanel } from '../betrieb/SuchePanel';
import { BuchungsListe } from '../betrieb/teile';
import { useGeladen } from '../plan/laden';
import { idAusAdresse } from '../springen';
import { Rechenweg } from '../teile/Rechenweg';
import { Seitenpanel } from '../teile/Seitenpanel';
import type { Kennzahl } from '../vertrag';
import type { BetriebSicht, BetriebeAnsicht, BuchungZeile, PostenEingabe, RechnungZeile } from '../vertrag/betrieb';

/** Hat dieser Teil schon Inhalt? Erst auf true setzen, wenn er fertig ist. */
export const VERFUEGBAR = true;

const BEREICHE = ['Journal', 'Forderungen', 'Anlagen', 'Rücklage'] as const;
type Bereich = (typeof BEREICHE)[number];

type Panel =
  | { art: 'rechenweg'; kennzahl: Kennzahl }
  | { art: 'posten'; id: number }
  | { art: 'bar' }
  | { art: 'suche'; start: BuchungZeile | null }
  | { art: 'rechnung'; id: number }
  | { art: 'rechnung-neu'; richtung: 'forderung' | 'verbindlichkeit' }
  | { art: 'anlage'; id: number }
  | { art: 'anlage-neu' }
  | { art: 'steuer'; id: number }
  | { art: 'steuer-neu' }
  | { art: 'topf' }
  | { art: 'betrieb' }
  | { art: 'betrieb-neu' }
  | null;

function startBetrieb(): number | null {
  const adresse = new URLSearchParams(window.location.search);
  return adresse.get('seite') === 'steuern' && adresse.get('reiter') === 'betriebe' ? idAusAdresse() : null;
}

function barEingabe(betriebId: number): PostenEingabe {
  return {
    id: null,
    betrieb_id: betriebId,
    umsatz_id: null,
    teil_id: null,
    art: 'ausgabe',
    zeile: '',
    text: '',
    partner: '',
    zahlungsdatum: '',
    rechnungsdatum: '',
    leistungsdatum: '',
    betrag: '',
    ust_satz: 0,
    zins: '',
    regelmaessig: false,
    dokument_id: null,
    notiz: '',
  };
}

function Rechnungsliste({
  titel,
  zeilen,
  gewaehlt,
  onWahl,
}: {
  titel: string;
  zeilen: RechnungZeile[];
  gewaehlt: number | null;
  onWahl: (id: number) => void;
}) {
  return (
    <div className="tabelle bt-tabelle bt-tabelle--rechnungen" aria-label={titel}>
      <div className="tabelle__kopf" aria-hidden="true">
        <span>{titel}</span>
        <span className="rechts">Betrag</span>
        <span className="rechts">Noch offen</span>
        <span>Stand</span>
      </div>
      {zeilen.map((r) => (
        <button
          key={r.id}
          type="button"
          className="tabellenzeile"
          data-rechnung-zeile={r.id}
          aria-expanded={r.id === gewaehlt}
          onClick={() => onWahl(r.id)}
        >
          <span>
            <span className="tabellenzeile__name">{r.titel}</span>
            <span className="tabellenzeile__unter">{r.unter}</span>
          </span>
          <span className="zahl rechts">{r.betrag.text}</span>
          <span className="zahl rechts fett" data-kennzahl={r.offen.schluessel}>
            {r.offen.betrag.text}
          </span>
          <span className={`pille pille--${r.status.ton}`}>{r.status.text}</span>
        </button>
      ))}
    </div>
  );
}

function Inhalt({ daten, b, onBetrieb, onJahr }: { daten: BetriebeAnsicht; b: BetriebSicht; onBetrieb: (id: number) => void; onJahr: (jahr: number) => void }) {
  const [bereich, setBereich] = useState<Bereich>('Journal');
  const [panel, setPanel] = useState<Panel>(null);
  const nurLesen = daten.nur_lesen;

  const schliessen = useCallback(() => {
    setPanel((bisher) => {
      const zeile =
        bisher && 'id' in bisher ? document.querySelector<HTMLElement>(`[data-${bisher.art}-zeile="${bisher.id}"]`) : null;
      if (zeile) requestAnimationFrame(() => zeile.focus());
      return null;
    });
  }, []);

  const wechseln = (neu: Bereich) => {
    setBereich(neu);
    setPanel(null);
  };

  const postenZeile = panel?.art === 'posten' ? b.journal.find((z) => z.id === panel.id) : undefined;
  const rechnungZeile =
    panel?.art === 'rechnung' ? [...b.forderungen, ...b.verbindlichkeiten].find((z) => z.id === panel.id) : undefined;
  const anlageZeile = panel?.art === 'anlage' ? b.anlagen.find((z) => z.id === panel.id) : undefined;
  const steuerZeile = panel?.art === 'steuer' ? b.ruecklage.steuern.find((z) => z.id === panel.id) : undefined;

  return (
    <>
      <div className="bt-leiste">
        <div className="bt-wahl" role="group" aria-label="Betrieb">
          {daten.betriebe.map((x) => (
            <button
              key={x.id}
              type="button"
              className="bt-wahl__knopf"
              aria-pressed={x.id === b.id}
              data-betrieb={x.id}
              onClick={() => {
                setPanel(null);
                onBetrieb(x.id);
              }}
            >
              {x.name}
            </button>
          ))}
        </div>
        <label className="bt-jahr">
          <span>Jahr</span>
          <select className="eingabe" value={b.jahr} onChange={(x) => onJahr(Number(x.target.value))}>
            {b.jahre.map((j) => (
              <option key={j.jahr} value={j.jahr}>
                {j.text}
              </option>
            ))}
          </select>
        </label>
        {!nurLesen && (
          <div className="reihe bt-leiste__rechts">
            <button type="button" className="knopf" onClick={() => setPanel({ art: 'betrieb' })}>
              Betrieb bearbeiten
            </button>
            <button type="button" className="knopf" onClick={() => setPanel({ art: 'betrieb-neu' })}>
              + Betrieb
            </button>
          </div>
        )}
      </div>
      <p className="bt-unter">
        {b.unter} · {b.ust_text}
      </p>
      {b.hinweise.length > 0 && (
        <div className="hinweis hinweis--info" data-vorlaeufig>
          <strong>Vorläufig:</strong> {b.hinweise.join(' ')}
        </div>
      )}

      <section className="kennzahlen" aria-label="Kennzahlen des Betriebs">
        {b.kennzahlen.map((k) => (
          <div key={k.schluessel} className="karte kennzahl">
            <span className="kennzahl__titel">{k.titel}</span>
            <span className="kennzahl__wert zahl" data-kennzahl={k.schluessel}>
              {k.betrag.text}
            </span>
            {k.untertitel && <span className="kennzahl__titel">{k.untertitel}</span>}
            <button
              type="button"
              className="knopf knopf--klein"
              aria-expanded={panel?.art === 'rechenweg' && panel.kennzahl.schluessel === k.schluessel}
              onClick={() => setPanel({ art: 'rechenweg', kennzahl: k })}
            >
              Wie gerechnet?
            </button>
          </div>
        ))}
      </section>

      <div className="bt-leiste">
        <div className="bt-wahl" role="group" aria-label="Unterbereich">
          {BEREICHE.map((name) => (
            <button key={name} type="button" className="bt-wahl__knopf" aria-pressed={name === bereich} onClick={() => wechseln(name)}>
              {name}
            </button>
          ))}
        </div>
        {!nurLesen && (
          <div className="reihe bt-leiste__rechts">
            {bereich === 'Journal' && (
              <>
                <button type="button" className="knopf" onClick={() => setPanel({ art: 'bar' })}>
                  + Bar bezahlt
                </button>
                <button type="button" className="knopf knopf--haupt" onClick={() => setPanel({ art: 'suche', start: null })}>
                  Buchung zuordnen
                </button>
              </>
            )}
            {bereich === 'Forderungen' && (
              <>
                <button type="button" className="knopf" onClick={() => setPanel({ art: 'rechnung-neu', richtung: 'verbindlichkeit' })}>
                  + Rechnung an den Betrieb
                </button>
                <button type="button" className="knopf knopf--haupt" onClick={() => setPanel({ art: 'rechnung-neu', richtung: 'forderung' })}>
                  + Rechnung an Kunden
                </button>
              </>
            )}
            {bereich === 'Anlagen' && (
              <button type="button" className="knopf knopf--haupt" onClick={() => setPanel({ art: 'anlage-neu' })}>
                + Anlage
              </button>
            )}
            {bereich === 'Rücklage' && (
              <>
                {!b.ruecklage.hat_topf && (
                  <button type="button" className="knopf" onClick={() => setPanel({ art: 'topf' })}>
                    Rücklage einrichten
                  </button>
                )}
                <button type="button" className="knopf knopf--haupt" onClick={() => setPanel({ art: 'steuer-neu' })}>
                  + Steuerzahlung
                </button>
              </>
            )}
          </div>
        )}
      </div>

      <div className="spalten">
        <div className="spalten__breit">
          {bereich === 'Journal' && (
            <>
              {b.offene_buchungen.length > 0 && (
                <section className="karte" aria-label="Noch nicht zugeordnet">
                  <div className="karte__kopf">
                    <h2 className="karte__titel">Noch nicht zugeordnet</h2>
                  </div>
                  <BuchungsListe
                    buchungen={b.offene_buchungen}
                    knopf="Zuordnen"
                    gesperrt={nurLesen}
                    onWahl={(buchung) => setPanel({ art: 'suche', start: buchung })}
                  />
                </section>
              )}
              <section className="karte" aria-label="Summen für die Anlage EÜR">
                <div className="karte__kopf">
                  <h2 className="karte__titel">Anlage EÜR {b.jahr_text}</h2>
                </div>
                {b.euer.length === 0 && <p className="karte__leer">{b.euer_leer}</p>}
                {b.euer.map((z) => (
                  <details key={z.kennung} className="bt-euer" data-euer-zeile={z.kennung}>
                    <summary>
                      <span className="bt-euer__text">
                        {z.text}
                        <span className="tabellenzeile__unter">{z.einnahme ? 'Einnahme' : 'Ausgabe'}</span>
                      </span>
                      <span className="zahl fett" data-kennzahl={z.schluessel}>
                        {z.betrag.text}
                      </span>
                    </summary>
                    <ul className="rechenweg bt-euer__posten">
                      {z.posten.map((p, nummer) => (
                        <li key={nummer}>
                          <span>{p.text}</span>
                          <span className="zahl">{p.betrag.text}</span>
                        </li>
                      ))}
                    </ul>
                  </details>
                ))}
              </section>
              <section className="karte schiebekasten" aria-label="Journal">
                <div className="karte__kopf">
                  <h2 className="karte__titel">Journal</h2>
                </div>
                <div className="tabelle bt-tabelle bt-tabelle--journal">
                  <div className="tabelle__kopf" aria-hidden="true">
                    <span>Gezahlt am</span>
                    <span>Was</span>
                    <span>Art</span>
                    <span className="rechts">Betrag</span>
                  </div>
                  {b.journal.length === 0 && <p className="karte__leer">{b.journal_leer}</p>}
                  {b.journal.map((z) => (
                    <button
                      key={z.id}
                      type="button"
                      className="tabellenzeile"
                      data-posten-zeile={z.id}
                      aria-expanded={panel?.art === 'posten' && panel.id === z.id}
                      onClick={() => setPanel({ art: 'posten', id: z.id })}
                    >
                      <span className="zahl bt-leise">{z.datum}</span>
                      <span>
                        <span className="tabellenzeile__name">{z.titel}</span>
                        <span className="tabellenzeile__unter">{z.unter}</span>
                      </span>
                      <span className={`pille pille--${z.art.ton}`}>{z.art.text}</span>
                      <span className="zahl rechts fett">{z.betrag.text}</span>
                    </button>
                  ))}
                </div>
              </section>
            </>
          )}

          {bereich === 'Forderungen' && (
            <section className="karte schiebekasten" aria-label="Forderungen">
              <div className="karte__kopf">
                <h2 className="karte__titel">Rechnungen an Kunden</h2>
                <span className="bt-summe">
                  {b.forderungen_offen.titel}:{' '}
                  <span className="zahl fett" data-kennzahl={b.forderungen_offen.schluessel}>
                    {b.forderungen_offen.betrag.text}
                  </span>
                </span>
              </div>
              {b.forderungen.length === 0 && <p className="karte__leer">{b.forderungen_leer}</p>}
              {b.forderungen.length > 0 && (
                <Rechnungsliste
                  titel="Kunde"
                  zeilen={b.forderungen}
                  gewaehlt={panel?.art === 'rechnung' ? panel.id : null}
                  onWahl={(id) => setPanel({ art: 'rechnung', id })}
                />
              )}
              {b.verbindlichkeiten.length > 0 && (
                <>
                  <div className="karte__kopf">
                    <h2 className="karte__titel">Rechnungen an den Betrieb, noch nicht bezahlt</h2>
                  </div>
                  <Rechnungsliste
                    titel="Rechnung von"
                    zeilen={b.verbindlichkeiten}
                    gewaehlt={panel?.art === 'rechnung' ? panel.id : null}
                    onWahl={(id) => setPanel({ art: 'rechnung', id })}
                  />
                </>
              )}
              <p className="tabelle__fuss bt-fuss">{b.forderungen_offen.untertitel}</p>
            </section>
          )}

          {bereich === 'Anlagen' && (
            <section className="karte schiebekasten" aria-label="Anlagen">
              <div className="karte__kopf">
                <h2 className="karte__titel">Anlagenverzeichnis {b.jahr_text}</h2>
              </div>
              {b.anlagen.length === 0 && <p className="karte__leer">{b.anlagen_leer}</p>}
              {b.anlagen.length > 0 && (
                <div className="tabelle bt-tabelle bt-tabelle--anlagen">
                  <div className="tabelle__kopf" aria-hidden="true">
                    <span>Anlage</span>
                    <span className="rechts">Kosten</span>
                    <span className="rechts">Abzug im Jahr</span>
                    <span className="rechts">Buchwert am Ende</span>
                  </div>
                  {b.anlagen.map((a) => (
                    <button
                      key={a.id}
                      type="button"
                      className="tabellenzeile"
                      data-anlage-zeile={a.id}
                      aria-expanded={panel?.art === 'anlage' && panel.id === a.id}
                      onClick={() => setPanel({ art: 'anlage', id: a.id })}
                    >
                      <span>
                        <span className="tabellenzeile__name">{a.name}</span>
                        <span className="tabellenzeile__unter">{a.unter}</span>
                      </span>
                      <span className="zahl rechts">{a.kosten.text}</span>
                      <span className="zahl rechts fett" data-kennzahl={a.afa.schluessel}>
                        {a.afa.betrag.text}
                      </span>
                      <span className="zahl rechts" data-kennzahl={a.buchwert.schluessel}>
                        {a.buchwert.betrag.text}
                      </span>
                    </button>
                  ))}
                </div>
              )}
              <p className="tabelle__fuss bt-fuss">{b.gwg_text}</p>
            </section>
          )}

          {bereich === 'Rücklage' && (
            <>
              <section className="karte" aria-label="Steuerrücklage">
                <div className="karte__kopf">
                  <h2 className="karte__titel">Steuerrücklage</h2>
                </div>
                {b.ruecklage.kennzahlen.map((k) => (
                  <details key={k.schluessel} className="bt-euer">
                    <summary>
                      <span className="bt-euer__text">
                        {k.titel}
                        {k.untertitel && <span className="tabellenzeile__unter">{k.untertitel}</span>}
                      </span>
                      <span className="zahl fett" data-kennzahl={k.schluessel}>
                        {k.betrag.text}
                      </span>
                    </summary>
                    <ul className="rechenweg bt-euer__posten">
                      {k.rechenweg.map((p, nummer) => (
                        <li key={nummer}>
                          <span>{p.text}</span>
                          <span className="zahl">{p.betrag.text}</span>
                        </li>
                      ))}
                    </ul>
                  </details>
                ))}
                <p className="tabelle__fuss bt-fuss">{b.ruecklage.topf_text}</p>
              </section>
              <section className="karte schiebekasten" aria-label="Eingetragene Steuern">
                <div className="karte__kopf">
                  <h2 className="karte__titel">Eingetragene Steuerzahlungen</h2>
                </div>
                {b.ruecklage.steuern.length === 0 && <p className="karte__leer">{b.ruecklage.leer}</p>}
                {b.ruecklage.steuern.length > 0 && (
                  <div className="tabelle bt-tabelle bt-tabelle--steuern">
                    <div className="tabelle__kopf" aria-hidden="true">
                      <span>Steuer</span>
                      <span className="rechts">Betrag</span>
                      <span>Stand</span>
                    </div>
                    {b.ruecklage.steuern.map((s) => (
                      <button
                        key={s.id}
                        type="button"
                        className="tabellenzeile"
                        data-steuer-zeile={s.id}
                        aria-expanded={panel?.art === 'steuer' && panel.id === s.id}
                        onClick={() => setPanel({ art: 'steuer', id: s.id })}
                      >
                        <span>
                          <span className="tabellenzeile__name">{s.titel}</span>
                          <span className="tabellenzeile__unter">{s.unter}</span>
                        </span>
                        <span className="zahl rechts fett">{s.betrag.text}</span>
                        <span className={`pille pille--${s.status.ton}`}>{s.status.text}</span>
                      </button>
                    ))}
                  </div>
                )}
              </section>
            </>
          )}
        </div>

        {panel?.art === 'rechenweg' && (
          <Seitenpanel titel={`${panel.kennzahl.titel} – wie gerechnet?`} onSchliessen={schliessen}>
            <Rechenweg
              zeilen={panel.kennzahl.rechenweg}
              ergebnisTitel={panel.kennzahl.titel}
              ergebnis={panel.kennzahl.betrag}
              schluessel={panel.kennzahl.schluessel}
            />
          </Seitenpanel>
        )}
        {postenZeile && (
          <JournalPanel key={postenZeile.id} zeile={postenZeile} auswahl={daten.auswahl} nurLesen={nurLesen} onSchliessen={schliessen} />
        )}
        {panel?.art === 'bar' && (
          <Seitenpanel titel="Bar bezahlt oder eingenommen" onSchliessen={schliessen}>
            <p className="bt-klein">Ohne Bankbewegung: Die Zeile steht nur im Journal des Betriebs, kein Kontostand ändert sich.</p>
            <PostenFormular start={barEingabe(b.id)} auswahl={daten.auswahl} onFertig={schliessen} onAbbrechen={schliessen} />
          </Seitenpanel>
        )}
        {panel?.art === 'suche' && (
          <SuchePanel
            key={panel.start?.umsatz_id ?? 0}
            betriebId={b.id}
            jahr={b.jahr}
            auswahl={daten.auswahl}
            start={panel.start}
            onSchliessen={schliessen}
          />
        )}
        {rechnungZeile && (
          <RechnungPanel key={rechnungZeile.id} zeile={rechnungZeile} neu={null} auswahl={daten.auswahl} nurLesen={nurLesen} onSchliessen={schliessen} />
        )}
        {panel?.art === 'rechnung-neu' && (
          <RechnungPanel
            key={panel.richtung}
            zeile={null}
            neu={leereRechnung(b.id, panel.richtung)}
            auswahl={daten.auswahl}
            nurLesen={nurLesen}
            onSchliessen={schliessen}
          />
        )}
        {anlageZeile && (
          <AnlagePanel key={anlageZeile.id} zeile={anlageZeile} neu={null} gwgText={b.gwg_text} nurLesen={nurLesen} onSchliessen={schliessen} />
        )}
        {panel?.art === 'anlage-neu' && (
          <AnlagePanel zeile={null} neu={leereAnlage(b.id)} gwgText={b.gwg_text} nurLesen={nurLesen} onSchliessen={schliessen} />
        )}
        {steuerZeile && <SteuerPanel key={steuerZeile.id} zeile={steuerZeile} neu={null} nurLesen={nurLesen} onSchliessen={schliessen} />}
        {panel?.art === 'steuer-neu' && <SteuerPanel zeile={null} neu={leereSteuer(b.id)} nurLesen={nurLesen} onSchliessen={schliessen} />}
        {panel?.art === 'topf' && <TopfPanel betriebId={b.id} konten={daten.auswahl.konten} onSchliessen={schliessen} />}
        {panel?.art === 'betrieb' && (
          <BetriebPanel key={b.id} start={b.eingabe} ust={b.ust} auswahl={daten.auswahl} onFertig={schliessen} onSchliessen={schliessen} />
        )}
        {panel?.art === 'betrieb-neu' && (
          <BetriebPanel
            key="neu"
            start={leererBetrieb(daten.auswahl)}
            ust={[]}
            auswahl={daten.auswahl}
            onFertig={(id) => {
              setPanel(null);
              onBetrieb(id);
            }}
            onSchliessen={schliessen}
          />
        )}
      </div>
    </>
  );
}

export function Betriebe() {
  const [wahl, setWahl] = useState<{ betriebId: number | null; jahr: number | null }>(() => ({
    betriebId: startBetrieb(),
    jahr: null,
  }));
  const [neu, setNeu] = useState(false);
  const { daten, fehler } = useGeladen(() => aufrufen('betriebe_ansicht', wahl), `${wahl.betriebId}:${wahl.jahr}`);

  return (
    <>
      {fehler && (
        <div className="hinweis hinweis--fehler" role="alert">
          {fehler}
        </div>
      )}
      {daten && !daten.gewaehlt && (
        <div className="spalten">
          <section className="karte spalten__breit" aria-label="Betriebe">
            <p className="karte__leer">{daten.leer}</p>
            {!daten.nur_lesen && (
              <div className="bt-knoepfe">
                <button type="button" className="knopf knopf--haupt" onClick={() => setNeu(true)}>
                  + Betrieb anlegen
                </button>
              </div>
            )}
          </section>
          {neu && (
            <BetriebPanel
              start={leererBetrieb(daten.auswahl)}
              ust={[]}
              auswahl={daten.auswahl}
              onFertig={(id) => {
                setNeu(false);
                setWahl({ betriebId: id, jahr: null });
              }}
              onSchliessen={() => setNeu(false)}
            />
          )}
        </div>
      )}
      {daten?.gewaehlt && (
        <Inhalt
          daten={daten}
          b={daten.gewaehlt}
          onBetrieb={(betriebId) => setWahl({ betriebId, jahr: null })}
          onJahr={(jahr) => setWahl({ betriebId: daten.gewaehlt?.id ?? null, jahr })}
        />
      )}
    </>
  );
}
