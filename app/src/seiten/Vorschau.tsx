// AP5 · Geld › Vorschau (Liquidität) (docs/PLAN-SCHRITT-1.md); Schritt 2 (P1): zweckgebundenes Geld. Nur dieses Arbeitspaket ändert diese Datei.
import { useState } from 'react';
import { datenGeaendert, useAnsicht } from '../ansicht';
import { aufrufen, fehlertext, imProgramm } from '../api';
import { Diagramm } from '../plan/Diagramm';
import '../plan/plan.css';
import { springen } from '../springen';
import { RechenwegPanel } from '../plan/RechenwegPanel';
import { Abschnitt } from '../teile/Abschnitt';
import { Kennzahl as KennzahlKachel } from '../teile/Kennzahl';
import type { Kennzahl } from '../vertrag';
import type { EngpassAnzeige } from '../vertrag/plan';

/** Hat dieser Teil schon Inhalt? Erst auf true setzen, wenn er fertig ist. */
export const VERFUEGBAR = true;

type Zeitraum = 'tage' | 'monate';

/** Geld › Vorschau: Reicht das Geld bis zum nächsten Eingang, und wann wird welches Konto knapp? */
export function Vorschau() {
  const { daten, fehler: ladefehler } = useAnsicht('vorschau_ansicht');
  const [kennung, setKennung] = useState('gesamt');
  const [zeitraum, setZeitraum] = useState<Zeitraum>('tage');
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
        <div className="plan-umschalter" role="group" aria-label="Zeitraum">
          <button type="button" aria-pressed={zeitraum === 'tage'} onClick={() => setZeitraum('tage')}>
            90 Tage
          </button>
          <button type="button" aria-pressed={zeitraum === 'monate'} onClick={() => setZeitraum('monate')}>
            12 Monate
          </button>
        </div>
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
            className="knopf knopf--klein"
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
              <span>{engpass.grund}</span>
              <div className="vorschau-engpass__vorschlag">
                <strong>Vorschlag</strong>
                {engpass.vorschlag}
                {engpass.termin && <span className="leise"> · {engpass.termin}</span>}
              </div>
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
        </section>
      </div>

      {zeitraum === 'tage' ? (
        <>
          <section className="karte" aria-label="Verlauf der nächsten 90 Tage">
            <div className="karte__kopf">
              <h2 className="karte__titel">{bereich.titel}, nächste 90 Tage</h2>
              <span className="legende">
                <span>
                  <i /> {daten.sicher_titel}
                </span>
                <span>
                  <i className="legende--real" /> {daten.real_titel}
                </span>
                {bereich.diagramm.grenze && (
                  <span>
                    <i className="legende--grenze" /> {bereich.diagramm.grenze_titel} {bereich.diagramm.grenze.text}
                  </span>
                )}
              </span>
              <button
                type="button"
                className="knopf knopf--klein"
                aria-expanded={tabelle}
                onClick={() => setTabelle(!tabelle)}
              >
                {tabelle ? 'Tabelle ausblenden' : 'Als Tabelle zeigen'}
              </button>
            </div>
            <Diagramm bereich={bereich} sicherTitel={daten.sicher_titel} realTitel={daten.real_titel} />
            {tabelle && (
              <div className="vorschau-kasten-hoch" tabIndex={0} aria-label="Tageswerte als Tabelle">
                <table className="vorschau-tabelle">
                  <thead>
                    <tr>
                      <th scope="col">Tag</th>
                      <th scope="col" className="rechts">
                        {daten.sicher_titel}
                      </th>
                      <th scope="col" className="rechts">
                        {daten.real_titel}
                      </th>
                    </tr>
                  </thead>
                  <tbody>
                    {bereich.tage.map((tag) => (
                      <tr key={tag.datum}>
                        <th scope="row" className="zahl">
                          {tag.datum}
                        </th>
                        <td className="rechts zahl">{tag.sicher.text}</td>
                        <td className="rechts zahl">{tag.real.text}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            )}
          </section>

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
        </>
      ) : (
        <section className="karte schiebekasten" aria-label="Stände am Monatsende für 12 Monate">
          <div className="karte__kopf">
            <h2 className="karte__titel">{bereich.titel}, Stand am Monatsende</h2>
          </div>
          <table className="vorschau-tabelle vorschau-tabelle--eng">
            <thead>
              <tr>
                <th scope="col">Monat</th>
                <th scope="col">Stichtag</th>
                <th scope="col" className="rechts">
                  {daten.sicher_titel}
                </th>
                <th scope="col" className="rechts">
                  {daten.real_titel}
                </th>
              </tr>
            </thead>
            <tbody>
              {bereich.monate.map((monat) => (
                <tr key={monat.stichtag}>
                  <th scope="row">{monat.monat}</th>
                  <td className="zahl leise">{monat.stichtag}</td>
                  <td className="rechts zahl fett">{monat.sicher.text}</td>
                  <td className="rechts zahl">{monat.real.text}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </section>
      )}
      <p className="vorschau-fuss" style={{ borderTop: 0, padding: '0 2px' }}>
        {daten.hinweis}
      </p>
      {weg && <RechenwegPanel titel={weg.titel} kennzahlen={[weg]} onSchliessen={() => setWeg(null)} />}
    </>
  );
}
