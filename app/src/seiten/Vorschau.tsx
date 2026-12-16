// AP5 · Geld › Vorschau (Liquidität) (docs/PLAN-SCHRITT-1.md); Schritt 2 (P1): zweckgebundenes Geld;
// Schritt 8 (P): Prognose in 3, 6 und 12 Monaten als Linie mit Band, spätere Engpässe.
import { useState } from 'react';
import { datenGeaendert, useAnsicht } from '../ansicht';
import { aufrufen, fehlertext, imProgramm } from '../api';
import { PrognoseDiagramm } from '../plan/PrognoseDiagramm';
import '../plan/plan.css';
import { springen } from '../springen';
import { RechenwegPanel } from '../plan/RechenwegPanel';
import { Abschnitt } from '../teile/Abschnitt';
import { Hilfe } from '../teile/Hilfe';
import { Kennzahl as KennzahlKachel } from '../teile/Kennzahl';
import type { Kennzahl } from '../vertrag';
import type { EngpassAnzeige, Horizont } from '../vertrag/plan';

/** Hat dieser Teil schon Inhalt? Erst auf true setzen, wenn er fertig ist. */
export const VERFUEGBAR = true;

/** Eine Zahl, die selbst den Rechenweg öffnet (im Untertitel einer Kachel). */
function ZahlKnopf({ kennzahl, onWeg }: { kennzahl: Kennzahl; onWeg: (k: Kennzahl) => void }) {
  return (
    <button
      type="button"
      className="prognose-spanne__knopf"
      title="Wie gerechnet?"
      aria-label={`${kennzahl.titel}: ${kennzahl.betrag.text} – Wie gerechnet?`}
      onClick={() => onWeg(kennzahl)}
    >
      <span className="zahl" data-kennzahl={kennzahl.schluessel}>
        {kennzahl.betrag.text}
      </span>
    </button>
  );
}

/**
 * Vorschlag zu einem Engpass. Der Betrag ist eine Kennzahl: Ein Klick zeigt, woran er bemessen ist
 * (tiefster Stand, Untergrenze, Aufrundung). Eine Warnung zur Mindestreserve steht immer sichtbar da.
 */
function EngpassVorschlag({ engpass, onWeg }: { engpass: EngpassAnzeige; onWeg: (k: Kennzahl) => void }) {
  return (
    <>
      <div className="vorschau-engpass__vorschlag">
        <strong>Vorschlag</strong>
        {engpass.vorschlag_betrag ? (
          <span>
            <ZahlKnopf kennzahl={engpass.vorschlag_betrag} onWeg={onWeg} /> {engpass.vorschlag_rest}
          </span>
        ) : (
          engpass.vorschlag
        )}
        {engpass.termin && <span className="leise"> · {engpass.termin}</span>}
      </div>
      {engpass.reserve_warnung && (
        <div data-hinweis-stufe="achtung" className="hw hw--achtung hw--kasten" role="note">
          {engpass.reserve_warnung}
        </div>
      )}
    </>
  );
}

/** Geld › Vorschau: Reicht das Geld bis zum nächsten Eingang, und wann wird welches Konto knapp? */
export function Vorschau() {
  const { daten, fehler: ladefehler } = useAnsicht('vorschau_ansicht');
  const [kennung, setKennung] = useState('gesamt');
  const [monate, setMonate] = useState(3);
  const [tabelle, setTabelle] = useState(false);
  const [fehler, setFehler] = useState<string | null>(null);
  const [meldung, setMeldung] = useState<string | null>(null);
  const [weg, setWeg] = useState<Kennzahl | null>(null);

  const beantworten = (engpass: EngpassAnzeige, antwort: string) => {
    if (engpass.aufgabe_id === null) return;
    setFehler(null);
    aufrufen('plan_engpass_beantworten', { aufgabeId: engpass.aufgabe_id, antwort })
      .then(() => {
        datenGeaendert();
        setMeldung(
          imProgramm
            ? antwort === 'umbuchung_vormerken'
              ? 'Die Umbuchung ist im Plan vorgemerkt. Überwiesen wird nichts von selbst – bitte bei der Bank ausführen.'
              : null
            : 'Vorschau: Hier würde die Antwort gespeichert. Es wurde nichts geändert.',
        );
      })
      .catch((grund: unknown) => setFehler(fehlertext(grund)));
  };

  if (!daten) {
    return ladefehler ? (
      <div className="hinweis hinweis--fehler" role="alert">
        {ladefehler}
      </div>
    ) : null;
  }
  if (daten.leer) {
    return (
      <section className="karte">
        <p className="karte__leer">{daten.hinweis}</p>
      </section>
    );
  }
  const bereich = daten.bereiche.find((b) => b.kennung === kennung) ?? daten.bereiche[0];
  if (!bereich) return null;
  const engpaesse = daten.engpaesse.filter((e) => kennung === 'gesamt' || `konto:${e.konto_id}` === kennung);
  const spaeter = daten.spaeter.filter((e) => kennung === 'gesamt' || `konto:${e.konto_id}` === kennung);
  const horizonte = bereich.prognose.horizonte;
  const horizont: Horizont | undefined = horizonte.find((h) => h.monate === monate) ?? horizonte[0];

  return (
    <>
      <div className="plan-leiste">
        <label className="nur-vorlesen" htmlFor="vorschau-bereich">
          Konto
        </label>
        <select
          id="vorschau-bereich"
          className="auswahl"
          value={bereich.kennung}
          onChange={(e) => setKennung(e.target.value)}
        >
          {daten.bereiche.map((b) => (
            <option key={b.kennung} value={b.kennung}>
              {b.titel}
            </option>
          ))}
        </select>
        <span className="plan-leiste__hinweis" />
        <span className="plan-leiste__hinweis" style={{ flex: '0 1 auto' }}>
          Heute:{' '}
          <strong className="zahl" data-kennzahl={bereich.heute.schluessel}>
            {bereich.heute.betrag.text}
          </strong>
          {bereich.zweckgebunden && (
            <>
              {' '}
              · davon zweckgebunden:{' '}
              <strong className="zahl" data-kennzahl={bereich.zweckgebunden.schluessel}>
                {bereich.zweckgebunden.betrag.text}
              </strong>
            </>
          )}
        </span>
        {bereich.zweckgebunden && (
          <button
            type="button"
            className="knopf knopf--klein knopf--text knopf--weiter"
            title="Zu den Rücklagen im Bereich Plan"
            onClick={() => springen({ seite: 'plan', reiter: 'rücklagen', id: null })}
          >
            Rücklagen →
          </button>
        )}
      </div>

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

      <div className="vorschau-oben">
        <section className="vorschau-kacheln" aria-label="Kennzahlen">
          {[bereich.frei, bereich.niedrigster].map((k) => (
            <KennzahlKachel
              key={k.schluessel}
              titel={k.titel}
              wert={k.betrag}
              schluessel={k.schluessel}
              untertitel={k.untertitel ?? undefined}
              onRechenweg={() => setWeg(k)}
            />
          ))}
        </section>

        <section className="karte" aria-label="Engpass">
          {engpaesse.length === 0 && (
            <div className="vorschau-engpass">
              <span className="pille pille--gut" style={{ alignSelf: 'flex-start' }}>
                Kein Engpass
              </span>
              <h3>In den nächsten 90 Tagen bleibt {kennung === 'gesamt' ? 'jedes Konto' : 'dieses Konto'} im Rahmen.</h3>
              <span className="leise">Gerechnet mit Sicherheit, also mit vorsichtig angesetzten Gehältern.</span>
            </div>
          )}
          {engpaesse.map((engpass) => (
            <div key={engpass.konto_id} className="vorschau-engpass" data-engpass={engpass.konto_id}>
              <span className="pille pille--engpass">Engpass</span>
              <h3>{engpass.titel}</h3>
              {engpass.tiefster && <strong className="vorschau-engpass__tief">{engpass.tiefster}</strong>}
              <span>{engpass.grund}</span>
              <EngpassVorschlag engpass={engpass} onWeg={setWeg} />
              {engpass.aufgabe_id !== null ? (
                <div className="reihe">
                  {engpass.antworten.map((antwort, nummer) => (
                    <button
                      key={antwort.kennung}
                      type="button"
                      className={nummer === 0 ? 'knopf knopf--dunkel' : 'knopf'}
                      onClick={() => beantworten(engpass, antwort.kennung)}
                    >
                      {antwort.text}
                    </button>
                  ))}
                </div>
              ) : (
                <span className="leise">Dazu ist schon entschieden. Der Engpass bleibt sichtbar, bis er gelöst ist.</span>
              )}
            </div>
          ))}
          {spaeter.map((engpass) => (
            <div key={`spaeter-${engpass.konto_id}`} className="vorschau-engpass" data-engpass-spaeter={engpass.konto_id}>
              <span className="pille pille--achtung">Später</span>
              <h3>{engpass.titel}</h3>
              {engpass.tiefster && <strong className="vorschau-engpass__tief">{engpass.tiefster}</strong>}
              <span>{engpass.grund}</span>
              <EngpassVorschlag engpass={engpass} onWeg={setWeg} />
              <span className="leise">
                Nur ein Vorschlag. In den 90 Tagen davor erscheint er unter „Zu erledigen“.
              </span>
            </div>
          ))}
        </section>
      </div>

      {horizont && (
        <section className="karte" aria-label="Prognose" data-prognose>
          <div className="karte__kopf">
            <h2 className="karte__titel">
              {bereich.titel}: Prognose für {horizont.titel}
            </h2>
            <Hilfe titel="Linie und Band">{daten.band_hinweis}</Hilfe>
            <div className="plan-umschalter" role="group" aria-label="Zeitraum der Prognose">
              {horizonte.map((h) => (
                <button key={h.monate} type="button" aria-pressed={h.monate === horizont.monate} onClick={() => setMonate(h.monate)}>
                  {h.titel}
                </button>
              ))}
            </div>
            <button
              type="button"
              className="knopf knopf--klein"
              aria-expanded={tabelle}
              onClick={() => setTabelle(!tabelle)}
            >
              {tabelle ? 'Tabelle ausblenden' : 'Als Tabelle zeigen'}
            </button>
          </div>
          <div className="prognose-kacheln" aria-label="Stand in 3, 6 und 12 Monaten">
            {horizonte.map((h) => (
              <KennzahlKachel
                key={h.monate}
                titel={h.stand.titel}
                wert={h.stand.betrag}
                schluessel={h.stand.schluessel}
                onRechenweg={() => setWeg(h.stand)}
                untertitel={
                  <span className="prognose-spanne">
                    {h.stand.untertitel}
                    {daten.band_titel && (
                      <>
                        <br />
                        Spanne <ZahlKnopf kennzahl={h.unten} onWeg={setWeg} /> bis{' '}
                        <ZahlKnopf kennzahl={h.oben} onWeg={setWeg} />
                      </>
                    )}
                  </span>
                }
              />
            ))}
          </div>
          <div className="karte__inhalt prognose-legende">
            <span className="legende">
              <span>
                <i /> {daten.linie_titel}
              </span>
              {daten.band_titel && (
                <span>
                  <i className="legende--band" /> {daten.band_titel}
                </span>
              )}
              <span>
                <i className="legende--real legende--gestrichelt" /> {daten.real_titel}
              </span>
              {horizont.diagramm.grenze && (
                <span>
                  <i className="legende--grenze" /> {horizont.diagramm.grenze_titel} {horizont.diagramm.grenze.text}
                </span>
              )}
            </span>
          </div>
          <PrognoseDiagramm
            key={`${bereich.kennung}-${horizont.monate}`}
            titel={bereich.titel}
            horizont={horizont}
            verlauf={bereich.prognose.verlauf}
            linieTitel={daten.sicher_titel}
            realTitel={daten.real_titel}
            bandTitel={daten.band_titel}
          />
          {tabelle && (
            <div className="vorschau-kasten-hoch" role="region" tabIndex={0} aria-label={`Prognose ${horizont.titel} als Tabelle`}>
              <table className="vorschau-tabelle">
                <thead>
                  <tr>
                    <th scope="col">{horizont.zeilen_titel}</th>
                    <th scope="col" className="rechts">
                      {daten.sicher_titel}
                    </th>
                    {daten.band_titel && (
                      <th scope="col" className="rechts">
                        Spanne
                      </th>
                    )}
                    <th scope="col" className="rechts">
                      {daten.real_titel}
                    </th>
                  </tr>
                </thead>
                <tbody>
                  {horizont.zeilen.map((zeile) => {
                    const punkt = bereich.prognose.verlauf[zeile.stelle];
                    if (!punkt) return null;
                    return (
                      <tr key={zeile.stelle}>
                        <th scope="row" className="zahl">
                          {zeile.text}
                        </th>
                        <td className="rechts zahl fett">{punkt.sicher.text}</td>
                        {daten.band_titel && (
                          <td className="rechts zahl leise">
                            {punkt.unten.text} bis {punkt.oben.text}
                          </td>
                        )}
                        <td className="rechts zahl">{punkt.real.text}</td>
                      </tr>
                    );
                  })}
                </tbody>
              </table>
            </div>
          )}
        </section>
      )}


      <Abschnitt
        titel="Je Konto: tiefster Stand in 90 Tagen"
        merken="vorschau.je-konto"
        kurz="Zeile anklicken zeigt die Vorschau dieses Kontos."
        status={daten.konten
          .filter((konto) => konto.zustand === 'engpass' || konto.zustand === 'achtung')
          .map((konto) => (
            <span key={konto.konto_id} className={`pille pille--${konto.zustand}`}>
              {konto.name}: {konto.bewertung}
            </span>
          ))}
        merkmale={{ 'aria-label': 'Je Konto: tiefster Stand in 90 Tagen' }}
      >
        <div className="schiebekasten">
        <table className="vorschau-tabelle vorschau-tabelle--eng">
          <thead>
            <tr>
              <th scope="col">Konto</th>
              <th scope="col" className="rechts">
                heute
              </th>
              <th scope="col" className="rechts">
                tiefster Stand
              </th>
              <th scope="col">am</th>
              <th scope="col">Bewertung</th>
            </tr>
          </thead>
          <tbody>
            {daten.konten.map((konto) => (
              <tr key={konto.konto_id}>
                <th scope="row">
                  <button
                    type="button"
                    className="blatt__knopf"
                    title="Vorschau für dieses Konto zeigen"
                    onClick={() => setKennung(`konto:${konto.konto_id}`)}
                  >
                    {konto.name} →
                  </button>
                </th>
                <td className="rechts zahl" data-kennzahl={konto.heute_schluessel}>
                  {konto.heute.text}
                </td>
                <td className="rechts zahl fett" data-kennzahl={konto.niedrigster_schluessel}>
                  {konto.niedrigster.text}
                </td>
                <td className="zahl leise">{konto.am}</td>
                <td>
                  <span className={`pille pille--${konto.zustand}`}>{konto.bewertung}</span>
                </td>
              </tr>
            ))}
          </tbody>
        </table>
        </div>
      </Abschnitt>

      <Abschnitt
        titel="Nächste Termine"
        merken="vorschau.termine"
        kurz="die kommenden 31 Tage, mit Herkunft jedes Werts"
        merkmale={{ 'aria-label': 'Nächste Termine' }}
      >
        <div className="schiebekasten">
        <table className="vorschau-tabelle vorschau-tabelle--eng">
          <thead>
            <tr>
              <th scope="col">Tag</th>
              <th scope="col">Posten</th>
              <th scope="col">Konto</th>
              <th scope="col" className="rechts">
                Betrag
              </th>
              <th scope="col" className="rechts">
                mit Sicherheit
              </th>
              <th scope="col">Herkunft</th>
            </tr>
          </thead>
          <tbody>
            {bereich.termine.map((termin, nummer) => (
              <tr key={nummer}>
                <td className="zahl leise">{termin.datum}</td>
                <th scope="row">{termin.text}</th>
                <td className="leise">{termin.konto}</td>
                <td className="rechts zahl fett">{termin.betrag.text}</td>
                <td className="rechts zahl leise">{termin.sicher?.text ?? ''}</td>
                <td>
                  <span className={`pille pille--${termin.herkunft_art}`}>{termin.herkunft}</span>
                </td>
              </tr>
            ))}
          </tbody>
        </table>
        </div>
        {bereich.termine.length === 0 && <p className="karte__leer">In den nächsten 31 Tagen ist nichts geplant.</p>}
      </Abschnitt>
      <p className="vorschau-fuss" style={{ borderTop: 0, padding: '0 2px' }}>
        {daten.hinweis}
      </p>
      {weg && <RechenwegPanel titel={weg.titel} kennzahlen={[weg]} onSchliessen={() => setWeg(null)} />}
    </>
  );
}
