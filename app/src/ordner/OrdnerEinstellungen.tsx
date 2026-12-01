// U3 · Beobachteter Ordner (docs/PLAN-SCHRITT-5.md). Nur dieses Arbeitspaket ändert diese Datei.
// System › Anbindungen › Ordner (V6: aufklappbarer Abschnitt, Ändern im Dialog): Ordner wählen,
// einschalten, was übernommen wird, Abstand, Stand, zuletzt gelesen.
// Die Seite zeigt nur an: Jeder Satz kommt fertig aus dem Kern (kern::ordner::ansicht).
import { useEffect, useState } from 'react';
import { aufrufen, fehlertext } from '../api';
import { datenGeaendert, useAnsicht } from '../ansicht';
import { Angabe, FormDialog } from '../einstellungen/FormDialog';
import '../einstellungen/einstellungen.css';
import { Rueckfrage } from '../plan/Rueckfrage';
import { Abschnitt } from '../teile/Abschnitt';
import { Hilfe } from '../teile/Hilfe';
import type { OrdnerAnsicht, OrdnerMeldung } from '../vertrag/ordner';
import './ordner.css';

/** Hat dieser Teil schon Inhalt? Erst auf true setzen, wenn er fertig ist. */
export const VERFUEGBAR = true;

type Meldung = Pick<OrdnerMeldung, 'text' | 'ton'>;

export function OrdnerEinstellungen({ offen = false }: { offen?: boolean }) {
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
    <Abschnitt
      titel="Ordner"
      merken={offen ? undefined : 'anbindungen.ordner'}
      offen={offen}
      status={
        daten && (
          <span className={`pille pille--${daten.ton}`} data-ordner-zustand>
            {daten.zustand}
          </span>
        )
      }
      kurz="Was neu in einem Ordner landet, kommt von selbst in den Eingang"
      merkmale={{ 'aria-label': 'Beobachteter Ordner', 'data-anbindung': 'ordner' }}
    >
      {fehler && (
        <div className="karte__inhalt">
          <div className="hinweis hinweis--fehler" role="alert">
            {fehler}
          </div>
        </div>
      )}
      {daten && (
        <Inhalt
          a={daten}
          gesperrt={beschaeftigt || daten.nur_lesen}
          meldung={meldung}
          fehler={aenderFehler}
          aendern={aendern}
          onMeldung={setMeldung}
        />
      )}
    </Abschnitt>
  );
}

interface InhaltEigenschaften {
  a: OrdnerAnsicht;
  gesperrt: boolean;
  meldung: Meldung | null;
  /** Fehler der letzten Änderung (aus dem Kern). */
  fehler: string | null;
  aendern: (arbeit: () => Promise<OrdnerAnsicht | null>) => Promise<boolean>;
  onMeldung: (meldung: Meldung | null) => void;
}

type Offen = 'pfad' | 'abstand' | null;

function Inhalt({ a, gesperrt, meldung, fehler, aendern, onMeldung }: InhaltEigenschaften) {
  const [offen, setOffen] = useState<Offen>(null);
  const [frage, setFrage] = useState(false);

  const setzen = (schluessel: string, wert: string) => {
    onMeldung(null);
    return aendern(() => aufrufen('ordner_einstellung_setzen', { schluessel, wert }));
  };

  const mitMeldung = (befehl: 'ordner_jetzt_nachsehen' | 'ordner_vorhandene_uebernehmen') =>
    aendern(async () => {
      onMeldung(null);
      const antwort = await aufrufen(befehl);
      onMeldung({ text: antwort.text, ton: antwort.ton });
      datenGeaendert();
      return antwort.ansicht;
    });

  const waehlen = () => {
    onMeldung(null);
    void aendern(() => aufrufen('ordner_waehlen'));
  };

  return (
    <>
      <p className="karte__inhalt od-klein sy-einleitung">
        Was neu in diesem Ordner landet, kommt von selbst in den Eingang – zum Beispiel Fotos vom Handy über OneDrive
        oder Dropbox oder Scans auf einem Netzlaufwerk. Das Programm liest dort nur: Es ändert, verschiebt und löscht im
        Ordner nie etwas.
      </p>
      {fehler && offen === null && (
        <div className="karte__inhalt" style={{ paddingTop: 0 }}>
          <div className="hinweis hinweis--fehler" role="alert">
            {fehler}
          </div>
        </div>
      )}
      <Angabe name="Übernehmen">
        <select
          className="auswahl sy-schalter"
          aria-label="Neue Dateien aus dem Ordner übernehmen"
          value={a.aktiv ? 'ja' : 'nein'}
          disabled={gesperrt}
          onChange={(e) => void setzen('ordner.aktiv', e.target.value)}
        >
          <option value="nein">aus</option>
          <option value="ja">ein</option>
        </select>
      </Angabe>
      <Angabe
        name={
          <>
            Ordner{' '}
            <Hilfe titel="Ordner">
              Am einfachsten über „Ordner wählen“. Ein Netzlaufwerk lässt sich auch mit vollem Pfad eintragen (zum
              Beispiel \\NAS\Scans). Übernommen werden {a.dateitypen}; alles andere bleibt unbeachtet liegen.
            </Hilfe>
          </>
        }
        knopf={
          <span className="sy-knoepfe">
            <button type="button" className="knopf" disabled={gesperrt} onClick={waehlen}>
              Ordner wählen
            </button>
            <button type="button" className="knopf" disabled={gesperrt} onClick={() => setOffen('pfad')}>
              Pfad eintragen
            </button>
          </span>
        }
      >
        <strong data-ordner-pfad>{a.pfad || 'Noch kein Ordner gewählt'}</strong>
      </Angabe>
      <Angabe name="Unterordner mitnehmen">
        <select
          className="auswahl sy-schalter"
          aria-label="Unterordner mitnehmen"
          value={a.unterordner ? 'ja' : 'nein'}
          disabled={gesperrt}
          onChange={(e) => void setzen('ordner.unterordner', e.target.value)}
        >
          <option value="nein">nein</option>
          <option value="ja">ja</option>
        </select>
      </Angabe>
      <Angabe
        name={
          <>
            Art für alle Dateien{' '}
            <Hilfe titel="Art für alle Dateien">
              Nur sinnvoll, wenn in diesem Ordner immer dasselbe landet, zum Beispiel nur Kassenbons.
            </Hilfe>
          </>
        }
      >
        <select
          className="auswahl"
          aria-label="Art für alle Dateien aus dem Ordner"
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
      </Angabe>
      <Angabe
        name={
          <>
            Abstand{' '}
            <Hilfe titel="Abstand und Erinnerung">
              Nachgesehen wird, solange der Haushalt geöffnet ist. Ist der Ordner nicht erreichbar (zum Beispiel
              Netzlaufwerk aus), ist das kein Fehler: Es wird später nachgeholt. Erst nach den eingestellten Tagen
              erscheint ein Hinweis in „Zu erledigen“.
            </Hilfe>
          </>
        }
        knopf={
          <button type="button" className="knopf" disabled={gesperrt} onClick={() => setOffen('abstand')}>
            Ändern<span className="nur-vorlesen"> Abstand und Erinnerung</span>
          </button>
        }
      >
        <strong>Nachsehen alle (Minuten): {a.abstand_minuten}</strong>
        <span className="angabe__notiz">Melden nach (Tagen): {a.melden_nach_tagen}</span>
      </Angabe>
      <div className="karte__inhalt sy-stand">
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

      <div className="sy-unter">
        <Abschnitt
          titel="Zuletzt gelesen"
          merken="anbindungen.ordner.letzte"
          flach
          rechts={<span className="leise klein">{a.zusammenfassung}</span>}
          merkmale={{ 'aria-label': 'Zuletzt gelesen' }}
        >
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
                  <span
                    className={`od-eintrag__ergebnis${z.ton === 'achtung' ? ' od-eintrag__ergebnis--achtung' : ''}`}
                  >
                    {z.ergebnis}
                  </span>
                </li>
              ))}
            </ul>
          )}
        </Abschnitt>
      </div>

      {offen === 'pfad' && (
        <PfadDialog a={a} gesperrt={gesperrt} fehler={fehler} setzen={setzen} onSchliessen={() => setOffen(null)} />
      )}
      {offen === 'abstand' && (
        <AbstandDialog a={a} gesperrt={gesperrt} fehler={fehler} setzen={setzen} onSchliessen={() => setOffen(null)} />
      )}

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
    </>
  );
}

interface DialogEigenschaften {
  a: OrdnerAnsicht;
  gesperrt: boolean;
  fehler: string | null;
  setzen: (schluessel: string, wert: string) => Promise<boolean>;
  onSchliessen: () => void;
}

function PfadDialog({ a, gesperrt, fehler, setzen, onSchliessen }: DialogEigenschaften) {
  const [pfad, setPfad] = useState(a.pfad);
  const [versucht, setVersucht] = useState(false);
  // Räumt der Kern die Schreibweise auf, steht sie so im Feld.
  useEffect(() => setPfad(a.pfad), [a.pfad]);

  return (
    <FormDialog
      titel="Beobachteter Ordner"
      breite="mittel"
      onSchliessen={onSchliessen}
      onSpeichern={() => {
        setVersucht(true);
        void setzen('ordner.pfad', pfad).then((gut) => gut && onSchliessen());
      }}
      gesperrt={gesperrt || pfad === a.pfad}
      fehler={versucht ? fehler : null}
    >
      <div className="feld">
        <label htmlFor="ordner-pfad">Ordner</label>
        <input
          id="ordner-pfad"
          className="eingabe"
          value={pfad}
          disabled={gesperrt}
          placeholder="Noch kein Ordner gewählt"
          onChange={(e) => setPfad(e.target.value)}
        />
        <small className="sy-hinweis">
          Voller Pfad, zum Beispiel \\NAS\Scans. Übernommen werden {a.dateitypen}; alles andere bleibt unbeachtet
          liegen.
        </small>
      </div>
    </FormDialog>
  );
}

function AbstandDialog({ a, gesperrt, fehler, setzen, onSchliessen }: DialogEigenschaften) {
  const [abstand, setAbstand] = useState(a.abstand_minuten);
  const [melden, setMelden] = useState(a.melden_nach_tagen);
  const [versucht, setVersucht] = useState(false);

  async function speichern() {
    setVersucht(true);
    if (abstand !== a.abstand_minuten && !(await setzen('ordner.abstand_minuten', abstand))) return;
    if (melden !== a.melden_nach_tagen && !(await setzen('ordner.melden_nach_tagen', melden))) return;
    onSchliessen();
  }

  return (
    <FormDialog
      titel="Abstand und Erinnerung"
      onSchliessen={onSchliessen}
      onSpeichern={() => void speichern()}
      gesperrt={gesperrt || (abstand === a.abstand_minuten && melden === a.melden_nach_tagen)}
      fehler={versucht ? fehler : null}
    >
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
      <p className="sy-hinweis">
        Nachgesehen wird, solange der Haushalt geöffnet ist. Ist der Ordner nicht erreichbar (zum Beispiel Netzlaufwerk
        aus), ist das kein Fehler: Es wird später nachgeholt. Erst nach den eingestellten Tagen erscheint ein Hinweis in
        „Zu erledigen“.
      </p>
    </FormDialog>
  );
}
