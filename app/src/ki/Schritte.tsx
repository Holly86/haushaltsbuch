// T3 · Protokoll automatischer Schritte: was KI, Regeln und Automatik von selbst getan haben – je
// Eintrag „Zurücknehmen“, wo es fachlich geht, sonst der Grund. Korrigieren im Seitenpanel.
import { useState } from 'react';
import { aufrufen } from '../api';
import { datenGeaendert } from '../ansicht';
import { Rueckfrage } from '../plan/Rueckfrage';
import type { KiTeil } from '../seiten/Ki';
import { Abschnitt } from '../teile/Abschnitt';
import type { KiMeldung, KiSchrittZeile } from '../vertrag/ki';
import { KorrekturPanel } from './KorrekturPanel';
import './schritte.css';

/** Wählbare Zeiträume (Einstellung `ki.schritte_tage`, geprüft im Kern). */
const TAGE = ['30', '90', '180', '365'];

export function Schritte({ ansicht, gesperrt, aendern, setzen, offen = false }: KiTeil & { offen?: boolean }) {
  const s = ansicht.schritte;
  const [frage, setFrage] = useState<KiSchrittZeile | null>(null);
  const [panel, setPanel] = useState<KiSchrittZeile | null>(null);
  const [meldung, setMeldung] = useState<KiMeldung | null>(null);

  const zuruecknehmen = (z: KiSchrittZeile) =>
    aendern(async () => {
      setFrage(null);
      setMeldung(null);
      const antwort = await aufrufen('ki_zuruecknehmen', { schluessel: z.schluessel });
      setMeldung(antwort.ergebnis);
      datenGeaendert();
      return antwort.ansicht;
    });

  return (
    <Abschnitt
      titel="Automatische Schritte"
      merken={offen ? undefined : 'ki.schritte'}
      offen={offen}
      status={s.offen > 0 && <span className="pille pille--neutral">{s.offen} zurücknehmbar</span>}
      kurz="Was KI, Regeln und Automatik von selbst getan haben – mit „Zurücknehmen“"
      merkmale={{ 'aria-label': 'Automatische Schritte', 'data-ki-schritte': '' }}
    >
      <div className="karte__inhalt ki-schritte__kopf">
        <p className="klein leise">{s.hinweis}</p>
        <select
          className="auswahl"
          aria-label="Zeitraum des Protokolls"
          value={TAGE.includes(s.tage) ? s.tage : ''}
          disabled={gesperrt}
          onChange={(e) => void setzen('ki.schritte_tage', e.target.value)}
        >
          {!TAGE.includes(s.tage) && <option value="">letzte {s.tage} Tage</option>}
          {TAGE.map((t) => (
            <option key={t} value={t}>
              letzte {t} Tage
            </option>
          ))}
        </select>
      </div>
      {meldung && (
        <div className="karte__inhalt" style={{ paddingTop: 0 }}>
          <div className={`hinweis hinweis--${meldung.ton}`} role="status" data-ki-schritt-meldung>
            {meldung.text}
          </div>
        </div>
      )}
      {s.zeilen.length === 0 ? (
        <p className="karte__leer">In diesem Zeitraum ist nichts von selbst geschehen.</p>
      ) : (
        <div className="schiebekasten">
          <table className="ki-tabelle ki-schritte">
            <thead>
              <tr>
                <th scope="col">Tag</th>
                <th scope="col">Wer</th>
                <th scope="col">Was</th>
                <th scope="col">Stand</th>
                <th scope="col">Zurücknehmen</th>
              </tr>
            </thead>
            <tbody>
              {s.zeilen.map((z) => (
                <tr key={`${z.schluessel}·${z.zustand}`} data-schritt={z.schluessel}>
                  <td className="zahl">{z.tag}</td>
                  <td>{z.wer}</td>
                  <td className="ki-schritte__was">{z.was}</td>
                  <td>
                    <span className={`pille pille--${z.ton}`}>{z.zustand}</span>
                  </td>
                  <td className="ki-schritte__tun">
                    {z.knopf && (
                      <button
                        type="button"
                        className="knopf knopf--klein"
                        disabled={gesperrt}
                        onClick={() => setFrage(z)}
                      >
                        {z.knopf}
                      </button>
                    )}
                    {z.korrektur && (
                      <button
                        type="button"
                        className="knopf knopf--klein"
                        disabled={gesperrt}
                        onClick={() => setPanel(z)}
                      >
                        Angaben korrigieren
                      </button>
                    )}
                    {!z.knopf && z.grund && <span className="klein leise ki-schritte__grund">{z.grund}</span>}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
      {frage && (
        <Rueckfrage
          titel={`${frage.knopf}?`}
          text={`${frage.was}. Danach geschieht das nicht noch einmal von selbst${frage.wer === 'KI' ? ' und zählt in der Statistik als „korrigiert“' : ''}.`}
          ja={frage.knopf}
          onJa={() => void zuruecknehmen(frage)}
          onNein={() => setFrage(null)}
        />
      )}
      {panel?.korrektur && (
        <KorrekturPanel
          zeile={panel}
          gesperrt={gesperrt}
          aendern={aendern}
          onFertig={(m) => {
            setMeldung(m);
            setPanel(null);
          }}
          onSchliessen={() => setPanel(null)}
        />
      )}
    </Abschnitt>
  );
}
