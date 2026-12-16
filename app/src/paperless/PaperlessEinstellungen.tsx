// S4 · Paperless-ngx (docs/PLAN-SCHRITT-3.md). Nur dieses Arbeitspaket ändert diese Datei.
// System › Anbindungen › Paperless (V6: aufklappbarer Abschnitt, Ändern im Dialog): Adresse, Zugang
// (nur lesend), Abstand, Probe, Dokumenttypen, zuletzt abgeholt.
// Die Seite zeigt nur an: Jeder Satz kommt fertig aus dem Kern (kern::paperless::ansicht).
// Das Token wird nur hingeschickt und nie zurückgegeben.
import { useEffect, useState } from 'react';
import { aufrufen, fehlertext } from '../api';
import { datenGeaendert, useAnsicht } from '../ansicht';
import { Angabe, FormDialog } from '../einstellungen/FormDialog';
import '../einstellungen/einstellungen.css';
import { Abschnitt } from '../teile/Abschnitt';
import { Hilfe } from '../teile/Hilfe';
import type { PaperlessAnsicht, PaperlessMeldung } from '../vertrag/paperless';
import './paperless.css';

/** Hat dieser Teil schon Inhalt? Erst auf true setzen, wenn er fertig ist. */
export const VERFUEGBAR = true;

type Meldung = Pick<PaperlessMeldung, 'text' | 'ton'>;

export function PaperlessEinstellungen({ offen = false }: { offen?: boolean }) {
  const { daten, fehler, setzen: ansichtSetzen } = useAnsicht('paperless_ansicht');
  const [beschaeftigt, setBeschaeftigt] = useState(false);
  const [aenderFehler, setAenderFehler] = useState<string | null>(null);
  const [meldung, setMeldung] = useState<Meldung | null>(null);

  /** Führt einen Befehl aus, der die neue Ansicht liefert. Gibt bei Erfolg `true` zurück. */
  async function aendern(arbeit: () => Promise<PaperlessAnsicht>): Promise<boolean> {
    setBeschaeftigt(true);
    setAenderFehler(null);
    try {
      ansichtSetzen(await arbeit());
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
      titel="Paperless"
      merken={offen ? undefined : 'anbindungen.paperless'}
      offen={offen}
      status={
        daten && (
          <span className={`pille pille--${daten.ton}`} data-paperless-zustand>
            {daten.zustand}
          </span>
        )
      }
      kurz="Neue Dokumente aus Paperless-ngx kommen von selbst in den Eingang"
      merkmale={{ 'aria-label': 'Paperless', 'data-anbindung': 'paperless' }}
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
  a: PaperlessAnsicht;
  gesperrt: boolean;
  meldung: Meldung | null;
  /** Fehler der letzten Änderung (aus dem Kern). */
  fehler: string | null;
  aendern: (arbeit: () => Promise<PaperlessAnsicht>) => Promise<boolean>;
  onMeldung: (meldung: Meldung | null) => void;
}

type Offen = 'adresse' | 'token' | 'abstand' | null;

function Inhalt({ a, gesperrt, meldung, fehler, aendern, onMeldung }: InhaltEigenschaften) {
  const [offen, setOffen] = useState<Offen>(null);

  const setzen = (schluessel: string, wert: string) => {
    onMeldung(null);
    return aendern(() => aufrufen('paperless_einstellung_setzen', { schluessel, wert }));
  };

  const mitMeldung = (befehl: 'paperless_verbindung_pruefen' | 'paperless_jetzt_abholen') =>
    aendern(async () => {
      onMeldung(null);
      const antwort = await aufrufen(befehl);
      onMeldung({ text: antwort.text, ton: antwort.ton });
      if (befehl === 'paperless_jetzt_abholen') datenGeaendert();
      return antwort.ansicht;
    });

  const knopf = (was: Exclude<Offen, null>, text: string, name: string) => (
    <button type="button" className="knopf" disabled={gesperrt} onClick={() => setOffen(was)}>
      {text}
      <span className="nur-vorlesen"> {name}</span>
    </button>
  );

  return (
    <>
      <p className="karte__inhalt pl-klein sy-einleitung">
        Neue Dokumente aus Ihrem Paperless kommen von selbst in den Eingang – mit dem Text, den Paperless schon erkannt
        hat. Das Programm liest dort nur: Es ändert, verschiebt und löscht in Paperless nie etwas.
      </p>
      {fehler && offen === null && (
        <div className="karte__inhalt" style={{ paddingTop: 0 }}>
          <div className="hinweis hinweis--fehler" role="alert">
            {fehler}
          </div>
        </div>
      )}
      <Angabe name="Abholen">
        <select
          className="auswahl sy-schalter"
          aria-label="Dokumente aus Paperless abholen"
          value={a.aktiv ? 'ja' : 'nein'}
          disabled={gesperrt}
          onChange={(e) => void setzen('paperless.aktiv', e.target.value)}
        >
          <option value="nein">aus</option>
          <option value="ja">ein</option>
        </select>
      </Angabe>
      <Angabe name="Adresse" knopf={knopf('adresse', 'Ändern', 'Adresse von Paperless')}>
        <strong data-paperless-adresse>{a.adresse || 'noch keine Adresse'}</strong>
        {a.hinweis_adresse && (
          <div data-hinweis-stufe="achtung" className="hw hw--achtung hw--kasten sy-oben" role="status" data-paperless-unverschluesselt>
            {a.hinweis_adresse}
          </div>
        )}
      </Angabe>
      <Angabe
        name={
          <>
            Zugang (Token){' '}
            <Hilfe titel="Zugang (Token)">
              Das Token finden Sie in Paperless unter „Mein Profil“. Empfohlen: dort einen eigenen Benutzer anlegen, der
              Dokumente nur ansehen darf, und dessen Token eintragen.
            </Hilfe>
          </>
        }
        knopf={knopf('token', a.token_eingetragen ? 'Ändern' : 'Eintragen', 'Zugang (Token)')}
      >
        <span className={`pille pille--${a.token_eingetragen ? 'gut' : 'neutral'}`} data-paperless-token>
          {a.token_eingetragen ? 'eingetragen' : 'nicht eingetragen'}
        </span>
      </Angabe>
      <Angabe
        name={
          <>
            Abstand{' '}
            <Hilfe titel="Abstand und Erinnerung">
              Nachgesehen wird, solange der Haushalt geöffnet ist. Ist Paperless nicht erreichbar, ist das kein Fehler:
              Es wird später nachgeholt. Erst nach den eingestellten Tagen ohne Verbindung erscheint ein Hinweis in „Zu
              erledigen“.
            </Hilfe>
          </>
        }
        knopf={knopf('abstand', 'Ändern', 'Abstand und Erinnerung')}
      >
        <strong>Nachsehen alle (Minuten): {a.abstand_minuten}</strong>
        <span className="angabe__notiz">Melden nach (Tagen): {a.melden_nach_tagen}</span>
      </Angabe>
      <div className="karte__inhalt sy-stand">
        <p className="pl-stand" data-paperless-stand>
          {a.stand}
        </p>
        {a.seit && <p className="pl-klein">{a.seit}</p>}
      </div>
      <div className="knopfreihe">
        <button
          type="button"
          className="knopf"
          disabled={gesperrt || a.adresse === '' || !a.token_eingetragen}
          onClick={() => void mitMeldung('paperless_verbindung_pruefen')}
        >
          Verbindung prüfen
        </button>
        <button
          type="button"
          className="knopf"
          disabled={gesperrt || !a.bereit}
          onClick={() => void mitMeldung('paperless_jetzt_abholen')}
        >
          Jetzt nachsehen
        </button>
      </div>
      {meldung && (
        <div className="karte__inhalt" style={{ paddingTop: 0 }}>
          <div className={`hinweis hinweis--${meldung.ton}`} role="status" data-paperless-meldung>
            {meldung.text}
          </div>
        </div>
      )}

      <div className="sy-unter">
        <Abschnitt
          titel="Dokumenttypen"
          merken="anbindungen.paperless.typen"
          flach
          kurz={
            a.typen.length === 0 ? 'Nach „Verbindung prüfen“ stehen hier die Dokumenttypen aus Paperless.' : undefined
          }
          merkmale={{ 'aria-label': 'Dokumenttypen' }}
        >
          <p className="karte__inhalt pl-klein">
            Wer in Paperless Dokumenttypen pflegt, kann hier festlegen, als was sie in den Eingang kommen. Ohne
            Zuordnung erkennt der Eingang die Art selbst oder fragt nach.
          </p>
          {a.typen.length === 0 ? (
            <p className="karte__leer">Nach „Verbindung prüfen“ stehen hier die Dokumenttypen aus Paperless.</p>
          ) : (
            <ul className="pl-typen">
              {a.typen.map((t) => (
                <li key={t.id} className="pl-typ" data-paperless-typ={t.name}>
                  <span className="pl-typ__name">{t.name}</span>
                  <select
                    className="auswahl"
                    aria-label={`Art für ${t.name}`}
                    value={t.art}
                    disabled={gesperrt}
                    onChange={(e) =>
                      void aendern(() => aufrufen('paperless_typ_zuordnen', { typId: t.id, art: e.target.value }))
                    }
                  >
                    <option value="">keine Zuordnung</option>
                    {a.arten.map((art) => (
                      <option key={art.kennung} value={art.kennung}>
                        {art.text}
                      </option>
                    ))}
                  </select>
                </li>
              ))}
            </ul>
          )}
        </Abschnitt>
        <Abschnitt
          titel="Zuletzt abgeholt"
          merken="anbindungen.paperless.letzte"
          flach
          rechts={<span className="leise klein">{a.zusammenfassung}</span>}
          merkmale={{ 'aria-label': 'Zuletzt abgeholt' }}
        >
          {a.letzte.length === 0 ? (
            <p className="karte__leer">
              Noch nichts. Abgeholt wird nur, was nach dem Einschalten in Paperless dazukommt.
            </p>
          ) : (
            <ul className="pl-liste">
              {a.letzte.map((z, i) => (
                <li key={i} className="pl-eintrag">
                  <span className="pl-eintrag__titel">{z.titel}</span>
                  <span className="pl-eintrag__wann">{z.wann}</span>
                  <span
                    className={`pl-eintrag__ergebnis${z.ton === 'achtung' ? ' pl-eintrag__ergebnis--achtung' : ''}`}
                  >
                    {z.ergebnis}
                  </span>
                </li>
              ))}
            </ul>
          )}
        </Abschnitt>
      </div>

      {offen === 'adresse' && (
        <AdresseDialog a={a} gesperrt={gesperrt} fehler={fehler} setzen={setzen} onSchliessen={() => setOffen(null)} />
      )}
      {offen === 'token' && (
        <TokenDialog a={a} gesperrt={gesperrt} fehler={fehler} setzen={setzen} onSchliessen={() => setOffen(null)} />
      )}
      {offen === 'abstand' && (
        <AbstandDialog a={a} gesperrt={gesperrt} fehler={fehler} setzen={setzen} onSchliessen={() => setOffen(null)} />
      )}
    </>
  );
}

interface DialogEigenschaften {
  a: PaperlessAnsicht;
  gesperrt: boolean;
  fehler: string | null;
  setzen: (schluessel: string, wert: string) => Promise<boolean>;
  onSchliessen: () => void;
}

function AdresseDialog({ a, gesperrt, fehler, setzen, onSchliessen }: DialogEigenschaften) {
  const [adresse, setAdresse] = useState(a.adresse);
  const [versucht, setVersucht] = useState(false);
  // Ändert der Kern die Schreibweise (Schrägstrich am Ende entfernt), steht sie so im Feld.
  useEffect(() => setAdresse(a.adresse), [a.adresse]);

  return (
    <FormDialog
      titel="Adresse von Paperless"
      breite="mittel"
      onSchliessen={onSchliessen}
      onSpeichern={() => {
        setVersucht(true);
        void setzen('paperless.adresse', adresse).then((gut) => gut && onSchliessen());
      }}
      gesperrt={gesperrt || adresse === a.adresse}
      fehler={versucht ? fehler : null}
    >
      <div className="feld">
        <label htmlFor="paperless-adresse">Adresse von Paperless</label>
        <input
          id="paperless-adresse"
          className="eingabe"
          value={adresse}
          disabled={gesperrt}
          placeholder="https://… – so wie im Browser"
          onChange={(e) => setAdresse(e.target.value)}
        />
        <small className="sy-hinweis">
          Mit https:// – oder mit http://, wenn Paperless im eigenen Heimnetz steht (zum Beispiel
          http://192.168.178.20:8000).
        </small>
      </div>
    </FormDialog>
  );
}

function TokenDialog({ a, gesperrt, fehler, setzen, onSchliessen }: DialogEigenschaften) {
  const [token, setToken] = useState('');
  const [versucht, setVersucht] = useState(false);

  const eintragen = (wert: string) => {
    setVersucht(true);
    void setzen('paperless.token', wert).then((gut) => {
      if (gut) {
        setToken('');
        onSchliessen();
      }
    });
  };

  return (
    <FormDialog
      titel="Zugang zu Paperless"
      onSchliessen={onSchliessen}
      onSpeichern={() => eintragen(token)}
      speichernText="Eintragen"
      gesperrt={gesperrt || token.trim() === ''}
      fehler={versucht ? fehler : null}
      weitere={
        a.token_eingetragen && (
          <button type="button" className="knopf" disabled={gesperrt} onClick={() => eintragen('')}>
            Entfernen
          </button>
        )
      }
    >
      <div className="feld">
        <label htmlFor="paperless-token">Zugang (Token)</label>
        <input
          id="paperless-token"
          className="eingabe"
          type="password"
          autoComplete="off"
          value={token}
          disabled={gesperrt}
          placeholder={a.token_eingetragen ? 'Neues Token eintragen' : 'Token aus Paperless'}
          onChange={(e) => setToken(e.target.value)}
        />
        <small className="sy-hinweis">
          Das Token finden Sie in Paperless unter „Mein Profil“. Empfohlen: dort einen eigenen Benutzer anlegen, der
          Dokumente nur ansehen darf, und dessen Token eintragen. Es liegt nur verschlüsselt in Ihrer Haushaltsdatei und
          wird nirgends angezeigt.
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
    if (abstand !== a.abstand_minuten && !(await setzen('paperless.abstand_minuten', abstand))) return;
    if (melden !== a.melden_nach_tagen && !(await setzen('paperless.melden_nach_tagen', melden))) return;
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
      <div className="pl-paar">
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
        Nachgesehen wird, solange der Haushalt geöffnet ist. Ist Paperless nicht erreichbar, ist das kein Fehler: Es
        wird später nachgeholt. Erst nach den eingestellten Tagen ohne Verbindung erscheint ein Hinweis in „Zu
        erledigen“.
      </p>
    </FormDialog>
  );
}
