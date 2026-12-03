// T3 · „Zeitraum kategorisieren“: Buchungen ohne (oder nur mit vorgeschlagener) Kategorie gesammelt
// in einem Auftrag an die KI. Die Kostenschätzung kommt vorher aus dem Kern; das Ergebnis richtet
// sich nach der Schwelle für „Kategorie vergeben“.
import { useEffect, useState } from 'react';
import { aufrufen, fehlertext } from '../api';
import { datenGeaendert } from '../ansicht';
import type { KiTeil } from '../seiten/Ki';
import type { KiMeldung, KiSchaetzung } from '../vertrag/ki';
import './schritte.css';
import { DatumFeld } from '../teile/DatumFeld';

/** Leer oder ein ganzes Datum „TT.MM.JJJJ“ (geprüft wird im Kern). */
const vollstaendig = (text: string) => text.trim() === '' || /^\d{1,2}\.\d{1,2}\.\d{4}$/.test(text.trim());

export function ZeitraumKategorisieren({ ansicht, gesperrt, aendern }: KiTeil) {
  const [von, setVon] = useState('');
  const [bis, setBis] = useState('');
  const [mitVorschlaegen, setMitVorschlaegen] = useState(true);
  const [schaetzung, setSchaetzung] = useState<KiSchaetzung>(ansicht.zeitraum);
  const [fehler, setFehler] = useState<string | null>(null);
  const [lauf, setLauf] = useState<KiMeldung | null>(null);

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
  }, [von, bis, mitVorschlaegen, ansicht]);

  const starten = () =>
    aendern(async () => {
      setLauf(null);
      const antwort = await aufrufen('ki_zeitraum_kategorisieren', {
        von: von || null,
        bis: bis || null,
        mitVorschlaegen,
      });
      setLauf({ text: antwort.ergebnis.text, ton: antwort.ergebnis.ton });
      datenGeaendert();
      return antwort.ansicht;
    });

  return (
    <section className="ki-teil" aria-label="Zeitraum kategorisieren" data-ki-zeitraum>
      <h3 className="ki-teil__titel">Zeitraum kategorisieren</h3>
      <div className="karte__inhalt ki-felder">
        <p className="klein">
          {ansicht.ohne_kategorie_text} Die Buchungen gehen gesammelt in einem Auftrag an die KI. Sie wählt nur aus
          Ihren Kategorien; was von Hand oder per Regel zugeordnet ist, bleibt unberührt.
        </p>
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
        <div className="ki-zeile">
          <button
            type="button"
            className="knopf"
            disabled={gesperrt || !schaetzung.moeglich || fehler !== null}
            onClick={() => void starten()}
          >
            Jetzt kategorisieren
          </button>
        </div>
        {lauf && (
          <div className={`hinweis hinweis--${lauf.ton}`} role="status" data-ki-lauf>
            {lauf.text}
          </div>
        )}
      </div>
    </section>
  );
}
