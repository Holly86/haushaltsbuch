// Reiter „Belege“: Archiv aller Dokumente im Original, Filter nach Art und Jahr, Volltext.
import { useCallback, useEffect, useId, useState } from 'react';
import { aufrufen } from '../api';
import { useLaden } from '../buchungen/laden';
import { springen } from '../springen';
import { ImKopf } from '../teile/ImKopf';
import { Seitenpanel } from '../teile/Seitenpanel';
import { SortKopf, useSortierung } from '../teile/Sortieren';
import type { BelegZeile } from '../vertrag/besitz';
import type { BelegAnfrage } from '../vertrag/besitz';
import { useAktion } from './aktion';

export function Belege({ startId }: { startId: number | null }) {
  const [anfrage, setAnfrage] = useState<BelegAnfrage>({ art: '', jahr: '', text: '' });
  const [text, setText] = useState('');
  const [gewaehlt, setGewaehlt] = useState<number | null>(startId);
  // Warten und Ladefehler (mit „Erneut laden“) zeigt der Seitenbereich.
  const { daten } = useLaden('besitz_belege', { anfrage }, true);
  const artId = useId();
  const jahrId = useId();
  const textId = useId();
  const { sortiert, sortierung, waehlen } = useSortierung<BelegZeile>(daten?.belege ?? [], {
    titel: (b) => b.titel,
    art: (b) => b.art.text,
    gegenstand: (b) => b.gegenstand,
  });

  // Der Volltext wartet kurz, bis nicht mehr getippt wird.
  useEffect(() => {
    const uhr = window.setTimeout(() => setAnfrage((alt) => (alt.text === text ? alt : { ...alt, text })), 250);
    return () => window.clearTimeout(uhr);
  }, [text]);

  const schliessen = useCallback(() => {
    const zurueck = gewaehlt;
    setGewaehlt(null);
    if (zurueck !== null) {
      requestAnimationFrame(() => document.querySelector<HTMLElement>(`[data-beleg-zeile="${zurueck}"]`)?.focus());
    }
  }, [gewaehlt]);

  return (
    <>
      {daten && (
        <>
          <ImKopf>
            <label htmlFor={jahrId}>
              <span className="v5-kopftext">Jahr</span>
              <select
                id={jahrId}
                className="auswahl"
                value={anfrage.jahr}
                onChange={(x) => setAnfrage({ ...anfrage, jahr: x.target.value })}
              >
                {daten.jahre.map((j) => (
                  <option key={j.wert} value={j.wert}>
                    {j.text}
                  </option>
                ))}
              </select>
            </label>
          </ImKopf>
          <div className="bz-leiste" role="search" aria-label="Belege filtern">
            <div className="reihe">
              <div className="bz-filter__feld">
                <label htmlFor={artId}>Art</label>
                <select
                  id={artId}
                  className="auswahl"
                  value={anfrage.art}
                  onChange={(x) => setAnfrage({ ...anfrage, art: x.target.value })}
                >
                  {daten.arten.map((a) => (
                    <option key={a.wert} value={a.wert}>
                      {a.text}
                    </option>
                  ))}
                </select>
              </div>
            </div>
            <div className="bz-filter__feld bz-filter__text">
              <label htmlFor={textId}>Im Text suchen</label>
              <input
                id={textId}
                className="eingabe"
                type="search"
                value={text}
                placeholder="z. B. Seriennummer, Händler, Artikel"
                onChange={(x) => setText(x.target.value)}
              />
            </div>
          </div>

          <div className="spalten">
            <section className="karte spalten__breit schiebekasten" aria-label="Belege">
              <div className="tabelle bz-belege">
                <div className="tabelle__kopf">
                  <SortKopf spalte="titel" sortierung={sortierung} onWahl={waehlen}>
                    Beleg
                  </SortKopf>
                  <SortKopf spalte="art" sortierung={sortierung} onWahl={waehlen}>
                    Art
                  </SortKopf>
                  <SortKopf spalte="gegenstand" sortierung={sortierung} onWahl={waehlen}>
                    Gehört zu
                  </SortKopf>
                </div>
                {daten.belege.length === 0 && <p className="karte__leer">{daten.leer}</p>}
                {sortiert.map((b) => (
                  <button
                    key={b.id}
                    type="button"
                    className="tabellenzeile"
                    data-beleg-zeile={b.id}
                    aria-expanded={b.id === gewaehlt}
                    onClick={() => setGewaehlt(b.id)}
                  >
                    <span>
                      <span className="tabellenzeile__name">{b.titel}</span>
                      <span className="tabellenzeile__unter">{b.unter}</span>
                      {b.fundstelle && <span className="bz-fundstelle">„{b.fundstelle}“</span>}
                    </span>
                    <span>
                      <span className={`pille pille--${b.art.ton}`}>{b.art.text}</span>
                    </span>
                    <span className="tabellenzeile__zugang">{b.gegenstand ?? '–'}</span>
                  </button>
                ))}
                <p className="tabelle__fuss" style={{ paddingTop: 12 }}>
                  {daten.zusammenfassung} · Originale bleiben verschlüsselt in der Haushaltsdatei.
                </p>
              </div>
            </section>
            {gewaehlt !== null && <BelegPanel key={gewaehlt} id={gewaehlt} onSchliessen={schliessen} />}
          </div>
        </>
      )}
    </>
  );
}

function BelegPanel({ id, onSchliessen }: { id: number; onSchliessen: () => void }) {
  const { daten, fehler } = useLaden('besitz_beleg', { id });
  const aktion = useAktion();
  const [ziel, setZiel] = useState('');
  const zielId = useId();

  return (
    <Seitenpanel titel={daten?.titel ?? 'Beleg'} onSchliessen={onSchliessen}>
      {(fehler || aktion.fehler) && (
        <div className="karte__inhalt">
          <div className="hinweis hinweis--fehler" role="alert">
            {fehler ?? aktion.fehler}
          </div>
        </div>
      )}
      {daten && (
        <>
          <div className="bz-angaben">
            {daten.angaben.map((a) => (
              <div key={a.name}>
                <span className="bz-angaben__name">{a.name}</span> · {a.wert}
              </div>
            ))}
            {daten.gegenstand && (
              <div>
                <span className="bz-angaben__name">Gehört zu</span> · {daten.gegenstand}
              </div>
            )}
          </div>
          <div className="bz-knoepfe" style={{ paddingTop: 12 }}>
            <button
              type="button"
              className="knopf knopf--klein knopf--text knopf--weiter"
              onClick={() => void aktion.ausfuehren(() => aufrufen('eingang_original_oeffnen', { dokumentId: id }), false)}
            >
              Original öffnen →
            </button>
            {daten.gegenstand_id !== null && (
              <button
                type="button"
                className="knopf knopf--klein knopf--text knopf--weiter"
                onClick={() => springen({ seite: 'besitz', reiter: 'gegenstaende', id: daten.gegenstand_id })}
              >
                Gegenstand ansehen →
              </button>
            )}
            <button type="button" className="knopf knopf--klein knopf--text knopf--weiter" onClick={() => springen({ seite: 'eingang', reiter: null, id })}>
              Im Eingang →
            </button>
          </div>
          <h3 className="bz-titel">Gelesener Text</h3>
          <pre className="bz-text">{daten.text}</pre>
          {!daten.nur_lesen && daten.zuordnen.length > 0 && (
            <div className="bz-formular" style={{ borderTop: '1px solid var(--rand-innen)' }}>
              <div className="feld">
                <label htmlFor={zielId}>{daten.gegenstand ? 'Anderem Gegenstand zuordnen' : 'Einem Gegenstand zuordnen'}</label>
                <select id={zielId} className="auswahl" value={ziel} onChange={(x) => setZiel(x.target.value)}>
                  <option value="">Gegenstand wählen …</option>
                  {daten.zuordnen.map((z) => (
                    <option key={z.wert} value={z.wert}>
                      {z.text}
                    </option>
                  ))}
                </select>
              </div>
              <div>
                <button
                  type="button"
                  className="knopf"
                  disabled={ziel === '' || aktion.laeuft}
                  onClick={() =>
                    void aktion.ausfuehren(() =>
                      aufrufen('besitz_beleg_zuordnen', { dokumentId: id, kaufId: Number(ziel) }),
                    )
                  }
                >
                  Zuordnen
                </button>
              </div>
            </div>
          )}
        </>
      )}
    </Seitenpanel>
  );
}
