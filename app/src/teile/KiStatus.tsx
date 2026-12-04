// Schritt 7 · K: Statusanzeige für Arbeiten der KI (unten rechts, über den Meldungen).
// Zeigt Titel, Schritt („Auftrag 2 von 9 · 3 Gegenparteien“), die hochlaufende Wartezeit („Das Modell antwortet seit
// 34 s“), einen Balken und „Abbrechen“. Am Ende eine Meldung mit dem Ergebnis aus dem Kern; hat die
// KI Rückfragen, öffnet sich der Dialog dazu. Alle Texte und die Balkenbreite kommen fertig aus dem
// Kern (im Programm als Ereignis `ki-arbeit`, in der Vorschau als `hhb-ki-arbeit`).
// Schritt 8 · E: Auch der Lauf nach dem Einlesen erscheint hier; seine Meldung trägt einen Sprung
// zu den Zuordnungen der KI.
// Hier liegt auch der Dialog „Rückfragen der KI“ – einmal im Programmrahmen, von überall zu öffnen.
import { useCallback, useEffect, useState } from 'react';
import { aufrufen, fehlertext, imProgramm } from '../api';
import { datenGeaendert } from '../ansicht';
import { Rueckfragen, RUECKFRAGEN_EREIGNIS } from '../ki/Rueckfragen';
import { zuordnungenAnsehen } from '../ki/zuordnungenAnsehen';
import '../ki/kistatus.css';
import type { KiArbeitAnzeige, KiArbeitEnde, KiArbeitMeldung } from '../vertrag/ki';
import { melden } from './Meldungen';

/** Ereignis der Vorschau (im Programm kommt dasselbe vom Programmfenster als `ki-arbeit`). */
const VORSCHAU_EREIGNIS = 'hhb-ki-arbeit';
/** Teilt allen Seiten mit, ob gerade eine Arbeit der KI läuft (z. B. für „Jetzt kategorisieren“). */
export const KI_LAEUFT_EREIGNIS = 'hhb-ki-laeuft';
/** Das Ende der letzten Arbeit (Ergebnissatz aus dem Kern) – die Seite zeigt ihn dauerhaft an. */
export const KI_ERGEBNIS_EREIGNIS = 'hhb-ki-ergebnis';
/**
 * Schritt 7 · V: der laufende Stand (oder null am Ende) für Stellen, die ihn selbst zeigen – z. B. ein
 * offener Dialog, über dem die Statusanzeige unten rechts nicht zu sehen ist.
 */
export const KI_STAND_EREIGNIS = 'hhb-ki-stand';
let letztesEnde: KiArbeitEnde | null = null;

/** Das Ergebnis der letzten Arbeit in diesem Programmlauf (oder keines). */
export function letztesErgebnis(): KiArbeitEnde | null {
  return letztesEnde;
}

export function KiStatus() {
  const [anzeige, setAnzeige] = useState<KiArbeitAnzeige | null>(null);
  const [rueckfragenOffen, setRueckfragenOffen] = useState(false);
  const [fehler, setFehler] = useState<string | null>(null);

  const verarbeiten = useCallback((m: KiArbeitMeldung) => {
    window.dispatchEvent(new CustomEvent<boolean>(KI_LAEUFT_EREIGNIS, { detail: m.laeuft }));
    window.dispatchEvent(new CustomEvent<KiArbeitAnzeige | null>(KI_STAND_EREIGNIS, { detail: m.laeuft ? m.anzeige : null }));
    if (m.laeuft) {
      setAnzeige(m.anzeige);
      return;
    }
    setAnzeige(null);
    setFehler(null);
    datenGeaendert();
    const ende = m.ende;
    if (!ende) return;
    letztesEnde = ende;
    window.dispatchEvent(new CustomEvent<KiArbeitEnde>(KI_ERGEBNIS_EREIGNIS, { detail: ende }));
    // Die Meldung trägt den ganzen Satz (auch, warum etwas offen bleibt); hat die KI Rückfragen,
    // öffnet sich gleich der Dialog dazu.
    // Schritt 8 · E: Mit Sprung „12 Zuordnungen der KI ansehen →“ (Geld › Buchungen, Herkunft „von der KI“).
    const sprung = m.sprung ?? null;
    melden(
      ende.text,
      ende.ton === 'achtung' ? 'hinweis' : 'gut',
      sprung ? { text: `${sprung.text} →`, tun: () => zuordnungenAnsehen(sprung) } : undefined,
    );
    if (ende.rueckfragen > 0) setRueckfragenOffen(true);
  }, []);

  // Ereignisse hören: im Programm vom Programmfenster, in der Vorschau aus dem Browser.
  useEffect(() => {
    const vorschau = (e: Event) => verarbeiten((e as CustomEvent<KiArbeitMeldung>).detail);
    window.addEventListener(VORSCHAU_EREIGNIS, vorschau);
    let weg: (() => void) | undefined;
    let beendet = false;
    if (imProgramm) {
      void import('@tauri-apps/api/event').then(({ listen }) =>
        listen<KiArbeitMeldung>('ki-arbeit', (e) => verarbeiten(e.payload)).then((ab) => {
          if (beendet) ab();
          else weg = ab;
        }),
      );
    }
    // Läuft schon etwas (z. B. nach dem Neuladen der Oberfläche)?
    aufrufen('ki_arbeit_stand')
      .then((a) => {
        if (a) verarbeiten({ laeuft: true, anzeige: a, ende: null });
      })
      .catch(() => {
        // ohne offenen Haushalt: nichts
      });
    return () => {
      beendet = true;
      window.removeEventListener(VORSCHAU_EREIGNIS, vorschau);
      weg?.();
    };
  }, [verarbeiten]);

  // Rückfragen von überall öffnen (Zu erledigen, KI und Automatik, Meldung).
  useEffect(() => {
    const oeffnen = () => setRueckfragenOffen(true);
    window.addEventListener(RUECKFRAGEN_EREIGNIS, oeffnen);
    return () => window.removeEventListener(RUECKFRAGEN_EREIGNIS, oeffnen);
  }, []);

  // Schritt 8 · E: Ein Lauf nach dem Einlesen beginnt, während unten rechts noch „Im Eingang“ steht –
  // dann sitzt die Statusanzeige darüber statt darauf (nachgemessen, solange sie zu sehen ist).
  const [ueber, setUeber] = useState<number | null>(null);
  useEffect(() => {
    if (!anzeige) return;
    const messen = () => {
      const panel = document.querySelector<HTMLElement>('[data-eingangsmeldung]');
      const r = panel?.getBoundingClientRect();
      const neu = r && r.height > 0 ? Math.round(window.innerHeight - r.top + 8) : null;
      setUeber((alt) => (alt === neu ? alt : neu));
    };
    messen();
    const uhr = window.setInterval(messen, 400);
    return () => window.clearInterval(uhr);
  }, [anzeige]);

  const abbrechen = () => {
    aufrufen('ki_arbeit_abbrechen').catch((grund: unknown) => setFehler(fehlertext(grund)));
  };

  return (
    <>
      {anzeige && (
        <section
          className="ki-status"
          role="status"
          aria-live="polite"
          aria-label={`${anzeige.titel}: läuft`}
          data-ki-status
          data-wartet={anzeige.wartet_auf_ki ? 'ja' : 'nein'}
          style={ueber === null ? undefined : { bottom: `${ueber}px` }}
        >
          <div className="ki-status__kopf">
            <span className="ki-status__kreisel" aria-hidden="true" />
            <strong className="ki-status__titel">{anzeige.titel}</strong>
            {anzeige.zaehler && <span className="ki-status__zaehler">{anzeige.zaehler}</span>}
          </div>
          <div className="ki-status__schritt" data-ki-status-schritt>
            {anzeige.schritt}
          </div>
          {anzeige.wartezeit && (
            <div className="ki-status__warten" data-ki-status-warten>
              {anzeige.wartezeit}
            </div>
          )}
          <div
            className={`ki-status__balken${anzeige.prozent === null ? ' ki-status__balken--unbekannt' : ''}`}
            role="progressbar"
            aria-label="Fortschritt"
            aria-valuemin={0}
            aria-valuemax={100}
            aria-valuenow={anzeige.prozent ?? undefined}
            aria-valuetext={anzeige.zaehler || 'läuft'}
          >
            <span style={anzeige.prozent === null ? undefined : { width: `${anzeige.prozent}%` }} />
          </div>
          {fehler && <div className="ki-status__fehler">{fehler}</div>}
          <div className="ki-status__fuss">
            <button
              type="button"
              className="ki-status__knopf"
              disabled={anzeige.abbrechen_angefragt}
              onClick={abbrechen}
            >
              {anzeige.abbrechen_angefragt ? 'Wird abgebrochen …' : 'Abbrechen'}
            </button>
          </div>
        </section>
      )}
      {rueckfragenOffen && <Rueckfragen onSchliessen={() => setRueckfragenOffen(false)} />}
    </>
  );
}
