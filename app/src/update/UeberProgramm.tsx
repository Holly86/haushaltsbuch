// Schritt 8 · R · Hilfe: Abschnitt „Über das Haushaltsbuch“ mit der laufenden Version (aus dem Programm),
// Lizenz und dem Weg zu den Updates.
import { useAnsicht } from '../ansicht';
import { springen } from '../springen';
import { Abschnitt } from '../teile/Abschnitt';
import './update.css';

export function UeberProgramm() {
  const { daten } = useAnsicht('update_ansicht');
  return (
    <Abschnitt
      titel="Über das Haushaltsbuch"
      merken="hilfe.ueber"
      kurz={daten?.version}
      merkmale={{ 'aria-label': 'Über das Haushaltsbuch', 'data-hilfe-ueber': '' }}
    >
      <div className="karte__inhalt up-ueber">
        <p>
          <strong data-ueber-version>{daten?.version ?? ''}</strong>
          {daten?.stand === 'neu' && <span> · {daten.text}</span>}
        </p>
        <p>
          Freie Software unter der GNU General Public License, Version 3 oder später. Quelltext, Versionen und
          Neuigkeiten: github.com/Holly86/haushaltsbuch
        </p>
        <p>
          Ihre Daten liegen nur in Ihrer verschlüsselten Haushaltsdatei. Das Programm hat kein Benutzerkonto und sendet
          keine Nutzungsdaten. Nach außen spricht es nur mit Diensten, die Sie selbst einschalten (KI, Paperless), und –
          abschaltbar – mit GitHub, um nach Updates zu suchen.
        </p>
        {/* Schritt 10 · B: Die Schriften liegen dem Programm bei; ihre Lizenz verlangt die Nennung. */}
        <p data-ueber-schriften>
          Schriften: Bricolage Grotesque, Instrument Sans und JetBrains Mono – jeweils unter der SIL Open Font License 1.1. Sie liegen dem
          Programm bei und werden nicht aus dem Internet geladen.
        </p>
        <div className="up-ueber__knoepfe">
          <button
            type="button"
            className="knopf knopf--klein knopf--text knopf--weiter"
            onClick={() => springen({ seite: 'einstellungen', reiter: 'daten-und-sicherung', id: null })}
          >
            Version und Updates →
          </button>
        </div>
      </div>
    </Abschnitt>
  );
}
