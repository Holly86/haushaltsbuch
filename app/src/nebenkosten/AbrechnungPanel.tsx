// Seitenpanel einer Nebenkostenabrechnung: Angaben, Kennzahlen mit Rechenweg, Fristen, Posten
// (umlagefähig ja/nein mit Grund und Quelle), Hinweise, Einwand und Widerspruch als Entwurf.
import { useState } from 'react';
import { aufrufen } from '../api';
import { useAktion } from '../besitz/aktion';
import { useLaden } from '../buchungen/laden';
import { Rechenweg } from '../teile/Rechenweg';
import { SchreibenEntwurf } from '../teile/SchreibenEntwurf';
import { Seitenpanel } from '../teile/Seitenpanel';
import type { NkDetails, NkPostenZeile, NkWahl } from '../vertrag/nebenkosten';
import type { Schreiben } from '../vertrag/schreiben';
import { AbrechnungFormular } from './AbrechnungFormular';

type Modus = 'ansehen' | 'aendern' | 'widerspruch';

export function AbrechnungPanel({ id, onSchliessen }: { id: number; onSchliessen: () => void }) {
  const { daten, fehler } = useLaden('nebenkosten_details', { id });
  const [modus, setModus] = useState<Modus>('ansehen');

  return (
    <Seitenpanel titel={daten?.titel ?? 'Nebenkostenabrechnung'} onSchliessen={onSchliessen}>
      {fehler && (
        <div className="karte__inhalt">
          <div className="hinweis hinweis--fehler" role="alert">
            {fehler}
          </div>
        </div>
      )}
      {daten && modus === 'ansehen' && <Ansehen d={daten} onModus={setModus} onEntfernt={onSchliessen} />}
      {daten && modus === 'aendern' && (
        <AbrechnungFormular
          start={daten.eingabe}
          arten={daten.arten}
          onFertig={() => setModus('ansehen')}
          onAbbrechen={() => setModus('ansehen')}
        />
      )}
      {daten && modus === 'widerspruch' && <Widerspruch id={daten.id} onZurueck={() => setModus('ansehen')} />}
    </Seitenpanel>
  );
}

function Ansehen({ d, onModus, onEntfernt }: { d: NkDetails; onModus: (m: Modus) => void; onEntfernt: () => void }) {
  const aktion = useAktion();
  const [loeschen, setLoeschen] = useState(false);
  const einwand = (wert: string) => void aktion.ausfuehren(() => aufrufen('nebenkosten_einwand', { id: d.id, wert }));

  return (
    <>
      <div className="bz-angaben">
        {d.angaben.map((a) => (
          <div key={a.name}>
            <span className="bz-angaben__name">{a.name}</span> · {a.wert}
          </div>
        ))}
      </div>
      {d.fehlt && (
        <div className="nk-abstand">
          <div className="hinweis hinweis--info">{d.fehlt}</div>
        </div>
      )}

      <div className="nk-kennzahlen">
        {d.kennzahlen.map((k) => (
          <div key={k.schluessel} className="nk-kennzahl">
            <span className="kennzahl__titel">{k.titel}</span>
            <span className="nk-kennzahl__wert zahl" data-kennzahl={k.schluessel}>
              {k.betrag.text}
            </span>
            {k.untertitel && <span className="klein leise">{k.untertitel}</span>}
            <details className="bz-rechenweg nk-rechenweg">
              <summary>Wie gerechnet?</summary>
              <Rechenweg zeilen={k.rechenweg} ergebnisTitel={k.titel} ergebnis={k.betrag} schluessel={k.schluessel} />
            </details>
          </div>
        ))}
      </div>

      <h3 className="bz-titel">Fristen</h3>
      {d.fristen.map((f) => (
        <div key={f.titel}>
          <div className="bz-frist" data-nk-frist={f.titel}>
            <span className="bz-frist__name">{f.titel}</span>
            <span className={`pille pille--${f.ton}`}>{f.text}</span>
          </div>
          <details className="bz-rechenweg">
            <summary>Wie gerechnet?</summary>
            <ul>
              {f.rechenweg.map((satz) => (
                <li key={satz}>{satz}</li>
              ))}
            </ul>
          </details>
        </div>
      ))}

      <h3 className="bz-titel">Posten</h3>
      <ul className="nk-posten" aria-label="Posten">
        {d.posten.map((p) => (
          <Posten key={p.id} p={p} arten={d.arten} nurLesen={d.nur_lesen} />
        ))}
      </ul>
      <p className="bz-klein">
        {d.posten_hinweis} {d.vergleich_text}
      </p>

      {d.hinweise.length > 0 && (
        <>
          <h3 className="bz-titel">Hinweise</h3>
          <ul className="nk-hinweise">
            {d.hinweise.map((h) => (
              <li key={h}>{h}</li>
            ))}
          </ul>
        </>
      )}

      <h3 className="bz-titel">Einwand</h3>
      <p className="bz-klein">{d.einwand_text}</p>

      {aktion.fehler && (
        <div className="nk-abstand">
          <div className="hinweis hinweis--fehler" role="alert">
            {aktion.fehler}
          </div>
        </div>
      )}

      {!d.nur_lesen && (
        <>
          <div className="knopfreihe">
            <button type="button" className="knopf knopf--dunkel" onClick={() => onModus('widerspruch')}>
              Widerspruch entwerfen
            </button>
            {d.einwand_knoepfe.map((k) => (
              <button key={k.wert} type="button" className="knopf" onClick={() => einwand(k.wert)}>
                {k.text}
              </button>
            ))}
          </div>
          <div className="bz-knoepfe">
            {d.dokument_id !== null && (
              <button
                type="button"
                className="knopf knopf--klein"
                onClick={() =>
                  void aktion.ausfuehren(() => aufrufen('eingang_original_oeffnen', { dokumentId: d.dokument_id ?? 0 }), false)
                }
              >
                Abrechnung ansehen →
              </button>
            )}
            <button type="button" className="knopf knopf--klein" onClick={() => onModus('aendern')}>
              Ändern
            </button>
            {!loeschen ? (
              <button type="button" className="knopf knopf--klein" onClick={() => setLoeschen(true)}>
                Entfernen
              </button>
            ) : (
              <span className="reihe">
                <span className="klein">Entfernen? Das Dokument bleibt im Archiv.</span>
                <button
                  type="button"
                  className="knopf knopf--klein"
                  onClick={() =>
                    void aktion.ausfuehren(() => aufrufen('nebenkosten_entfernen', { id: d.id })).then((ok) => ok && onEntfernt())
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

function Posten({ p, arten, nurLesen }: { p: NkPostenZeile; arten: NkWahl[]; nurLesen: boolean }) {
  const aktion = useAktion();
  const setzen = (art: string) => void aktion.ausfuehren(() => aufrufen('nebenkosten_posten_art', { postenId: p.id, art }));

  return (
    <li className="nk-posten__zeile" data-nk-posten={p.id}>
      <div className="nk-posten__kopf">
        <span className="nk-posten__name">{p.bezeichnung}</span>
        <span className="zahl fett">{p.anteil.text}</span>
      </div>
      {p.unter && <div className="klein leise">{p.unter}</div>}
      <div className="nk-posten__stand">
        <span className={`pille pille--${p.pille.ton}`}>{p.pille.text}</span>
        {p.nicht_umlagefaehig && p.pille.text !== 'nicht umlagefähig' && (
          <span className="klein">davon {p.nicht_umlagefaehig.text}</span>
        )}
        {p.auffaellig && <span className="pille pille--info">auffällig hoch</span>}
      </div>
      <div className="klein leise">
        {p.grund}
        {p.quelle && ` · ${p.quelle}`}
      </div>
      {p.je_qm && <div className="klein leise">{p.je_qm}</div>}
      {p.herkunft && <div className="klein leise">{p.herkunft}</div>}
      {!nurLesen && (p.art === '' || p.vorschlag) && (
        <div className="nk-posten__wahl">
          <select
            className="auswahl"
            aria-label={`Kostenart für „${p.bezeichnung}“`}
            value={p.art}
            disabled={aktion.laeuft}
            onChange={(e) => setzen(e.target.value)}
          >
            {arten.map((a) => (
              <option key={a.wert} value={a.wert}>
                {a.text}
              </option>
            ))}
          </select>
          {p.vorschlag && (
            <button type="button" className="knopf knopf--klein" onClick={() => setzen(p.art)}>
              Bestätigen
            </button>
          )}
        </div>
      )}
      {aktion.fehler && (
        <div className="hinweis hinweis--fehler" role="alert">
          {aktion.fehler}
        </div>
      )}
    </li>
  );
}

function Widerspruch({ id, onZurueck }: { id: number; onZurueck: () => void }) {
  const { daten, fehler } = useLaden('nebenkosten_widerspruch', { id });
  return (
    <div className="bz-formular">
      {fehler && (
        <div className="hinweis hinweis--fehler" role="alert">
          {fehler}
        </div>
      )}
      {daten && <SchreibenEntwurf schreiben={daten as Schreiben} />}
      <div className="reihe">
        <button type="button" className="knopf" onClick={onZurueck}>
          Zurück
        </button>
      </div>
    </div>
  );
}
