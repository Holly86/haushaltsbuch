import { useState } from 'react';
import { aufrufen, fehlertext } from '../api';
import { useAnsicht } from '../ansicht';
import { Pfad } from '../teile/Pfad';
import { Ansichtsfassung } from '../notfall/Ansichtsfassung';
import { Programmversion } from '../notfall/Programmversion';
import { EinstellungAmOrt } from '../einstellungen/EinstellungAmOrt';
import '../einstellungen/einstellungen.css';
import { Abschnitt } from '../teile/Abschnitt';
import { Hilfe } from '../teile/Hilfe';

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

/** System › Daten und Sicherung (V6: aufklappbare Abschnitte; Sicherung offen, der Rest zu). */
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
        <div className="sy-stapel">
          <Abschnitt
            titel="Sicherung"
            merken="sicherung.sicherung"
            offen
            status={
              daten.ziel === '' ? (
                <span className="pille pille--achtung">kein Ziel gewählt</span>
              ) : undefined
            }
            kurz={`Letzte Sicherung: ${daten.letzte ?? 'Noch keine'}`}
            aktionen={
              <button
                type="button"
                className="knopf knopf--haupt"
                disabled={beschaeftigt || gesperrtFuerAenderung}
                onClick={jetztSichern}
              >
                Jetzt sichern
              </button>
            }
            merkmale={{ 'aria-label': 'Sicherung' }}
          >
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
            {/* U4: an ihrem Ort änderbar (Dialog, geprüft im Kern). */}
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
              <button type="button" className="knopf" disabled={beschaeftigt} onClick={pruefen}>
                Sicherung prüfen
              </button>
            </div>
            {gesperrtFuerAenderung && <p className="karte__inhalt klein leise">{NUR_ANSEHEN}</p>}
          </Abschnitt>

          {meldung && (
            <div
              className={`hinweis hinweis--${meldung.art}`}
              role={meldung.art === 'fehler' ? 'alert' : 'status'}
              data-meldung={meldung.art}
            >
              {meldung.text}
            </div>
          )}

          <Abschnitt
            titel="Wo die Daten liegen"
            merken="sicherung.ort"
            kurz={daten.ordner}
            merkmale={{ 'aria-label': 'Wo die Daten liegen' }}
          >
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
          </Abschnitt>

          <Abschnitt
            titel="Schutz"
            merken="sicherung.schutz"
            offen={schutzFehler !== null}
            kurz={sperren ? `${sperren.titel}: ${sperren.wert} Minuten` : undefined}
            merkmale={{ 'aria-label': 'Schutz' }}
          >
            <div className="karte__inhalt">
              {sperren && (
                <>
                  <label className="einstellung">
                    <span>
                      {sperren.titel} <Hilfe titel={sperren.titel}>{sperren.hinweis}</Hilfe>
                    </span>
                    <select
                      className="auswahl sy-schalter"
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
          </Abschnitt>

          {notfall.daten && <Ansichtsfassung ansicht={notfall.daten} onNeu={notfall.setzen} />}
          {notfall.daten && <Programmversion version={notfall.daten.version} />}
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
