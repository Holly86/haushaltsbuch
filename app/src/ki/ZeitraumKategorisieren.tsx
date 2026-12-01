// T3 · „Zeitraum kategorisieren“: Buchungen ohne (oder nur mit vorgeschlagener) Kategorie gesammelt
// in einem Auftrag an die KI. Die Kostenschätzung kommt vorher aus dem Kern; das Ergebnis richtet
// sich nach der Schwelle für „Kategorie vergeben“.
import { useEffect, useState } from 'react';
import { aufrufen, fehlertext } from '../api';
import { datenGeaendert } from '../ansicht';
import type { KiTeil } from '../seiten/Ki';
import type { KiMeldung, KiSchaetzung } from '../vertrag/ki';
import './schritte.css';

export function ZeitraumKategorisieren({ ansicht, gesperrt, aendern }: KiTeil) {
  const [von, setVon] = useState('');
  const [bis, setBis] = useState('');
  const [mitVorschlaegen, setMitVorschlaegen] = useState(true);
  const [schaetzung, setSchaetzung] = useState<KiSchaetzung>(ansicht.zeitraum);
  const [fehler, setFehler] = useState<string | null>(null);
  const [lauf, setLauf] = useState<KiMeldung | null>(null);

  // Die Schätzung kommt aus dem Kern – neu bei jeder Änderung des Zeitraums und nach jedem Lauf.
  useEffect(() => {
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
            <input
              className="eingabe"
              type="date"
              value={von}
              disabled={gesperrt}
              onChange={(e) => setVon(e.target.value)}
            />
          </label>
          <label className="feld">
            Bis
            <input
              className="eingabe"
              type="date"
              value={bis}
              disabled={gesperrt}
              onChange={(e) => setBis(e.target.value)}
            />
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
