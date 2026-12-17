// Seitenpanel eines Steuerfalls: Angaben, Prüfpunkte, Zahlung, Belege, Ändern.
// Alle Texte und Daten kommen fertig aus dem Kern.
import { useId, useState } from 'react';
import { aufrufen } from '../api';
import { useAktion } from '../besitz/aktion';
import { useLaden } from '../buchungen/laden';
import { springen } from '../springen';
import { Seitenpanel } from '../teile/Seitenpanel';
import type { FallDetails, MappeArt, MappePerson } from '../vertrag/steuermappe';
import { FussSpeichern } from '../besitz/Fuss';
import { FallFormular } from './FallFormular';
import { melden } from '../teile/Meldungen';

interface Eigenschaften {
  id: number;
  personen: MappePerson[];
  arten: MappeArt[];
  onSchliessen: () => void;
}

export function FallPanel({ id, personen, arten, onSchliessen }: Eigenschaften) {
  const { daten, fehler } = useLaden('steuermappe_fall', { id });
  const [aendern, setAendern] = useState(false);
  const formId = useId();

  return (
    <Seitenpanel
      titel={daten?.titel ?? 'Steuerfall'}
      untertitel={aendern ? 'Fall ändern' : undefined}
      onSchliessen={onSchliessen}
      fuss={aendern ? <FussSpeichern formId={formId} onAbbrechen={() => setAendern(false)} /> : undefined}
    >
      {fehler && (
        <div className="karte__inhalt">
          <div className="hinweis hinweis--fehler" role="alert">
            {fehler}
          </div>
        </div>
      )}
      {daten && !aendern && <Ansehen d={daten} onAendern={() => setAendern(true)} onEntfernt={onSchliessen} />}
      {daten && aendern && (
        <FallFormular
          start={daten.eingabe}
          personen={personen}
          arten={arten}
          formId={formId}
          onFertig={() => {
            onSchliessen();
            melden('Fall gespeichert.');
          }}
        />
      )}
    </Seitenpanel>
  );
}

function Ansehen({ d, onAendern, onEntfernt }: { d: FallDetails; onAendern: () => void; onEntfernt: () => void }) {
  const aktion = useAktion();
  const [loeschen, setLoeschen] = useState(false);
  const [zahlungWahl, setZahlungWahl] = useState(d.zahlung.auswahl[0]?.wert ?? '');
  const [belegWahl, setBelegWahl] = useState(d.beleg_auswahl[0]?.wert ?? '');
  const zahlungFeld = useId();
  const belegFeld = useId();

  const zahlung = (wahl: string) => void aktion.ausfuehren(() => aufrufen('steuermappe_zahlung', { fallId: d.id, wahl }));
  const beleg = (wahl: string) => void aktion.ausfuehren(() => aufrufen('steuermappe_beleg', { fallId: d.id, wahl }));

  return (
    <>
      <div className="sm-angaben">
        <div>
          <span className={`pille pille--${d.status.ton}`}>{d.status.text}</span>
        </div>
        {d.angaben.map((a) => (
          <div key={a.name}>
            <span className="sm-angaben__name">{a.name}</span> · {a.wert}
          </div>
        ))}
      </div>
      <p className="sm-klein">{d.art_hinweis}</p>

      {d.pruefpunkte.length > 0 && (
        <>
          <h3 className="sm-titel">Prüfung</h3>
          {d.pruefpunkte.map((p) => (
            <div key={p.schluessel} className="sm-pruef">
              <span className={`pille pille--${p.ton}`}>{p.ton === 'achtung' ? 'fehlt' : 'Hinweis'}</span>
              <span className="sm-pruef__inhalt">{p.text}</span>
            </div>
          ))}
        </>
      )}

      <h3 className="sm-titel">Zahlung</h3>
      <div className="sm-block" data-zahlung>
        <span>{d.zahlung.text}</span>
        {d.zahlung.umsatz_id !== null && d.zahlung.sprung_text && (
          <div>
            <button
              type="button"
              className="knopf knopf--klein knopf--text knopf--weiter"
              onClick={() => springen({ seite: 'geld', reiter: 'buchungen', id: d.zahlung.umsatz_id })}
            >
              {d.zahlung.sprung_text} →
            </button>
          </div>
        )}
        {!d.nur_lesen && d.zahlung.vorschlaege.length > 0 && (
          <>
            <span className="klein leise">Passt eine dieser Buchungen?</span>
            {d.zahlung.vorschlaege.map((v) => (
              <div key={v.wert} className="sm-block__zeile">
                <span>{v.text}</span>
                <button type="button" className="knopf knopf--klein" onClick={() => zahlung(v.wert)}>
                  Zuordnen
                </button>
              </div>
            ))}
          </>
        )}
        {!d.nur_lesen && d.zahlung.auswahl.length > 0 && (
          <div className="sm-waehlen">
            <div className="feld">
              <label htmlFor={zahlungFeld}>Zahlung zuordnen</label>
              <select id={zahlungFeld} className="auswahl" value={zahlungWahl} onChange={(x) => setZahlungWahl(x.target.value)}>
                {d.zahlung.auswahl.map((w) => (
                  <option key={w.wert} value={w.wert}>
                    {w.text}
                  </option>
                ))}
              </select>
            </div>
            <button type="button" className="knopf knopf--klein" disabled={!zahlungWahl} onClick={() => zahlung(zahlungWahl)}>
              Zuordnen
            </button>
          </div>
        )}
        {!d.nur_lesen && (
          <div className="sm-pruef__knoepfe">
            {d.zahlung.weitere.map((w) => (
              <button key={w.wert} type="button" className="knopf knopf--klein" onClick={() => zahlung(w.wert)}>
                {w.text}
              </button>
            ))}
          </div>
        )}
      </div>

      <h3 className="sm-titel">Belege</h3>
      <div className="sm-block">
        {d.belege.length === 0 && !d.beleg_papier && <span className="klein leise">Noch kein Beleg.</span>}
        {d.belege.map((b) => (
          <div key={b.dokument_id} className="sm-block__zeile">
            <button
              type="button"
              className="knopf knopf--klein knopf--text knopf--weiter"
              onClick={() => void aktion.ausfuehren(() => aufrufen('eingang_original_oeffnen', { dokumentId: b.dokument_id }), false)}
            >
              {b.text} →
            </button>
            {!d.nur_lesen && (
              <button type="button" className="knopf knopf--klein" onClick={() => beleg(`weg:${b.dokument_id}`)}>
                Abhängen
              </button>
            )}
          </div>
        ))}
        {!d.nur_lesen && (
          <label className="sm-haken">
            <input type="checkbox" checked={d.beleg_papier} onChange={(x) => beleg(x.target.checked ? 'papier' : 'kein_papier')} />
            Beleg liegt auf Papier vor
          </label>
        )}
        {d.nur_lesen && d.beleg_papier && <span>Beleg liegt auf Papier vor.</span>}
        {!d.nur_lesen && d.beleg_auswahl.length > 0 && (
          <div className="sm-waehlen">
            <div className="feld">
              <label htmlFor={belegFeld}>Dokument aus dem Eingang anhängen</label>
              <select id={belegFeld} className="auswahl" value={belegWahl} onChange={(x) => setBelegWahl(x.target.value)}>
                {d.beleg_auswahl.map((w) => (
                  <option key={w.wert} value={w.wert}>
                    {w.text}
                  </option>
                ))}
              </select>
            </div>
            <button type="button" className="knopf knopf--klein" disabled={!belegWahl} onClick={() => beleg(belegWahl)}>
              Anhängen
            </button>
          </div>
        )}
      </div>

      {aktion.fehler && (
        <div className="karte__inhalt">
          <div className="hinweis hinweis--fehler" role="alert">
            {aktion.fehler}
          </div>
        </div>
      )}

      {!d.nur_lesen && (
        <div className="knopfreihe">
          <button type="button" className="knopf knopf--dunkel" onClick={onAendern}>
            Ändern
          </button>
          {!loeschen ? (
            <button type="button" className="knopf" onClick={() => setLoeschen(true)}>
              Entfernen
            </button>
          ) : (
            <span className="reihe">
              <span className="klein">Fall entfernen? Buchung und Dokumente bleiben.</span>
              <button
                type="button"
                className="knopf knopf--klein"
                onClick={() =>
                  void aktion.ausfuehren(() => aufrufen('steuermappe_fall_entfernen', { id: d.id })).then((ok) => ok && onEntfernt())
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
      )}
    </>
  );
}
