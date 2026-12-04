// Schritt 8 · E: System › KI und Automatik › „Nach dem Einlesen“. Die Einstellung `ki.nach_einlesen`
// (passend zum Anbieter, automatisch, nur fragen, aus), was nach dem nächsten Einlesen geschieht
// und das Ergebnis des letzten Laufs mit Sprung zu den Zuordnungen der KI. Alle Sätze kommen fertig
// aus dem Kern (`kern::ki::nach_einlesen::ansicht`); der Lauf selbst erscheint unten rechts in der
// Statusanzeige.
import { useEffect, useRef } from 'react';
import type { KiTeil } from '../seiten/Ki';
import { springen } from '../springen';
import { Abschnitt } from '../teile/Abschnitt';
import { Hilfe } from '../teile/Hilfe';
import './kistatus.css';
import { zuordnungenAnsehen } from './zuordnungenAnsehen';

interface Eigenschaften extends KiTeil {
  /** Sprung aus „Zu erledigen“ („Einstellung ändern →“): Abschnitt offen und sichtbar. */
  offen: boolean;
}

export function NachEinlesen({ ansicht, gesperrt, setzen, offen }: Eigenschaften) {
  const n = ansicht.nach_einlesen;
  const bereit = ansicht.anbindung.bereit;
  const ort = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (offen) ort.current?.scrollIntoView({ block: 'start' });
  }, [offen]);

  return (
    <div ref={ort}>
      <Abschnitt
        titel="Nach dem Einlesen"
        merken={offen ? undefined : 'ki.nach_einlesen'}
        offen={offen}
        status={
          <span className={`pille pille--${bereit && n.modus !== 'aus' ? 'info' : 'neutral'}`} data-nach-einlesen-status>
            {n.status}
          </span>
        }
        kurz={
          n.letzter
            ? `Zuletzt am ${n.letzter.tag}${n.letzter.sprung ? ` · ${n.letzter.sprung.text}` : ''}`
            : 'Neue Buchungen ordnet die KI gleich nach dem Einlesen ein'
        }
        merkmale={{ 'aria-label': 'Nach dem Einlesen', 'data-nach-einlesen': '' }}
      >
        <div className="karte__inhalt ki-nach-einlesen">
          <p className="klein" data-nach-einlesen-text>
            {n.text}{' '}
            <Hilfe titel="Was nach dem Einlesen geschieht">
              Nach jedem Kontoauszug, Export oder Dokument aus dem beobachteten Ordner ordnen zuerst Ihre Regeln, frühere
              Zuordnungen und das eingebaute Händlerwissen zu – ohne KI. Die KI bekommt nur die neuen Buchungen, die danach
              noch ohne Kategorie sind, dazu neue Vertragsvorschläge. Was sicher genug ist, ordnet sie zu (Schwelle unter
              „Was läuft automatisch?“); bei Unklarem fragt sie in „Zu erledigen“ nach. Jede Zuordnung der KI trägt in den
              Buchungen das Zeichen „KI“ und lässt sich mit „Ändern“ korrigieren. Das Monatsbudget gilt. Angelegt wird nur,
              was Sie bestätigen.
            </Hilfe>
          </p>
          {n.wartend > 0 && (
            <div className="hinweis hinweis--info ki-nach-einlesen__wartend" data-nach-einlesen-wartend>
              {n.wartend === 1
                ? '1 neue Buchung wartet auf Ihre Antwort in „Zu erledigen“.'
                : `${n.wartend} neue Buchungen warten auf Ihre Antwort in „Zu erledigen“.`}{' '}
              <button
                type="button"
                className="knopf knopf--klein"
                onClick={() => springen({ seite: 'start', reiter: null, id: null })}
              >
                Zu erledigen <span aria-hidden="true">→</span>
              </button>
            </div>
          )}
        </div>
        <div className="ki-abschnitt">
          <fieldset className="ki-optionen" disabled={gesperrt}>
            <legend>Was nach dem Einlesen geschieht</legend>
            {n.wahl.map((w) => (
              <label key={w.kennung} className="ki-option">
                <input
                  type="radio"
                  name="ki-nach-einlesen"
                  checked={w.gewaehlt}
                  onChange={() => setzen('ki.nach_einlesen', w.kennung)}
                />
                <span>
                  <strong>{w.titel}</strong> – {w.text}
                </span>
              </label>
            ))}
          </fieldset>
        </div>
        {n.letzter && (
          <div className="ki-abschnitt ki-nach-einlesen__letzter" data-nach-einlesen-letzter>
            <p className="klein">
              <strong>Zuletzt am {n.letzter.tag}:</strong> {n.letzter.text}
            </p>
            {n.letzter.sprung && (
              <button
                type="button"
                className="knopf knopf--klein"
                onClick={() => n.letzter?.sprung && zuordnungenAnsehen(n.letzter.sprung)}
              >
                {n.letzter.sprung.text} <span aria-hidden="true">→</span>
              </button>
            )}
          </div>
        )}
      </Abschnitt>
    </div>
  );
}
