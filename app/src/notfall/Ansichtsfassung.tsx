// T5 · System › Daten und Sicherung: Abschnitt „Ansichtsfassung“ (V6: aufklappbar).
// Alle Texte kommen fertig aus dem Kern (notfall_ansicht); hier wird nur angezeigt.
import { useState } from 'react';
import { aufrufen, fehlertext } from '../api';
import type { NotfallAnsicht } from '../vertrag/notfall';
import { Abschnitt } from '../teile/Abschnitt';
import { PassphraseDialog } from './PassphraseDialog';
import './notfall.css';

interface Eigenschaften {
  ansicht: NotfallAnsicht;
  onNeu: (ansicht: NotfallAnsicht) => void;
}

interface Meldung {
  art: 'gut' | 'fehler';
  text: string;
}

export function Ansichtsfassung({ ansicht, onNeu }: Eigenschaften) {
  const [dialog, setDialog] = useState(false);
  const [meldung, setMeldung] = useState<Meldung | null>(null);
  const [beschaeftigt, setBeschaeftigt] = useState(false);

  const umschalten = async (an: boolean) => {
    setBeschaeftigt(true);
    setMeldung(null);
    try {
      onNeu(await aufrufen('notfall_mit_sicherung_setzen', { an }));
    } catch (grund) {
      setMeldung({ art: 'fehler', text: fehlertext(grund) });
    } finally {
      setBeschaeftigt(false);
    }
  };

  const gespeichert = async (text: string) => {
    setDialog(false);
    setMeldung({ art: 'gut', text });
    try {
      onNeu(await aufrufen('notfall_ansicht'));
    } catch {
      // Die Meldung bleibt; die Zeile „Zuletzt gespeichert“ aktualisiert sich beim nächsten Öffnen.
    }
  };

  return (
    <>
      <Abschnitt
        titel="Ansichtsfassung"
        merken="sicherung.ansichtsfassung"
        status={<span className="pille pille--neutral">für den Notfall</span>}
        kurz={`Zuletzt gespeichert: ${ansicht.letzte ?? 'Noch nie'}`}
        aktionen={
          <button
            type="button"
            className="knopf"
            disabled={beschaeftigt}
            onClick={() => {
              setMeldung(null);
              setDialog(true);
            }}
          >
            Ansichtsfassung speichern …
          </button>
        }
        merkmale={{ 'aria-label': 'Ansichtsfassung', 'data-notfall': '' }}
      >
        <div className="karte__inhalt" style={{ paddingBottom: 0 }}>
          <p className="klein leise" style={{ margin: 0 }}>
            {ansicht.text}
          </p>
        </div>
        <div className="angabe angabe--breit" style={{ marginTop: 12 }}>
          <span className="angabe__name">Inhalt</span>
          <span className="angabe__wert">
            <ul className="nf-liste">
              {ansicht.inhalt.map((punkt) => (
                <li key={punkt}>{punkt}</li>
              ))}
            </ul>
          </span>
        </div>
        <div className="angabe angabe--breit">
          <span className="angabe__name">Schutz</span>
          <span className="angabe__wert">
            <strong>{ansicht.schutz}</strong>
          </span>
        </div>
        <div className="angabe angabe--breit">
          <span className="angabe__name">Zuletzt gespeichert</span>
          <span className="angabe__wert">
            <strong data-notfall-letzte>{ansicht.letzte ?? 'Noch nie'}</strong>
          </span>
        </div>
        <div className="angabe angabe--breit">
          <span className="angabe__name">Mit der Sicherung</span>
          <span className="angabe__wert">
            <label className="nf-haken">
              <input
                type="checkbox"
                checked={ansicht.mit_sicherung}
                disabled={beschaeftigt || ansicht.nur_lesen}
                onChange={(e) => void umschalten(e.target.checked)}
              />
              <span>
                <strong>{ansicht.mit_sicherung_titel}</strong>
                <span className="angabe__notiz">{ansicht.mit_sicherung_hinweis}</span>
              </span>
            </label>
          </span>
        </div>
        </Abschnitt>
      {/* Der Dialog steht außerhalb des Abschnitts: „speichern …“ geht auch, wenn er zu ist. */}
      {dialog && <PassphraseDialog onFertig={gespeichert} onAbbruch={() => setDialog(false)} />}
      {/* Ergebnis und Fehler stehen unter dem Abschnitt – sichtbar, auch wenn er zu ist. */}
      {meldung && (
        <div
          className={`hinweis hinweis--${meldung.art}`}
          role={meldung.art === 'fehler' ? 'alert' : 'status'}
          data-notfall-meldung={meldung.art}
        >
          {meldung.text}
        </div>
      )}
    </>
  );
}
