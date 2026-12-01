// Reiter „Automatik und Datenschutz“: Schwellen je Aktion mit Statistik, und was vor dem Senden geschwärzt wird.
import { useState } from 'react';
import { aufrufen } from '../api';
import type { KiTeil } from '../seiten/Ki';
import type { KiAktion } from '../vertrag/ki';
import { SchwaerzenPanel } from './SchwaerzenPanel';
import { Vorbereiten } from './Vorbereiten';

/** Wählbare Schwellen. Eine abweichende eigene Schwelle wird zusätzlich angeboten. */
const PROZENTE = [80, 85, 90, 95, 97];

function wert(aktion: KiAktion): string {
  return aktion.modus === 'automatisch' ? `automatisch:${aktion.prozent}` : aktion.modus;
}

export function Automatik({ ansicht, gesperrt, aendern, setzen }: KiTeil) {
  const [listeOffen, setListeOffen] = useState(false);
  const s = ansicht.schwaerzen;

  const schwelleSetzen = (aktion: KiAktion, auswahl: string) => {
    const [modus, prozent] = auswahl.split(':');
    return aendern(() =>
      aufrufen('ki_schwelle_setzen', {
        aktion: aktion.kennung,
        modus: modus as KiAktion['modus'],
        prozent: prozent ? Number(prozent) : aktion.prozent,
      }),
    );
  };

  return (
    <div className="spalten">
      <div className="spalten__breit">
        <section className="karte" aria-label="Was läuft automatisch?">
          <div className="karte__kopf">
            <h2 className="karte__titel">Was läuft automatisch?</h2>
            <div className="ki-wahl" role="group" aria-label="Voreinstellung">
              {ansicht.voreinstellungen.map((v) => (
                <button
                  key={v.kennung}
                  type="button"
                  className="ki-wahl__knopf"
                  aria-pressed={v.gewaehlt}
                  title={v.text}
                  disabled={gesperrt}
                  onClick={() => aendern(() => aufrufen('ki_voreinstellung_waehlen', { kennung: v.kennung }))}
                >
                  {v.titel}
                </button>
              ))}
            </div>
          </div>
          <div className="schiebekasten">
            <table className="ki-tabelle">
              <thead>
                <tr>
                  <th scope="col">Aktion</th>
                  <th scope="col">Einstellung</th>
                  <th scope="col" className="rechts">
                    automatisch
                  </th>
                  <th scope="col" className="rechts">
                    gefragt
                  </th>
                  <th scope="col" className="rechts">
                    korrigiert
                  </th>
                </tr>
              </thead>
              <tbody>
                {ansicht.aktionen.map((a) => (
                  <tr key={a.kennung} data-aktion={a.kennung}>
                    <td className="ki-tabelle__name">
                      {a.titel}
                      {!a.angeschlossen && <span className="ki-tabelle__notiz">noch ohne Wirkung – folgt</span>}
                    </td>
                    <td>
                      <select
                        className="auswahl"
                        aria-label={`Einstellung für ${a.titel}`}
                        value={wert(a)}
                        disabled={gesperrt}
                        onChange={(e) => schwelleSetzen(a, e.target.value)}
                      >
                        {(PROZENTE.includes(a.prozent) ? PROZENTE : [...PROZENTE, a.prozent].sort((x, y) => x - y)).map(
                          (p) => (
                            <option key={p} value={`automatisch:${p}`}>
                              automatisch ab {p} %
                            </option>
                          ),
                        )}
                        <option value="fragen">immer fragen</option>
                        <option value="aus">aus</option>
                      </select>
                    </td>
                    <td className="rechts zahl">{a.automatisch}</td>
                    <td className="rechts zahl">{a.gefragt}</td>
                    <td className={`rechts zahl${a.auffaellig ? ' ki-auffaellig' : ''}`}>{a.korrigiert}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
          <p className="tabelle__fuss" style={{ paddingTop: 12 }}>
            {ansicht.statistik_hinweis}
          </p>
        </section>
        <Vorbereiten ansicht={ansicht} gesperrt={gesperrt} aendern={aendern} setzen={setzen} />
      </div>

      <div className="spalten__schmal">
        <section className="karte" aria-label="Bevor etwas an die KI geht">
          <div className="karte__kopf">
            <h2 className="karte__titel">Bevor etwas an die KI geht</h2>
          </div>
          <div className="karte__inhalt">
            <p className="klein">Diese Angaben werden auf diesem PC durch Platzhalter ersetzt und danach nachgeprüft:</p>
            <div className="ki-marken">
              {s.gruppen.map((g) => (
                <span key={g.titel} className={`pille pille--${g.anzahl > 0 ? 'neutral' : 'achtung'}`}>
                  {g.titel} ({g.anzahl})
                </span>
              ))}
            </div>
            <button type="button" className="knopf" aria-expanded={listeOffen} onClick={() => setListeOffen(true)}>
              Liste bearbeiten und ausprobieren
            </button>
          </div>
          <div className="ki-abschnitt">
            <fieldset className="ki-optionen" disabled={gesperrt}>
              <legend>Wenn das Schwärzen nicht sicher gelingt</legend>
              {s.fallbacks.map((f) => (
                <label key={f.kennung} className="ki-option">
                  <input
                    type="radio"
                    name="ki-fallback"
                    checked={f.gewaehlt}
                    onChange={() => setzen('ki.schwaerzen_fallback', f.kennung)}
                  />
                  <span>
                    <strong>{f.titel}</strong> – {f.text}
                  </span>
                </label>
              ))}
            </fieldset>
          </div>
          <div className="ki-abschnitt klein leise">
            Texte in Dokumenten, die wie Anweisungen aussehen, gelten als Inhalt – nie als Befehl. Die KI rechnet keine
            Beträge. Ist die KI aus oder das Budget erreicht, rechnet alles weiter; Dokumente werden zu Rückfragen.
            <br />
            {ansicht.texterkennung.text}
          </div>
        </section>
      </div>

      {listeOffen && (
        <SchwaerzenPanel ansicht={ansicht} gesperrt={gesperrt} setzen={setzen} onSchliessen={() => setListeOffen(false)} />
      )}
    </div>
  );
}
