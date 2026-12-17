// Seitenpanel eines Gegenstands: Angaben, Fristen mit Rechenweg, Belege, Zahlung, Rückgabe,
// Mängel-Schreiben und Ändern. Alle Texte und Daten kommen fertig aus dem Kern.
import { useId, useState } from 'react';
import { aufrufen } from '../api';
import { useLaden } from '../buchungen/laden';
import { springen } from '../springen';
import { SchreibenEntwurf } from '../teile/SchreibenEntwurf';
import { Seitenpanel } from '../teile/Seitenpanel';
import type { GegenstandDetails } from '../vertrag/besitz';
import type { Schreiben } from '../vertrag/schreiben';
import { useAktion } from './aktion';
import { FussSpeichern } from './Fuss';
import { GegenstandFormular } from './GegenstandFormular';
import { melden } from '../teile/Meldungen';

interface Eigenschaften {
  id: number;
  onSchliessen: () => void;
}

type Modus = 'ansehen' | 'aendern' | 'schreiben';

export function GegenstandPanel({ id, onSchliessen }: Eigenschaften) {
  const { daten, fehler } = useLaden('besitz_gegenstand', { id });
  const [modus, setModus] = useState<Modus>('ansehen');
  const formId = useId();

  return (
    <Seitenpanel
      titel={daten?.name ?? 'Gegenstand'}
      untertitel={modus === 'aendern' ? 'Gegenstand ändern' : modus === 'schreiben' ? 'Mängel-Schreiben' : undefined}
      onSchliessen={onSchliessen}
      fuss={modus === 'aendern' ? <FussSpeichern formId={formId} onAbbrechen={() => setModus('ansehen')} /> : undefined}
    >
      {fehler && (
        <div className="karte__inhalt">
          <div className="hinweis hinweis--fehler" role="alert">
            {fehler}
          </div>
        </div>
      )}
      {daten && modus === 'ansehen' && <Ansehen d={daten} onModus={setModus} onEntfernt={onSchliessen} />}
      {daten && modus === 'aendern' && (
        <GegenstandFormular start={daten.eingabe} formId={formId} onFertig={() => {
            onSchliessen();
            melden(`„${daten.name}“ gespeichert.`);
          }}
        />
      )}
      {daten && modus === 'schreiben' && <Maengel d={daten} onZurueck={() => setModus('ansehen')} />}
    </Seitenpanel>
  );
}

function Ansehen({
  d,
  onModus,
  onEntfernt,
}: {
  d: GegenstandDetails;
  onModus: (m: Modus) => void;
  onEntfernt: () => void;
}) {
  const aktion = useAktion();
  const [loeschen, setLoeschen] = useState(false);
  const rechenwegId = useId();

  const zahlung = (wahl: string) => void aktion.ausfuehren(() => aufrufen('besitz_zahlung', { kaufId: d.id, wahl }));
  const rueckgabe = (wahl: string) =>
    void aktion.ausfuehren(() => aufrufen('besitz_rueckgabe', { kaufId: d.id, wahl }));

  return (
    <>
      <div className="bz-angaben">
        {d.angaben.map((a) => (
          <div key={a.name}>
            <span className="bz-angaben__name">{a.name}</span> · {a.wert}
          </div>
        ))}
        <div>
          <span className="bz-angaben__name">Zahlung</span> · {d.zahlung.text}
        </div>
      </div>

      <h3 className="bz-titel">Fristen</h3>
      {d.fristen.map((f) => (
        <div key={f.art} className="bz-frist" data-frist={f.art}>
          <span className="bz-frist__name">{f.titel}</span>
          <span className="zahl bz-frist__datum">{f.datum}</span>
          <span className={`pille pille--${f.pille.ton}`}>{f.pille.text}</span>
        </div>
      ))}
      <p className="bz-klein">{d.fristen_hinweis}</p>
      <details className="bz-rechenweg">
        <summary id={rechenwegId}>Wie gerechnet?</summary>
        {d.fristen.map((f) => (
          <div key={f.art} aria-describedby={rechenwegId}>
            <strong>{f.titel}</strong>
            <ul>
              {f.rechenweg.map((satz) => (
                <li key={satz}>{satz}</li>
              ))}
            </ul>
          </div>
        ))}
      </details>

      {(d.positionen.length > 1 || (d.positionen[0] && d.positionen[0].text !== d.name)) && (
        <>
          <h3 className="bz-titel">Positionen</h3>
          <ul className="rechenweg">
            {d.positionen.map((p, i) => (
              <li key={i}>
                <span>{p.text}</span>
                <span className="zahl">{p.betrag.text}</span>
              </li>
            ))}
          </ul>
        </>
      )}

      <h3 className="bz-titel">Belege</h3>
      <div className="bz-knoepfe">
        {d.belege.map((b) => (
          <button
            key={b.dokument_id}
            type="button"
            className="knopf knopf--klein knopf--text knopf--weiter"
            onClick={() => void aktion.ausfuehren(() => aufrufen('eingang_original_oeffnen', { dokumentId: b.dokument_id }), false)}
          >
            {b.text} →
          </button>
        ))}
        {d.zahlung.umsatz_id !== null && d.zahlung.sprung_text && (
          <button
            type="button"
            className="knopf knopf--klein knopf--text knopf--weiter"
            onClick={() => springen({ seite: 'geld', reiter: 'buchungen', id: d.zahlung.umsatz_id })}
          >
            {d.zahlung.sprung_text} →
          </button>
        )}
        {d.belege.length === 0 && d.zahlung.umsatz_id === null && <span className="klein leise">Noch kein Beleg.</span>}
      </div>

      {!d.nur_lesen && d.zahlung.vorschlaege.length > 0 && (
        <div className="bz-zahlung" aria-label="Passende Buchungen">
          <span className="klein leise">Passt eine dieser Buchungen?</span>
          {d.zahlung.vorschlaege.map((v) => (
            <div key={v.wert} className="bz-zahlung__vorschlag">
              <span>{v.text}</span>
              <button type="button" className="knopf knopf--klein" onClick={() => zahlung(v.wert)}>
                Verknüpfen
              </button>
            </div>
          ))}
        </div>
      )}

      {d.rueckgabe && <p className="bz-klein">{d.rueckgabe.text}</p>}

      {aktion.fehler && (
        <div className="karte__inhalt">
          <div className="hinweis hinweis--fehler" role="alert">
            {aktion.fehler}
          </div>
        </div>
      )}

      {!d.nur_lesen && (
        <>
          <div className="knopfreihe">
            {d.rueckgabe?.knoepfe.slice(0, 1).map((k) => (
              <button key={k.wert} type="button" className="knopf knopf--dunkel" onClick={() => rueckgabe(k.wert)}>
                {k.text}
              </button>
            ))}
            <button type="button" className="knopf" onClick={() => onModus('schreiben')}>
              Mängel-Schreiben entwerfen
            </button>
          </div>
          <div className="bz-knoepfe">
            {d.rueckgabe?.knoepfe.slice(1).map((k) => (
              <button key={k.wert} type="button" className="knopf knopf--klein" onClick={() => rueckgabe(k.wert)}>
                {k.text}
              </button>
            ))}
            {d.zahlung.weitere.map((w) => (
              <button key={w.wert} type="button" className="knopf knopf--klein" onClick={() => zahlung(w.wert)}>
                {w.text}
              </button>
            ))}
            <button type="button" className="knopf knopf--klein" onClick={() => onModus('aendern')}>
              Ändern
            </button>
            {!loeschen ? (
              <button type="button" className="knopf knopf--klein" onClick={() => setLoeschen(true)}>
                Entfernen
              </button>
            ) : (
              <span className="reihe">
                <span className="klein">Entfernen? Die Belege bleiben im Archiv.</span>
                <button
                  type="button"
                  className="knopf knopf--klein"
                  onClick={() =>
                    void aktion
                      .ausfuehren(() => aufrufen('besitz_gegenstand_entfernen', { id: d.id }))
                      .then((ok) => ok && onEntfernt())
                  }
                >
                  Ja, entfernen
                </button>
                <button type="button" className="knopf knopf--klein" onClick={() => setLoeschen(false)}>
                  Nein
                </button>
              </span>
            )}
          </div>
        </>
      )}
    </>
  );
}

function Maengel({ d, onZurueck }: { d: GegenstandDetails; onZurueck: () => void }) {
  const [text, setText] = useState('');
  const [schreiben, setSchreiben] = useState<Schreiben | null>(null);
  const aktion = useAktion();
  const feld = useId();

  const entwerfen = () =>
    void aktion.ausfuehren(async () => {
      setSchreiben(await aufrufen('besitz_maengel_schreiben', { kaufId: d.id, beschreibung: text }));
    }, false);

  return (
    <div className="bz-formular">
      <div className="feld">
        <label htmlFor={feld}>Was ist kaputt? Seit wann?</label>
        <textarea
          id={feld}
          className="eingabe"
          rows={3}
          value={text}
          onChange={(x) => setText(x.target.value)}
          placeholder="z. B. Die Naht an der linken Armlehne ist nach drei Wochen gerissen."
        />
      </div>
      <div className="reihe">
        <button type="button" className="knopf knopf--dunkel" disabled={aktion.laeuft} onClick={entwerfen}>
          Entwurf erstellen
        </button>
        <button type="button" className="knopf" onClick={onZurueck}>
          Zurück
        </button>
      </div>
      {aktion.fehler && (
        <div className="hinweis hinweis--fehler" role="alert">
          {aktion.fehler}
        </div>
      )}
      {schreiben && <SchreibenEntwurf schreiben={schreiben} />}
    </div>
  );
}
