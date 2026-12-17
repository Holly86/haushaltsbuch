// U2 · Zählerstand per Foto: „Foto ablesen“ im Seitenpanel des Zählers und das Foto als Beleg einer Ablesung.
// Gelesen, geprüft und formuliert wird alles im Kern (kern::energie::zaehlerfoto); hier wird nur gezeigt.
import { useId, useState, type FormEvent } from 'react';
import { aufrufen } from '../api';
import { useLaden } from '../buchungen/laden';
import { springen } from '../springen';
import type { FotoErgebnis, ZaehlerKarte } from '../vertrag/besitz';
import { useAktion, type Aktion } from './aktion';
import './EnergieFoto.css';
import { DatumFeld } from '../teile/DatumFeld';

/** Führt `schritt` aus (Fehler zeigt `aktion`, danach laden alle Ansichten neu) und gibt das Ergebnis weiter. */
async function mitErgebnis(
  aktion: Aktion,
  schritt: () => Promise<FotoErgebnis | null>,
  weiter: (e: FotoErgebnis) => void,
): Promise<void> {
  const box: { e: FotoErgebnis | null } = { e: null };
  const ok = await aktion.ausfuehren(async () => {
    box.e = await schritt();
  });
  if (ok && box.e) weiter(box.e);
}

const TON_KLASSE: Record<FotoErgebnis['ton'], string> = {
  gut: 'hinweis--gut',
  achtung: 'hinweis--achtung',
  info: 'hinweis--info',
  neutral: 'hinweis--info',
};

/** Inhalt des Panels „Foto ablesen“: Datei wählen, Ergebnis, Rückfrage, selbst eintragen. */
export function FotoAblesen({ z, onFotoAnsehen }: { z: ZaehlerKarte; onFotoAnsehen: (dokumentId: number) => void }) {
  const aktion = useAktion();
  const [ergebnis, setErgebnis] = useState<FotoErgebnis | null>(null);

  const waehlen = () => mitErgebnis(aktion, () => aufrufen('energie_foto_waehlen', { zaehlerId: z.id }), setErgebnis);
  const antworten = (aufgabeId: number, antwort: string) =>
    mitErgebnis(aktion, () => aufrufen('energie_foto_antworten', { aufgabeId, antwort }), setErgebnis);

  const fotos = z.ablesungen.filter((a) => a.foto !== null);

  return (
    <div className="ef-panel">
      <div className="bz-formular">
        <p className="klein leise" style={{ margin: 0 }}>
          Das Foto geht über den Eingang (als „Foto eines Zählerstands“) und wird Beleg der Ablesung. Den Stand liest die
          Texterkennung von Windows. Eingetragen wird nur ein eindeutiger, plausibler Stand – sonst kommt eine Rückfrage.
        </p>
        <div className="reihe">
          <button type="button" className="knopf knopf--dunkel" disabled={aktion.laeuft} onClick={() => void waehlen()}>
            Foto wählen …
          </button>
        </div>
        {aktion.fehler && (
          <div className="hinweis hinweis--fehler" role="alert">
            {aktion.fehler}
          </div>
        )}
        {ergebnis && (
          <div className="ef-ergebnis" aria-live="polite" data-foto-ergebnis={ergebnis.ton}>
            {/* Mit Rückfrage steht alles Nötige in der Frage (wie im Eingang). */}
            {!ergebnis.rueckfrage && <div className={`hinweis ${TON_KLASSE[ergebnis.ton]}`}>{ergebnis.satz}</div>}
            {ergebnis.rueckfrage && (
              <section className="ef-rueckfrage" aria-label="Rückfrage zum Foto">
                <p className="ef-rueckfrage__frage">{ergebnis.rueckfrage.frage}</p>
                <div className="reihe ef-rueckfrage__antworten">
                  {ergebnis.rueckfrage.antworten.map((a) => (
                    <button
                      key={a.kennung}
                      type="button"
                      className="knopf knopf--klein"
                      disabled={aktion.laeuft}
                      onClick={() => void antworten(ergebnis.rueckfrage!.aufgabe_id, a.kennung)}
                    >
                      {a.text}
                    </button>
                  ))}
                </div>
              </section>
            )}
            {ergebnis.selbst_eintragen && !ergebnis.rueckfrage && (
              <SelbstEintragen ergebnis={ergebnis} zaehler={z} onFertig={setErgebnis} />
            )}
            <div className="reihe">
              {ergebnis.ton === 'gut' && (
                <button type="button" className="knopf knopf--klein" onClick={() => onFotoAnsehen(ergebnis.dokument_id)}>
                  Foto ansehen
                </button>
              )}
              <button
                type="button"
                className="knopf knopf--klein knopf--text knopf--weiter"
                onClick={() => springen({ seite: 'eingang', reiter: null, id: ergebnis.dokument_id })}
              >
                Im Eingang →
              </button>
            </div>
          </div>
        )}
      </div>
      {fotos.length > 0 && (
        <>
          <h3 className="bz-titel">Ablesungen mit Foto</h3>
          <div className="ef-liste">
            {fotos.map((a) => (
              <button key={a.id} type="button" className="ef-zeile" onClick={() => onFotoAnsehen(a.foto!)}>
                <span className="zahl">{a.datum}</span>
                <span className="zahl fett">{a.stand}</span>
                <span className="ef-zeile__pfeil">Foto ansehen →</span>
              </button>
            ))}
          </div>
        </>
      )}
    </div>
  );
}

/** Stand von Hand eintragen; das Foto wird trotzdem Beleg der Ablesung. */
function SelbstEintragen({
  ergebnis,
  zaehler,
  onFertig,
}: {
  ergebnis: FotoErgebnis;
  zaehler: ZaehlerKarte;
  onFertig: (e: FotoErgebnis) => void;
}) {
  const aktion = useAktion();
  const [datum, setDatum] = useState(ergebnis.tag);
  const [stand, setStand] = useState('');
  const tagId = useId();
  const standId = useId();

  const speichern = async (ereignis: FormEvent) => {
    ereignis.preventDefault();
    await mitErgebnis(
      aktion,
      () =>
        aufrufen('energie_foto_eintragen', {
          dokumentId: ergebnis.dokument_id,
          zaehlerId: ergebnis.zaehler_id ?? zaehler.id,
          datum,
          stand,
        }),
      onFertig,
    );
  };

  return (
    <form className="ef-selbst" onSubmit={(e) => void speichern(e)} aria-label="Stand selbst eintragen">
      <h3 className="ef-selbst__titel">Stand selbst eintragen</h3>
      <div className="bz-ablesen" style={{ marginTop: 0 }}>
        <div className="feld">
          <label htmlFor={tagId}>Tag</label>
          <DatumFeld id={tagId} wert={datum} onWert={setDatum} />
        </div>
        <div className="feld">
          <label htmlFor={standId}>{`Stand in ${zaehler.einheit}`}</label>
          <input id={standId} className="eingabe" inputMode="decimal" value={stand} onChange={(e) => setStand(e.target.value)} />
        </div>
        <button type="submit" className="knopf knopf--dunkel" disabled={aktion.laeuft}>
          Eintragen
        </button>
      </div>
      {aktion.fehler && (
        <div className="hinweis hinweis--fehler" role="alert" style={{ marginTop: 8 }}>
          {aktion.fehler}
        </div>
      )}
    </form>
  );
}

/** Das Foto einer Ablesung im Panel: Bild, Angaben, Satz, gelesener Text. */
export function FotoBeleg({ dokumentId }: { dokumentId: number }) {
  const { daten, fehler } = useLaden('energie_foto', { dokumentId });
  const aktion = useAktion();

  return (
    <>
      {(fehler || aktion.fehler) && (
        <div className="karte__inhalt">
          <div className="hinweis hinweis--fehler" role="alert">
            {fehler ?? aktion.fehler}
          </div>
        </div>
      )}
      {daten && (
        <>
          {daten.bild ? (
            <figure className="ef-bild">
              <img src={daten.bild} alt={`Foto des Zählers: ${daten.titel}`} />
            </figure>
          ) : (
            daten.hinweis && <div className="hinweis hinweis--info ef-ohne-bild">{daten.hinweis}</div>
          )}
          <div className="bz-angaben">
            {daten.angaben.map((a) => (
              <div key={a.name}>
                <span className="bz-angaben__name">{a.name}</span> · {a.wert}
              </div>
            ))}
          </div>
          {daten.satz && <p className="ef-satz klein">{daten.satz}</p>}
          <div className="bz-knoepfe" style={{ paddingTop: 12 }}>
            <button
              type="button"
              className="knopf knopf--klein knopf--text knopf--weiter"
              onClick={() => void aktion.ausfuehren(() => aufrufen('eingang_original_oeffnen', { dokumentId }), false)}
            >
              Original öffnen →
            </button>
            <button type="button" className="knopf knopf--klein knopf--text knopf--weiter" onClick={() => springen({ seite: 'eingang', reiter: null, id: dokumentId })}>
              Im Eingang →
            </button>
          </div>
          {daten.text.trim() !== '' && (
            <details className="ef-text">
              <summary>Gelesener Text</summary>
              <pre className="bz-text">{daten.text}</pre>
            </details>
          )}
        </>
      )}
    </>
  );
}
