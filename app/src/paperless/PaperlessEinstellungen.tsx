// S4 · Paperless-ngx (docs/PLAN-SCHRITT-3.md). Nur dieses Arbeitspaket ändert diese Datei.
// Reiter KI und Automatik › Paperless: Adresse, Zugang (nur lesend), Abstand, Probe.
// Die Seite zeigt nur an: Jeder Satz kommt fertig aus dem Kern (kern::paperless::ansicht).
// Das Token wird nur hingeschickt und nie zurückgegeben.
import { useEffect, useState } from 'react';
import { aufrufen, fehlertext } from '../api';
import { datenGeaendert, useAnsicht } from '../ansicht';
import type { PaperlessAnsicht, PaperlessMeldung } from '../vertrag/paperless';
import './paperless.css';

/** Hat dieser Teil schon Inhalt? Erst auf true setzen, wenn er fertig ist. */
export const VERFUEGBAR = true;

type Meldung = Pick<PaperlessMeldung, 'text' | 'ton'>;

export function PaperlessEinstellungen() {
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
  a: PaperlessAnsicht;
  gesperrt: boolean;
  meldung: Meldung | null;
  aendern: (arbeit: () => Promise<PaperlessAnsicht>) => Promise<boolean>;
  onMeldung: (meldung: Meldung | null) => void;
}

function Inhalt({ a, gesperrt, meldung, aendern, onMeldung }: InhaltEigenschaften) {
  const [adresse, setAdresse] = useState(a.adresse);
  const [token, setToken] = useState('');
  const [abstand, setAbstand] = useState(a.abstand_minuten);
  const [melden, setMelden] = useState(a.melden_nach_tagen);

  // Ändert der Kern die Schreibweise (Schrägstrich am Ende entfernt), steht sie so im Feld.
  useEffect(() => setAdresse(a.adresse), [a.adresse]);

  const setzen = (schluessel: string, wert: string) => {
    onMeldung(null);
    return aendern(() => aufrufen('paperless_einstellung_setzen', { schluessel, wert }));
  };

  async function tokenEintragen(wert: string) {
    if (await setzen('paperless.token', wert)) setToken('');
  }

  async function abstandSpeichern() {
    if (abstand !== a.abstand_minuten && !(await setzen('paperless.abstand_minuten', abstand))) return;
    if (melden !== a.melden_nach_tagen) await setzen('paperless.melden_nach_tagen', melden);
  }

  const mitMeldung = (befehl: 'paperless_verbindung_pruefen' | 'paperless_jetzt_abholen') =>
    aendern(async () => {
      onMeldung(null);
      const antwort = await aufrufen(befehl);
      onMeldung({ text: antwort.text, ton: antwort.ton });
      if (befehl === 'paperless_jetzt_abholen') datenGeaendert();
      return antwort.ansicht;
    });

  return (
    <div className="spalten">
      <div className="spalten__breit">
        <section className="karte" aria-label="Paperless-ngx">
          <div className="karte__kopf">
            <h2 className="karte__titel">Paperless-ngx</h2>
            <span className={`pille pille--${a.ton}`} data-paperless-zustand>
              {a.zustand}
            </span>
          </div>
          <div className="karte__inhalt pl-felder">
            <p className="pl-klein">
              Neue Dokumente aus Ihrem Paperless kommen von selbst in den Eingang – mit dem Text, den Paperless schon
              erkannt hat. Das Programm liest dort nur: Es ändert, verschiebt und löscht in Paperless nie etwas.
            </p>
            <label className="einstellung">
              Dokumente aus Paperless abholen
              <select
                className="auswahl"
                value={a.aktiv ? 'ja' : 'nein'}
                disabled={gesperrt}
                onChange={(e) => void setzen('paperless.aktiv', e.target.value)}
              >
                <option value="nein">aus</option>
                <option value="ja">ein</option>
              </select>
            </label>
            <div className="feld">
              <label htmlFor="paperless-adresse">Adresse von Paperless</label>
              <div className="pl-zeile">
                <input
                  id="paperless-adresse"
                  className="eingabe"
                  value={adresse}
                  disabled={gesperrt}
                  placeholder="https://… – so wie im Browser"
                  onChange={(e) => setAdresse(e.target.value)}
                />
                <button
                  type="button"
                  className="knopf knopf--dunkel"
                  disabled={gesperrt || adresse === a.adresse}
                  onClick={() => void setzen('paperless.adresse', adresse)}
                >
                  Speichern
                </button>
              </div>
              <small>
                Mit https:// – oder mit http://, wenn Paperless im eigenen Heimnetz steht (zum Beispiel
                http://192.168.178.20:8000).
              </small>
            </div>
            {a.hinweis_adresse && (
              <div className="hinweis hinweis--achtung" role="status" data-paperless-unverschluesselt>
                {a.hinweis_adresse}
              </div>
            )}
          </div>
          <div className="pl-abschnitt pl-felder">
            <div className="feld">
              <label htmlFor="paperless-token">Zugang (Token)</label>
              <div className="pl-zeile">
                <span className={`pille pille--${a.token_eingetragen ? 'gut' : 'neutral'}`} data-paperless-token>
                  {a.token_eingetragen ? 'eingetragen' : 'nicht eingetragen'}
                </span>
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
                <button
                  type="button"
                  className="knopf"
                  disabled={gesperrt || token.trim() === ''}
                  onClick={() => void tokenEintragen(token)}
                >
                  Eintragen
                </button>
                {a.token_eingetragen && (
                  <button type="button" className="knopf" disabled={gesperrt} onClick={() => void tokenEintragen('')}>
                    Entfernen
                  </button>
                )}
              </div>
              <small>
                Das Token finden Sie in Paperless unter „Mein Profil“. Empfohlen: dort einen eigenen Benutzer anlegen,
                der Dokumente nur ansehen darf, und dessen Token eintragen. Es liegt nur verschlüsselt in Ihrer
                Haushaltsdatei und wird nirgends angezeigt.
              </small>
            </div>
          </div>
          <div className="pl-abschnitt pl-felder">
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
        </section>

        <section className="karte" aria-label="Zuletzt abgeholt">
          <div className="karte__kopf">
            <h2 className="karte__titel">Zuletzt abgeholt</h2>
            <span className="leise klein">{a.zusammenfassung}</span>
          </div>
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
                  <span className={`pl-eintrag__ergebnis${z.ton === 'achtung' ? ' pl-eintrag__ergebnis--achtung' : ''}`}>
                    {z.ergebnis}
                  </span>
                </li>
              ))}
            </ul>
          )}
        </section>
      </div>

      <div className="spalten__schmal">
        <section className="karte" aria-label="Abstand und Erinnerung">
          <div className="karte__kopf">
            <h2 className="karte__titel">Abstand und Erinnerung</h2>
          </div>
          <div className="karte__inhalt pl-felder">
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
            <p className="pl-klein">
              Nachgesehen wird, solange der Haushalt geöffnet ist. Ist Paperless nicht erreichbar, ist das kein Fehler:
              Es wird später nachgeholt. Erst nach den eingestellten Tagen ohne Verbindung erscheint ein Hinweis in „Zu
              erledigen“.
            </p>
            <div className="pl-zeile">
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

        <section className="karte" aria-label="Dokumenttypen">
          <div className="karte__kopf">
            <h2 className="karte__titel">Dokumenttypen</h2>
          </div>
          <div className="karte__inhalt">
            <p className="pl-klein">
              Wer in Paperless Dokumenttypen pflegt, kann hier festlegen, als was sie in den Eingang kommen. Ohne
              Zuordnung erkennt der Eingang die Art selbst oder fragt nach.
            </p>
          </div>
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
        </section>
      </div>
    </div>
  );
}
