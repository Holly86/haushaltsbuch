// U3 · Beobachteter Ordner (docs/PLAN-SCHRITT-5.md). Nur dieses Arbeitspaket ändert diese Datei.
// Reiter KI und Automatik › Ordner: Ordner wählen, einschalten, Abstand, Stand.
// Die Seite zeigt nur an: Jeder Satz kommt fertig aus dem Kern (kern::ordner::ansicht).
import { useEffect, useState } from 'react';
import { aufrufen, fehlertext } from '../api';
import { datenGeaendert, useAnsicht } from '../ansicht';
import { Rueckfrage } from '../plan/Rueckfrage';
import type { OrdnerAnsicht, OrdnerMeldung } from '../vertrag/ordner';
import './ordner.css';

/** Hat dieser Teil schon Inhalt? Erst auf true setzen, wenn er fertig ist. */
export const VERFUEGBAR = true;

type Meldung = Pick<OrdnerMeldung, 'text' | 'ton'>;

export function OrdnerEinstellungen() {
  const { daten, fehler, setzen: ansichtSetzen } = useAnsicht('ordner_ansicht');
  const [beschaeftigt, setBeschaeftigt] = useState(false);
  const [aenderFehler, setAenderFehler] = useState<string | null>(null);
  const [meldung, setMeldung] = useState<Meldung | null>(null);

  /** Führt einen Befehl aus, der die neue Ansicht liefert (null = nichts geändert). Bei Erfolg `true`. */
  async function aendern(arbeit: () => Promise<OrdnerAnsicht | null>): Promise<boolean> {
    setBeschaeftigt(true);
    setAenderFehler(null);
    try {
      const neu = await arbeit();
      if (neu) ansichtSetzen(neu);
      return true;
    } catch (grund) {
      setAenderFehler(fehlertext(grund));
      return false;
    } finally {
      setBeschaeftigt(false);
    }
  }

  return (
    <>
      {(fehler ?? aenderFehler) && (
        <div className="hinweis hinweis--fehler" role="alert" style={{ marginBottom: 16 }}>
          {fehler ?? aenderFehler}
        </div>
      )}
      {daten && (
        <Inhalt
          a={daten}
          gesperrt={beschaeftigt || daten.nur_lesen}
          meldung={meldung}
          aendern={aendern}
          onMeldung={setMeldung}
        />
      )}
    </>
  );
}

interface InhaltEigenschaften {
  a: OrdnerAnsicht;
  gesperrt: boolean;
  meldung: Meldung | null;
  aendern: (arbeit: () => Promise<OrdnerAnsicht | null>) => Promise<boolean>;
  onMeldung: (meldung: Meldung | null) => void;
}

function Inhalt({ a, gesperrt, meldung, aendern, onMeldung }: InhaltEigenschaften) {
  const [pfad, setPfad] = useState(a.pfad);
  const [abstand, setAbstand] = useState(a.abstand_minuten);
  const [melden, setMelden] = useState(a.melden_nach_tagen);
  const [frage, setFrage] = useState(false);

  // Räumt der Kern die Schreibweise auf oder kommt der Ordner aus dem Dialog, steht er so im Feld.
  useEffect(() => setPfad(a.pfad), [a.pfad]);

  const setzen = (schluessel: string, wert: string) => {
    onMeldung(null);
    return aendern(() => aufrufen('ordner_einstellung_setzen', { schluessel, wert }));
  };

  async function abstandSpeichern() {
    if (abstand !== a.abstand_minuten && !(await setzen('ordner.abstand_minuten', abstand))) return;
    if (melden !== a.melden_nach_tagen) await setzen('ordner.melden_nach_tagen', melden);
  }

  const mitMeldung = (befehl: 'ordner_jetzt_nachsehen' | 'ordner_vorhandene_uebernehmen') =>
    aendern(async () => {
      onMeldung(null);
      const antwort = await aufrufen(befehl);
      onMeldung({ text: antwort.text, ton: antwort.ton });
      datenGeaendert();
      return antwort.ansicht;
    });

  return (
    <div className="spalten">
      <div className="spalten__breit">
        <section className="karte" aria-label="Beobachteter Ordner">
          <div className="karte__kopf">
            <h2 className="karte__titel">Beobachteter Ordner</h2>
            <span className={`pille pille--${a.ton}`} data-ordner-zustand>
              {a.zustand}
            </span>
          </div>
          <div className="karte__inhalt od-felder">
            <p className="od-klein">
              Was neu in diesem Ordner landet, kommt von selbst in den Eingang – zum Beispiel Fotos vom Handy über
              OneDrive oder Dropbox oder Scans auf einem Netzlaufwerk. Das Programm liest dort nur: Es ändert,
              verschiebt und löscht im Ordner nie etwas.
            </p>
            <label className="einstellung">
              Neue Dateien aus dem Ordner übernehmen
              <select
                className="auswahl"
                value={a.aktiv ? 'ja' : 'nein'}
                disabled={gesperrt}
                onChange={(e) => void setzen('ordner.aktiv', e.target.value)}
              >
                <option value="nein">aus</option>
                <option value="ja">ein</option>
              </select>
            </label>
            <div className="feld">
              <label htmlFor="ordner-pfad">Ordner</label>
              <div className="od-zeile">
                <input
                  id="ordner-pfad"
                  className="eingabe"
                  value={pfad}
                  disabled={gesperrt}
                  placeholder="Noch kein Ordner gewählt"
                  onChange={(e) => setPfad(e.target.value)}
                />
                <button
                  type="button"
                  className="knopf knopf--dunkel"
                  disabled={gesperrt || pfad === a.pfad}
                  onClick={() => void setzen('ordner.pfad', pfad)}
                >
                  Speichern
                </button>
                <button
                  type="button"
                  className="knopf"
                  disabled={gesperrt}
                  onClick={() => {
                    onMeldung(null);
                    void aendern(() => aufrufen('ordner_waehlen'));
                  }}
                >
                  Ordner wählen
                </button>
              </div>
              <small>
                Am einfachsten über „Ordner wählen“. Ein Netzlaufwerk lässt sich auch mit vollem Pfad eintragen (zum
                Beispiel \\NAS\Scans). Übernommen werden {a.dateitypen}; alles andere bleibt unbeachtet liegen.
              </small>
            </div>
          </div>
          <div className="od-abschnitt od-felder">
            <p className="od-stand" data-ordner-stand>
              {a.stand}
            </p>
            {a.seit && (
              <p className="od-klein" data-ordner-seit>
                {a.seit}
              </p>
            )}
          </div>
          <div className="knopfreihe">
            <button
              type="button"
              className="knopf"
              disabled={gesperrt || !a.bereit}
              onClick={() => void mitMeldung('ordner_jetzt_nachsehen')}
            >
              Jetzt nachsehen
            </button>
            <button
              type="button"
              className="knopf"
              disabled={gesperrt || !a.bereit || a.vorhandene_vorgemerkt}
              onClick={() => setFrage(true)}
            >
              Auch vorhandene übernehmen
            </button>
          </div>
          {meldung && (
            <div className="karte__inhalt" style={{ paddingTop: 0 }}>
              <div className={`hinweis hinweis--${meldung.ton}`} role="status" data-ordner-meldung>
                {meldung.text}
              </div>
            </div>
          )}
        </section>

        <section className="karte" aria-label="Zuletzt gelesen">
          <div className="karte__kopf">
            <h2 className="karte__titel">Zuletzt gelesen</h2>
            <span className="leise klein">{a.zusammenfassung}</span>
          </div>
          {a.letzte.length === 0 ? (
            <p className="karte__leer">
              Noch nichts. Übernommen wird nur, was nach dem Einschalten im Ordner dazukommt.
            </p>
          ) : (
            <ul className="od-liste">
              {a.letzte.map((z, i) => (
                <li key={i} className="od-eintrag">
                  <span className="od-eintrag__name">{z.name}</span>
                  <span className="od-eintrag__wann">{z.wann}</span>
                  <span className={`od-eintrag__ergebnis${z.ton === 'achtung' ? ' od-eintrag__ergebnis--achtung' : ''}`}>
                    {z.ergebnis}
                  </span>
                </li>
              ))}
            </ul>
          )}
        </section>
      </div>

      <div className="spalten__schmal">
        <section className="karte" aria-label="Was übernommen wird">
          <div className="karte__kopf">
            <h2 className="karte__titel">Was übernommen wird</h2>
          </div>
          <div className="karte__inhalt od-felder">
            <label className="einstellung">
              Unterordner mitnehmen
              <select
                className="auswahl"
                value={a.unterordner ? 'ja' : 'nein'}
                disabled={gesperrt}
                onChange={(e) => void setzen('ordner.unterordner', e.target.value)}
              >
                <option value="nein">nein</option>
                <option value="ja">ja</option>
              </select>
            </label>
            <label className="feld">
              Art für alle Dateien aus dem Ordner
              <select
                className="auswahl"
                value={a.art}
                disabled={gesperrt}
                onChange={(e) => void setzen('ordner.art', e.target.value)}
              >
                <option value="">keine – der Eingang erkennt die Art oder fragt</option>
                {a.arten.map((art) => (
                  <option key={art.kennung} value={art.kennung}>
                    {art.text}
                  </option>
                ))}
              </select>
              <small>Nur sinnvoll, wenn in diesem Ordner immer dasselbe landet, zum Beispiel nur Kassenbons.</small>
            </label>
          </div>
        </section>

        <section className="karte" aria-label="Abstand und Erinnerung">
          <div className="karte__kopf">
            <h2 className="karte__titel">Abstand und Erinnerung</h2>
          </div>
          <div className="karte__inhalt od-felder">
            <div className="od-paar">
              <label className="feld">
                Nachsehen alle (Minuten)
                <input
                  className="eingabe zahl"
                  inputMode="numeric"
                  value={abstand}
                  disabled={gesperrt}
                  onChange={(e) => setAbstand(e.target.value)}
                />
              </label>
              <label className="feld">
                Melden nach (Tagen)
                <input
                  className="eingabe zahl"
                  inputMode="numeric"
                  value={melden}
                  disabled={gesperrt}
                  onChange={(e) => setMelden(e.target.value)}
                />
              </label>
            </div>
            <p className="od-klein">
              Nachgesehen wird, solange der Haushalt geöffnet ist. Ist der Ordner nicht erreichbar (zum Beispiel
              Netzlaufwerk aus), ist das kein Fehler: Es wird später nachgeholt. Erst nach den eingestellten Tagen
              erscheint ein Hinweis in „Zu erledigen“.
            </p>
            <div className="od-zeile">
              <button
                type="button"
                className="knopf knopf--dunkel"
                disabled={gesperrt || (abstand === a.abstand_minuten && melden === a.melden_nach_tagen)}
                onClick={() => void abstandSpeichern()}
              >
                Speichern
              </button>
            </div>
          </div>
        </section>
      </div>

      {frage && (
        <Rueckfrage
          titel="Auch vorhandene Dateien übernehmen?"
          text="Einmalig kommen dann alle passenden Dateien in den Eingang, die jetzt schon im Ordner liegen – auch ältere. Bei vielen Dateien dauert das eine Weile. Im Ordner selbst ändert sich nichts. Danach gilt wieder: nur was neu dazukommt."
          ja="Vorhandene übernehmen"
          onNein={() => setFrage(false)}
          onJa={() => {
            setFrage(false);
            void mitMeldung('ordner_vorhandene_uebernehmen');
          }}
        />
      )}
    </div>
  );
}
