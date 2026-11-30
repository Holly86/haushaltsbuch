// Seitenpanel „Schwärzen“: Anschrift und weitere Begriffe eintragen, Probe „So würde gesendet“.
import { useState } from 'react';
import { aufrufen, fehlertext } from '../api';
import { Seitenpanel } from '../teile/Seitenpanel';
import type { KiAnsicht, KiProbe } from '../vertrag/ki';

interface Eigenschaften {
  ansicht: KiAnsicht;
  gesperrt: boolean;
  setzen: (schluessel: string, wert: string) => Promise<boolean>;
  onSchliessen: () => void;
}

export function SchwaerzenPanel({ ansicht, gesperrt, setzen, onSchliessen }: Eigenschaften) {
  const s = ansicht.schwaerzen;
  const [anschrift, setAnschrift] = useState(s.anschrift);
  const [begriffe, setBegriffe] = useState(s.begriffe);
  const [text, setText] = useState(s.beispieltext);
  const [probe, setProbe] = useState<KiProbe>(s.probe);
  const [fehler, setFehler] = useState<string | null>(null);
  const [gespeichert, setGespeichert] = useState(false);

  async function ausprobieren(mitText: string) {
    setFehler(null);
    try {
      setProbe(await aufrufen('ki_schwaerzen_probe', { text: mitText }));
    } catch (grund) {
      setFehler(fehlertext(grund));
    }
  }

  async function speichern() {
    setGespeichert(false);
    const gut = (await setzen('ki.anschrift', anschrift)) && (await setzen('ki.schwaerzen_begriffe', begriffe));
    if (gut) {
      setGespeichert(true);
      await ausprobieren(text);
    }
  }

  return (
    <Seitenpanel titel="Schwärzen" onSchliessen={onSchliessen} schwebend>
      <div className="karte__inhalt ki-felder">
        <p className="klein leise">
          Namen der Personen und IBANs der Konten kommen von selbst aus dem Haushalt. Hier ergänzen Sie, was sonst noch
          nie hinausgehen soll.
        </p>
        <label className="feld">
          Eigene Anschrift
          <textarea
            className="eingabe ki-text"
            rows={3}
            value={anschrift}
            disabled={gesperrt}
            placeholder={'Straße und Hausnummer\nPostleitzahl und Ort'}
            onChange={(e) => setAnschrift(e.target.value)}
          />
          <small>Je Zeile ein Teil.</small>
        </label>
        <label className="feld">
          Weitere Begriffe
          <textarea
            className="eingabe ki-text"
            rows={4}
            value={begriffe}
            disabled={gesperrt}
            onChange={(e) => setBegriffe(e.target.value)}
          />
          <small>Je Zeile ein Begriff, z. B. Steuer-ID, Kundennummer, Geburtsdatum, Name eines Kindes.</small>
        </label>
        <div className="ki-zeile">
          <button type="button" className="knopf knopf--dunkel" disabled={gesperrt} onClick={speichern}>
            Speichern
          </button>
          {gespeichert && (
            <span className="klein leise" role="status">
              Gespeichert.
            </span>
          )}
        </div>
      </div>

      <h3 className="abschnitt-titel">Probe – es wird nichts gesendet</h3>
      <div className="karte__inhalt ki-felder" style={{ paddingTop: 6 }}>
        <label className="feld">
          Beispieltext
          <textarea className="eingabe ki-text" rows={5} value={text} onChange={(e) => setText(e.target.value)} />
        </label>
        <div className="ki-zeile">
          <button type="button" className="knopf" onClick={() => ausprobieren(text)}>
            So würde gesendet
          </button>
        </div>
        {fehler && (
          <div className="hinweis hinweis--fehler" role="alert">
            {fehler}
          </div>
        )}
        <pre className="ki-probe" aria-label="So würde gesendet" data-probe={probe.sicher ? 'sicher' : 'unsicher'}>
          {probe.gesendet}
        </pre>
        <div className={`hinweis hinweis--${probe.sicher ? 'gut' : 'achtung'}`} role="status">
          {probe.text}
        </div>
      </div>
    </Seitenpanel>
  );
}
