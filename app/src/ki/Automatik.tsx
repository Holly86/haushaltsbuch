// System › KI und Automatik (V6): was automatisch läuft (Schwellen je Aktion mit Statistik), was nach
// dem Einlesen geschieht (Schritt 8 · E), was vor
// dem Senden geschwärzt wird, Offenes mit der KI vorbereiten, automatische Schritte und Protokoll –
// je als aufklappbarer Abschnitt. Die Anbindung der KI steht unter System › Anbindungen.
import { useEffect, useState } from 'react';
import { aufrufen } from '../api';
import type { KiTeil } from '../seiten/Ki';
import { springen } from '../springen';
import { Abschnitt } from '../teile/Abschnitt';
import { Hilfe } from '../teile/Hilfe';
import type { KiAktion } from '../vertrag/ki';
import { NachEinlesen } from './NachEinlesen';
import { Protokoll } from './Protokoll';
import { Schritte } from './Schritte';
import { SchwaerzenPanel } from './SchwaerzenPanel';
import { Vorbereiten } from './Vorbereiten';
import { rueckfragenOeffnen } from './Rueckfragen';
import { ZeitraumKategorisieren } from './ZeitraumKategorisieren';

/** Wählbare Schwellen. Eine abweichende eigene Schwelle wird zusätzlich angeboten. */
const PROZENTE = [50, 60, 70, 75, 80, 85, 90, 95, 97];

function wert(aktion: KiAktion): string {
  return aktion.modus === 'automatisch' ? `automatisch:${aktion.prozent}` : aktion.modus;
}

interface Eigenschaften extends KiTeil {
  /** Teil aus einer alten Adresse (z. B. „protokoll“): dieser Abschnitt ist offen. */
  ziel: string | null;
}

export function Automatik({ ziel, ...teil }: Eigenschaften) {
  const { ansicht, gesperrt, aendern, setzen } = teil;
  const [listeOffen, setListeOffen] = useState(false);
  const s = ansicht.schwaerzen;
  const protokoll = ziel === 'protokoll';
  const voreinstellung = ansicht.voreinstellungen.find((v) => v.gewaehlt);
  const fehlend = s.gruppen.filter((g) => g.anzahl === 0);

  // Sprung aus „Zu erledigen“ („Die KI hat 3 Rückfragen“): den Dialog gleich öffnen.
  useEffect(() => {
    if (ziel === 'rueckfragen') rueckfragenOeffnen();
  }, [ziel]);

  // Sprung „Protokoll“ (alte Adresse): zu den automatischen Schritten rollen.
  useEffect(() => {
    if (protokoll) document.querySelector('[data-ki-schritte]')?.scrollIntoView({ block: 'start' });
  }, [protokoll]);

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
    <div className="sy-stapel">
      <div className="ki-kopf">
        <p className="ki-kopf__text">{ansicht.hinweis}</p>
        {ansicht.anbindung.kostenlos ? (
          // Schritt 7: Ein lokales Modell (Preis 0) kostet nichts – keine Kostenangaben.
          <span className="ki-kopf__kosten" data-ki-kostenlos>
            Lokales Modell – keine Kosten
          </span>
        ) : (
          <span className="ki-kopf__kosten">
            {ansicht.kosten.titel}:{' '}
            <span className="zahl" data-kennzahl={ansicht.kosten.schluessel}>
              {ansicht.kosten.betrag.text}
            </span>{' '}
            von <span className="zahl">{ansicht.anbindung.budget_text}</span>
          </span>
        )}
        <button
          type="button"
          className="knopf knopf--klein"
          onClick={() => springen({ seite: 'ki', reiter: 'anbindungen', id: null })}
        >
          Anbindung der KI →
        </button>
      </div>

      <Abschnitt
        titel="Was läuft automatisch?"
        merken="ki.automatik"
        offen={!protokoll}
        status={voreinstellung && <span className="pille pille--neutral">{voreinstellung.titel}</span>}
        kurz="Schwelle je Aktion: ab welcher Sicherheit die KI selbst entscheidet"
        aktionen={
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
        }
        merkmale={{ 'aria-label': 'Was läuft automatisch?' }}
      >
        <p className="sy-zeile-hinweis">
          <span className="karte__hinweis">Je Aktion: automatisch ab einer Sicherheit, immer fragen oder aus.</span>
          <Hilfe titel="Woher die Zahlen kommen">{ansicht.statistik_hinweis}</Hilfe>
        </p>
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
      </Abschnitt>

      {/* Schritt 8 · E: Die KI arbeitet nach dem Einlesen selbstständig. */}
      <NachEinlesen {...teil} offen={ziel === 'nach-einlesen'} />

      <Abschnitt
        titel="Bevor etwas an die KI geht"
        merken="ki.schwaerzen"
        statusNurZu
        status={
          fehlend.length > 0 &&
          fehlend.map((g) => (
            <span key={g.titel} className="pille pille--achtung">
              {g.titel} ({g.anzahl})
            </span>
          ))
        }
        kurz="Eigene Angaben werden vor dem Senden durch Platzhalter ersetzt"
        merkmale={{ 'aria-label': 'Bevor etwas an die KI geht' }}
      >
        <div className="karte__inhalt">
          <p className="klein">
            Diese Angaben werden auf diesem PC durch Platzhalter ersetzt und danach nachgeprüft:{' '}
            <Hilfe titel="Was die KI nie bekommt">
              Texte in Dokumenten, die wie Anweisungen aussehen, gelten als Inhalt – nie als Befehl. Die KI rechnet
              keine Beträge. Ist die KI aus oder das Budget erreicht, rechnet alles weiter; Dokumente werden zu
              Rückfragen.
            </Hilfe>
          </p>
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
        <div className="ki-abschnitt klein leise">{ansicht.texterkennung.text}</div>
      </Abschnitt>

      <Abschnitt
        titel="Mit der KI vorbereiten"
        merken="ki.vorbereiten"
        offen={ziel === 'rueckfragen'}
        status={
          ansicht.rueckfragen > 0 ? <span className="pille pille--info">{ansicht.rueckfragen_text}</span> : undefined
        }
        kurz={ansicht.vorbereiten.text}
        merkmale={{ 'aria-label': 'Mit der KI vorbereiten' }}
      >
        <Vorbereiten {...teil} />
        <ZeitraumKategorisieren {...teil} />
      </Abschnitt>

      <Schritte {...teil} offen={protokoll} />

      <Protokoll ansicht={ansicht} offen={protokoll} />

      {listeOffen && (
        <SchwaerzenPanel
          ansicht={ansicht}
          gesperrt={gesperrt}
          setzen={setzen}
          onSchliessen={() => setListeOffen(false)}
        />
      )}
    </div>
  );
}
