// AP2 · Eingang (docs/PLAN-SCHRITT-1.md). V3: oben Ablegen, darunter die Zeile „Quellen“
// (Bankabruf, Paperless, Ordner; Einzelheiten aufklappbar), dann die Dokumente dicht.
import { useEffect, useState } from 'react';
import { idAusAdresse } from '../springen';
import { datenGeaendert, useAnsicht } from '../ansicht';
import { aufrufen, fehlertext } from '../api';
import { dateienWaehlen } from '../eingang/meldungen';
import { Antworten } from '../aufgaben/Antworten';
import { Quellen } from '../eingang/Quellen';
import { ImportZuordnung } from '../teile/ImportZuordnung';
import type { DokumentZeile, EingangRueckfrage } from '../vertrag/eingang';
import '../eingang/eingang.css';

/** Hat dieser Teil schon Inhalt? Erst auf true setzen, wenn er fertig ist. */
export const VERFUEGBAR = true;

/** Alles, was reinkommt: ablegen, ansehen, Rückfragen beantworten. Gerechnet und gelesen wird im Kern. */
export function Eingang() {
  const { daten, fehler } = useAnsicht('eingang_ansicht');
  const [beschaeftigt, setBeschaeftigt] = useState(false);
  const [meldung, setMeldung] = useState<string | null>(null);

  // Sprung „→“ auf ein bestimmtes Dokument (?seite=eingang&id=…): hinscrollen und Fokus setzen.
  const [sprungId] = useState(idAusAdresse);
  useEffect(() => {
    if (sprungId === null || !daten) return;
    const zeile = document.querySelector<HTMLElement>(`[data-dokument="${sprungId}"]`);
    if (!zeile) return;
    zeile.setAttribute('tabindex', '-1');
    zeile.scrollIntoView({ block: 'center' });
    zeile.focus({ preventScroll: true });
  }, [sprungId, daten]);

  /** Führt einen Befehl aus, zeigt einen Fehler als Text und lädt danach alle Ansichten neu. */
  const ausfuehren = async (befehl: () => Promise<unknown>, neuLaden = true) => {
    setBeschaeftigt(true);
    setMeldung(null);
    try {
      await befehl();
    } catch (grund) {
      setMeldung(fehlertext(grund));
    } finally {
      setBeschaeftigt(false);
      if (neuLaden) datenGeaendert();
    }
  };

  const gesperrt = beschaeftigt || (daten?.nur_lesen ?? true);

  return (
    <>
      {(fehler ?? meldung) && (
        <div className="hinweis hinweis--fehler" role="alert">
          {fehler ?? meldung}
        </div>
      )}

      <section className="ablegefeld" aria-label="Dokument hinzufügen">
        <p className="ablegefeld__text">
          Dokumente, Kontoauszüge oder Exporte einfach ins Fenster ziehen – das geht auf jeder Seite.
        </p>
        <button
          type="button"
          className="knopf knopf--haupt"
          disabled={gesperrt}
          onClick={() => void ausfuehren(dateienWaehlen, false)}
        >
          Dateien wählen
        </button>
      </section>

      <Quellen />

      {daten && (
        <section className="karte" aria-label="Dokumente">
          <div className="karte__kopf">
            <h2 className="karte__titel">Dokumente</h2>
            <span className="leise klein">{daten.zusammenfassung}</span>
          </div>
          {daten.dokumente.length === 0 ? (
            <p className="karte__leer">Noch nichts im Eingang. Der erste Kontoauszug als PDF ist ein guter Anfang.</p>
          ) : (
            <ul className="dokumente">
              {daten.dokumente.map((zeile) => (
                <Dokument
                  key={zeile.id}
                  zeile={zeile}
                  gesperrt={gesperrt}
                  onAntwort={(frage, antwort) =>
                    void ausfuehren(() => aufrufen('eingang_antworten', { aufgabeId: frage.aufgabe_id, antwort }))
                  }
                  onErneut={() => void ausfuehren(() => aufrufen('eingang_erneut_versuchen', { dokumentId: zeile.id }))}
                  onOriginal={() =>
                    void ausfuehren(() => aufrufen('eingang_original_oeffnen', { dokumentId: zeile.id }), false)
                  }
                />
              ))}
            </ul>
          )}
        </section>
      )}
    </>
  );
}

interface DokumentEigenschaften {
  zeile: DokumentZeile;
  gesperrt: boolean;
  onAntwort: (frage: EingangRueckfrage, antwort: string) => void;
  onErneut: () => void;
  onOriginal: () => void;
}

function Dokument({ zeile, gesperrt, onAntwort, onErneut, onOriginal }: DokumentEigenschaften) {
  const titelId = `dokument-${zeile.id}`;
  return (
    <li className="dokument" data-dokument={zeile.id} aria-labelledby={titelId}>
      <div className="dokument__kopf">
        <div className="dokument__text">
          <span className="dokument__titel" id={titelId}>
            {zeile.titel}
          </span>
          <span className="dokument__unter">{zeile.unter}</span>
        </div>
        <span className={`pille pille--${zeile.pille.ton}`}>{zeile.pille.text}</span>
        <button type="button" className="knopf knopf--klein" onClick={onOriginal}>
          Original öffnen
        </button>
      </div>

      {zeile.ergebnis && <p className="dokument__ergebnis">{zeile.ergebnis}</p>}

      {zeile.rueckfragen.map((frage) => (
        <div
          key={frage.aufgabe_id}
          className={`rueckfrage${frage.wichtig ? ' rueckfrage--wichtig' : ''}`}
          role="group"
          aria-label={`Rückfrage zu ${zeile.titel}`}
        >
          <p className="rueckfrage__frage">{frage.frage}</p>
          <div className="rueckfrage__antworten">
            <Antworten
              antworten={frage.antworten}
              gesperrt={gesperrt}
              klasse={() => 'knopf knopf--klein'}
              onAntwort={(kennung) => onAntwort(frage, kennung)}
            />
          </div>
        </div>
      ))}

      {zeile.spalten_zuordnen && <ImportZuordnung dokumentId={zeile.id} onFertig={datenGeaendert} />}

      {zeile.erneut_moeglich && (
        <div className="dokument__fuss">
          <button type="button" className="knopf knopf--klein" disabled={gesperrt} onClick={onErneut}>
            Noch einmal versuchen
          </button>
        </div>
      )}
    </li>
  );
}
