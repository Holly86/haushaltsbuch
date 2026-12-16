// „Kategorien vergeben“ (Schritt 7 · K, vorher T3 „Zeitraum kategorisieren“): Buchungen ohne (oder
// nur mit vorgeschlagener) Kategorie zuordnen – erst das eingebaute Händlerwissen, dann die KI je
// Gegenpartei in kleinen Aufträgen. Die Schätzung kommt vorher aus dem Kern. Der Lauf arbeitet im
// Hintergrund; Fortschritt, Wartezeit und „Abbrechen“ zeigt die Statusanzeige unten rechts, das
// Ergebnis eine Meldung. Hier stehen außerdem die Rückfragen der KI, die von ihr angelegten
// Kategorien (zurücknehmbar) und die Einstellungen dieses Laufs.
import { useEffect, useState } from 'react';
import { aufrufen, fehlertext } from '../api';
import { EinstellungAmOrt } from '../einstellungen/EinstellungAmOrt';
import type { KiTeil } from '../seiten/Ki';
import { DatumFeld } from '../teile/DatumFeld';
import { Hilfe } from '../teile/Hilfe';
import { KI_ERGEBNIS_EREIGNIS, KI_LAEUFT_EREIGNIS, letztesErgebnis } from '../teile/KiStatus';
import { melden } from '../teile/Meldungen';
import type { KiArbeitEnde, KiSchaetzung } from '../vertrag/ki';
import './kistatus.css';
import { rueckfragenOeffnen } from './Rueckfragen';
import './schritte.css';

/** Leer oder ein ganzes Datum „TT.MM.JJJJ“ (geprüft wird im Kern). */
const vollstaendig = (text: string) => text.trim() === '' || /^\d{1,2}\.\d{1,2}\.\d{4}$/.test(text.trim());

export function ZeitraumKategorisieren({ ansicht, gesperrt, aendern }: KiTeil) {
  const [von, setVon] = useState('');
  const [bis, setBis] = useState('');
  const [mitVorschlaegen, setMitVorschlaegen] = useState(true);
  const [schaetzung, setSchaetzung] = useState<KiSchaetzung>(ansicht.zeitraum);
  const [fehler, setFehler] = useState<string | null>(null);
  const [laeuft, setLaeuft] = useState(false);
  const [startFehler, setStartFehler] = useState<string | null>(null);
  const [ergebnis, setErgebnis] = useState<KiArbeitEnde | null>(letztesErgebnis);

  // Das Ergebnis des letzten Laufs bleibt hier stehen (die Meldung verschwindet nach Sekunden).
  useEffect(() => {
    const neu = (e: Event) => setErgebnis((e as CustomEvent<KiArbeitEnde>).detail);
    window.addEventListener(KI_ERGEBNIS_EREIGNIS, neu);
    return () => window.removeEventListener(KI_ERGEBNIS_EREIGNIS, neu);
  }, []);

  // Läuft gerade eine Arbeit der KI? (Meldet die Statusanzeige.)
  useEffect(() => {
    const neu = (e: Event) => setLaeuft((e as CustomEvent<boolean>).detail);
    window.addEventListener(KI_LAEUFT_EREIGNIS, neu);
    aufrufen('ki_arbeit_stand')
      .then((a) => setLaeuft(a !== null))
      .catch(() => undefined);
    return () => window.removeEventListener(KI_LAEUFT_EREIGNIS, neu);
  }, []);

  // Die Schätzung kommt aus dem Kern – neu bei jeder Änderung des Zeitraums und nach jedem Lauf.
  useEffect(() => {
    // Erst fragen, wenn ein getipptes Datum vollständig ist (sonst meldete der Kern bei jedem Zeichen einen Fehler).
    if (!vollstaendig(von) || !vollstaendig(bis)) return;
    let aktuell = true;
    aufrufen('ki_zeitraum_schaetzen', { von: von || null, bis: bis || null, mitVorschlaegen })
      .then((s) => {
        if (aktuell) {
          setSchaetzung(s);
          setFehler(null);
        }
      })
      .catch((grund: unknown) => {
        if (aktuell) setFehler(fehlertext(grund));
      });
    return () => {
      aktuell = false;
    };
  }, [von, bis, mitVorschlaegen, ansicht, laeuft]);

  const starten = () => {
    setStartFehler(null);
    aufrufen('ki_zeitraum_kategorisieren', { von: von || null, bis: bis || null, mitVorschlaegen })
      .then(() => setLaeuft(true))
      .catch((grund: unknown) => setStartFehler(fehlertext(grund)));
  };

  const zuruecknehmen = (id: number) =>
    aendern(async () => {
      const antwort = await aufrufen('ki_neue_kategorie_zuruecknehmen', { id });
      melden(antwort.ergebnis.text);
      return antwort.ansicht;
    });

  return (
    <section className="ki-teil" aria-label="Zeitraum kategorisieren" data-ki-zeitraum>
      <h3 className="ki-teil__titel">
        Kategorien vergeben{' '}
        <Hilfe titel="Wie Kategorien vergeben werden">
          Zuerst gelten Ihre Regeln und erkannte Umbuchungen, dann das eingebaute Händlerwissen (Tankstellen,
          Supermärkte, Drogerien, Streaming, Mobilfunk …) – ganz ohne KI. Was danach offen ist, geht je Gegenpartei an
          die KI. Sie wählt aus Ihren Kategorien, legt bei Bedarf eine neue Unterkategorie an oder stellt eine Rückfrage.
          Was von Hand oder per Regel zugeordnet ist, bleibt unberührt. Jede Zuordnung der KI ist in der Buchung als
          „von der KI“ erkennbar und mit einem Klick änderbar.
        </Hilfe>
      </h3>
      <div className="karte__inhalt ki-felder">
        <p className="klein">{ansicht.ohne_kategorie_text}</p>
        <div className="ki-paar">
          <label className="feld">
            Von (leer = alle)
            <DatumFeld wert={von} disabled={gesperrt} onWert={setVon} />
          </label>
          <label className="feld">
            Bis
            <DatumFeld wert={bis} disabled={gesperrt} onWert={setBis} />
          </label>
        </div>
        <label className="ki-haken">
          <input
            type="checkbox"
            checked={mitVorschlaegen}
            disabled={gesperrt}
            onChange={(e) => setMitVorschlaegen(e.target.checked)}
          />
          <span>Auch Buchungen mit unbestätigtem Vorschlag</span>
        </label>
        {fehler ? (
          <div className="hinweis hinweis--fehler" role="alert">
            {fehler}
          </div>
        ) : (
          <div className="hinweis hinweis--info" data-ki-schaetzung>
            {schaetzung.text}
          </div>
        )}
        {startFehler && (
          <div className="hinweis hinweis--fehler" role="alert">
            {startFehler}
          </div>
        )}
        <div className="ki-zeile">
          <button
            type="button"
            className="knopf"
            disabled={gesperrt || laeuft || !schaetzung.moeglich || fehler !== null}
            onClick={starten}
          >
            Jetzt kategorisieren
          </button>
          {laeuft && (
            <span className="klein leise" data-ki-lauf>
              Läuft – Fortschritt und „Abbrechen“ unten rechts. Die anderen Seiten bleiben benutzbar.
            </span>
          )}
        </div>

        {ergebnis && !laeuft && (
          <div className={`hinweis hinweis--${ergebnis.ton}`} role="status" data-ki-ergebnis>
            {ergebnis.text}
          </div>
        )}

        <div className="ki-zeile" data-ki-rueckfragen-zeile>
          <span className={`pille pille--${ansicht.rueckfragen > 0 ? 'info' : 'neutral'}`}>{ansicht.rueckfragen_text}</span>
          {ansicht.rueckfragen > 0 && (
            <button type="button" className="knopf knopf--klein" disabled={gesperrt} onClick={rueckfragenOeffnen}>
              Rückfragen beantworten …
            </button>
          )}
        </div>

        {ansicht.neue_kategorien.length > 0 && (
          <div data-ki-neue-kategorien>
            <p className="klein">Von der KI angelegt (zurücknehmbar):</p>
            <ul className="ki-neu">
              {ansicht.neue_kategorien.map((k) => (
                <li key={k.id}>
                  <span className="ki-neu__pfad">
                    {k.pfad} <span className="pille pille--info">von der KI angelegt</span>
                  </span>
                  <span className="klein leise">{k.umfang}</span>
                  <button
                    type="button"
                    className="knopf knopf--klein"
                    disabled={gesperrt}
                    onClick={() => void zuruecknehmen(k.id)}
                  >
                    Zurücknehmen<span className="nur-vorlesen"> {k.pfad}</span>
                  </button>
                </li>
              ))}
            </ul>
          </div>
        )}

        {/* Einstellungen dieses Laufs, an ihrem Ort änderbar (ki.stapel_gruppen, ki.neue_kategorien).
            Schritt 10 · C: Für ein lokales Modell gilt eine eigene, größere Zahl (ki.stapel_gruppen_lokal);
            welche gilt, sagt der Kern. */}
        {ansicht.stapel_einstellung === 'ki.stapel_gruppen_lokal' ? (
          <EinstellungAmOrt
            ort="ki"
            schluessel="ki.stapel_gruppen_lokal"
            name="Gegenparteien je Auftrag (lokales Modell)"
          />
        ) : (
          <EinstellungAmOrt ort="ki" schluessel="ki.stapel_gruppen" name="Gegenparteien je Auftrag" />
        )}
        <EinstellungAmOrt ort="ki" schluessel="ki.neue_kategorien" name="KI darf Kategorien anlegen" />
      </div>
    </section>
  );
}
