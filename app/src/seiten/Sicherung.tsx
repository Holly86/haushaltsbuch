import { useState } from 'react';
import { aufrufen, fehlertext } from '../api';
import { useAnsicht } from '../ansicht';
import { Pfad } from '../teile/Pfad';
import { Ansichtsfassung } from '../notfall/Ansichtsfassung';
import { Programmversion } from '../notfall/Programmversion';
import { EinstellungAmOrt } from '../einstellungen/EinstellungAmOrt';

const SCHLUESSEL_SPERREN = 'sicherheit.sperren_nach_minuten';
const MINUTEN_AUSWAHL = ['5', '15', '30', '60'];
const NUR_ANSEHEN = 'Nur zum Ansehen geöffnet – hier lässt sich nichts ändern.';

interface Meldung {
  art: 'gut' | 'fehler' | 'info';
  text: string;
}

interface Eigenschaften {
  /** Wird gerufen, wenn sich eine Einstellung geändert hat, die das ganze Programm betrifft. */
  onGeaendert: () => void;
}

/** Einstellungen › Daten und Sicherung */
export function Sicherung({ onGeaendert }: Eigenschaften) {
  const { daten, fehler, setzen } = useAnsicht('sicherung_ansicht');
  // T5: Ansichtsfassung, Programmversion und Neuigkeiten
  const notfall = useAnsicht('notfall_ansicht');
  const [meldung, setMeldung] = useState<Meldung | null>(null);
  const [schutzFehler, setSchutzFehler] = useState<string | null>(null);
  const [ortFehler, setOrtFehler] = useState<string | null>(null);
  const [beschaeftigt, setBeschaeftigt] = useState(false);

  /** Führt einen Befehl aus und zeigt einen Fehler als lesbaren Text. */
  async function ausfuehren(arbeit: () => Promise<void>, beiFehler: (text: string) => void) {
    setBeschaeftigt(true);
    try {
      await arbeit();
    } catch (grund) {
      beiFehler(fehlertext(grund));
    } finally {
      setBeschaeftigt(false);
    }
  }

  const sicherungsFehler = (text: string) => setMeldung({ art: 'fehler', text });

  const zielWaehlen = () =>
    ausfuehren(async () => {
      const neu = await aufrufen('sicherungsziel_waehlen');
      if (neu) {
        setzen(neu);
        setMeldung(null);
      }
    }, sicherungsFehler);

  const jetztSichern = () =>
    ausfuehren(async () => {
      const text = await aufrufen('sicherung_erstellen');
      setMeldung({ art: 'info', text });
      setzen(await aufrufen('sicherung_ansicht'));
      // Mit der Sicherung kann auch eine neue Ansichtsfassung entstanden sein.
      notfall.setzen(await aufrufen('notfall_ansicht'));
    }, sicherungsFehler);

  const pruefen = () =>
    ausfuehren(async () => {
      const bericht = await aufrufen('sicherung_pruefen');
      setMeldung({ art: bericht.in_ordnung ? 'gut' : 'fehler', text: bericht.text });
      setzen(await aufrufen('sicherung_ansicht'));
    }, sicherungsFehler);

  const ordnerOeffnen = () =>
    ausfuehren(async () => {
      setOrtFehler(null);
      await aufrufen('ordner_oeffnen');
    }, setOrtFehler);

  const sperrzeitSetzen = (wert: string) =>
    ausfuehren(async () => {
      setSchutzFehler(null);
      setzen(await aufrufen('einstellung_setzen', { schluessel: SCHLUESSEL_SPERREN, wert }));
      onGeaendert();
    }, setSchutzFehler);

  const sperren = daten?.einstellungen.find((e) => e.schluessel === SCHLUESSEL_SPERREN) ?? null;
  const gesperrtFuerAenderung = daten?.nur_lesen ?? false;
  const auswahl = sperren && !MINUTEN_AUSWAHL.includes(sperren.wert) ? [sperren.wert, ...MINUTEN_AUSWAHL] : MINUTEN_AUSWAHL;

  return (
    <>
      {fehler && (
        <div className="hinweis hinweis--fehler" role="alert">
          {fehler}
        </div>
      )}

      {daten && (
        <div className="spalten">
          <div className="spalten__breit">
            <section className="karte" aria-label="Wo die Daten liegen">
              <div className="karte__kopf">
                <h2 className="karte__titel">Wo die Daten liegen</h2>
              </div>
              <div className="karte__inhalt reihe">
                <div className="reihe__dehnen">
                  <div className="pfad">
                    <Pfad pfad={daten.ordner} />
                  </div>
                  <p className="klein leise" style={{ marginTop: 8 }}>
                    Haushaltsdatei: <Pfad pfad={daten.speicherort} /> · verschlüsselt ·{' '}
                    <span className="zahl">{daten.dateigroesse}</span>
                  </p>
                </div>
                <button type="button" className="knopf" disabled={beschaeftigt} onClick={ordnerOeffnen}>
                  Ordner öffnen
                </button>
              </div>
              {ortFehler && (
                <div className="karte__inhalt" style={{ paddingTop: 0 }}>
                  <div className="hinweis hinweis--fehler" role="alert">
                    {ortFehler}
                  </div>
                </div>
              )}
            </section>

            <section className="karte" aria-label="Sicherung">
              <div className="karte__kopf">
                <h2 className="karte__titel">Sicherung</h2>
                <button
                  type="button"
                  className="knopf knopf--haupt"
                  disabled={beschaeftigt || gesperrtFuerAenderung}
                  onClick={jetztSichern}
                >
                  Jetzt sichern
                </button>
              </div>

              <div className="angabe angabe--breit angabe--erste">
                <span className="angabe__name">Ziel</span>
                <span className="angabe__wert">
                  <strong>{daten.ziel === '' ? 'Noch kein Ziel gewählt' : <Pfad pfad={daten.ziel} />}</strong>
                  <span className="angabe__notiz">Ordner auf einem USB-Stick oder Netzlaufwerk</span>
                </span>
                <button
                  type="button"
                  className="knopf"
                  disabled={beschaeftigt || gesperrtFuerAenderung}
                  onClick={zielWaehlen}
                >
                  Ziel wählen
                </button>
              </div>
              {/* U4: an ihrem Ort änderbar (Seitenpanel, geprüft im Kern). */}
              <EinstellungAmOrt
                ort="daten-und-sicherung"
                schluessel="sicherung.automatisch"
                name="Automatisch"
                darstellung="angabe"
              />
              <div className="angabe angabe--breit">
                <span className="angabe__name">Letzte Sicherung</span>
                <span className="angabe__wert">
                  <strong>{daten.letzte ?? 'Noch keine'}</strong>
                </span>
              </div>
              <div className="angabe angabe--breit">
                <span className="angabe__name">Aufbewahrung</span>
                <span className="angabe__wert">
                  <strong>{daten.aufbewahrung}</strong>
                  <span className="angabe__notiz">Ältere werden von selbst entfernt</span>
                </span>
              </div>
              <div className="angabe angabe--breit">
                <span className="angabe__name">Rücksicherung geprüft</span>
                <span className="angabe__wert">
                  <strong>{daten.letzte_pruefung ?? 'Noch nie'}</strong>
                </span>
              </div>

              {meldung && (
                <div className="karte__inhalt" style={{ paddingBottom: 0 }}>
                  <div
                    className={`hinweis hinweis--${meldung.art}`}
                    role={meldung.art === 'fehler' ? 'alert' : 'status'}
                    data-meldung={meldung.art}
                  >
                    {meldung.text}
                  </div>
                </div>
              )}

              <div className="knopfreihe" style={meldung ? { borderTop: 0 } : undefined}>
                <button type="button" className="knopf" disabled={beschaeftigt} onClick={pruefen}>
                  Sicherung prüfen
                </button>
                {gesperrtFuerAenderung && <span className="klein leise">{NUR_ANSEHEN}</span>}
              </div>
            </section>

            {notfall.daten && <Ansichtsfassung ansicht={notfall.daten} onNeu={notfall.setzen} />}
          </div>

          <div className="spalten__schmal">
            <section className="karte" aria-label="Schutz">
              <div className="karte__kopf">
                <h2 className="karte__titel">Schutz</h2>
              </div>
              <div className="karte__inhalt">
                {sperren && (
                  <>
                    <label className="einstellung">
                      {sperren.titel}
                      <select
                        className="auswahl"
                        value={sperren.wert}
                        disabled={beschaeftigt || gesperrtFuerAenderung}
                        onChange={(ereignis) => sperrzeitSetzen(ereignis.target.value)}
                      >
                        {auswahl.map((minuten) => (
                          <option key={minuten} value={minuten}>
                            {minuten} Minuten
                          </option>
                        ))}
                      </select>
                    </label>
                    <p className="klein leise" style={{ marginTop: 6 }}>
                      {sperren.hinweis}
                    </p>
                  </>
                )}
                {gesperrtFuerAenderung && (
                  <p className="klein leise" style={{ marginTop: 6 }}>
                    {NUR_ANSEHEN}
                  </p>
                )}
                {schutzFehler && (
                  <div className="hinweis hinweis--fehler" role="alert" style={{ marginTop: 10 }}>
                    {schutzFehler}
                  </div>
                )}
              </div>
            </section>

            {notfall.daten && <Programmversion version={notfall.daten.version} />}
          </div>
        </div>
      )}
      {notfall.fehler && (
        <div className="hinweis hinweis--fehler" role="alert">
          {notfall.fehler}
        </div>
      )}
    </>
  );
}
