// Seitenpanel einer Nebenkostenabrechnung: Angaben, Kennzahlen mit Rechenweg, Fristen, Posten
// (umlagefähig ja/nein mit Grund und Quelle), Hinweise, Einwand und Widerspruch als Entwurf.
import { useId, useState } from 'react';
import { aufrufen } from '../api';
import { useAktion } from '../besitz/aktion';
import { useLaden } from '../buchungen/laden';
import { FussSpeichern } from '../besitz/Fuss';
import { Abschnitt } from '../teile/Abschnitt';
import { Dialog } from '../teile/Dialog';
import { Kennzahl as KennzahlKachel } from '../teile/Kennzahl';
import { Rechenweg } from '../teile/Rechenweg';
import { SchreibenEntwurf } from '../teile/SchreibenEntwurf';
import { Seitenpanel } from '../teile/Seitenpanel';
import type { Kennzahl } from '../vertrag';
import type { NkDetails, NkPostenZeile, NkWahl } from '../vertrag/nebenkosten';
import type { Schreiben } from '../vertrag/schreiben';
import { AbrechnungFormular } from './AbrechnungFormular';
import { melden } from '../teile/Meldungen';
import { Hinweis } from '../teile/Hinweis';

type Modus = 'ansehen' | 'aendern' | 'widerspruch';

export function AbrechnungPanel({ id, onSchliessen }: { id: number; onSchliessen: () => void }) {
  const { daten, fehler } = useLaden('nebenkosten_details', { id });
  const [modus, setModus] = useState<Modus>('ansehen');
  const [loeschen, setLoeschen] = useState(false);
  const aktion = useAktion();
  const formId = useId();

  // Fußleiste je Modus: Ansehen = Nebenaktionen links, „Widerspruch entwerfen“ rechts;
  // Ändern = Abbrechen und Speichern; Widerspruch = Zurück.
  const fuss = !daten ? undefined : modus === 'aendern' ? (
    <FussSpeichern formId={formId} onAbbrechen={() => setModus('ansehen')} />
  ) : modus === 'widerspruch' ? (
    <button type="button" className="knopf" onClick={() => setModus('ansehen')}>
      Zurück
    </button>
  ) : daten.nur_lesen ? undefined : (
    <>
      <span className="bz-fuss-links">
        {!loeschen ? (
          <button type="button" className="knopf" onClick={() => setLoeschen(true)}>
            Entfernen
          </button>
        ) : (
          <>
            <span className="klein">Entfernen? Das Dokument bleibt im Archiv.</span>
            <button
              type="button"
              className="knopf"
              onClick={() =>
                void aktion.ausfuehren(() => aufrufen('nebenkosten_entfernen', { id: daten.id })).then((ok) => ok && (onSchliessen(), melden('Abrechnung entfernt.')))
              }
            >
              Ja, entfernen
            </button>
            <button type="button" className="knopf" onClick={() => setLoeschen(false)}>
              Nein
            </button>
          </>
        )}
      </span>
      {daten.dokument_id !== null && (
        <button
          type="button"
          className="knopf knopf--text knopf--weiter"
          onClick={() =>
            void aktion.ausfuehren(() => aufrufen('eingang_original_oeffnen', { dokumentId: daten.dokument_id ?? 0 }), false)
          }
        >
          Abrechnung ansehen →
        </button>
      )}
      <button type="button" className="knopf" onClick={() => setModus('aendern')}>
        Ändern
      </button>
      <button type="button" className="knopf knopf--haupt" onClick={() => setModus('widerspruch')}>
        Widerspruch entwerfen
      </button>
    </>
  );

  return (
    <Seitenpanel
      titel={daten?.titel ?? 'Nebenkostenabrechnung'}
      untertitel={modus === 'aendern' ? 'Abrechnung ändern' : modus === 'widerspruch' ? 'Widerspruch als Entwurf' : 'Prüfung der Abrechnung'}
      breite="breit"
      onSchliessen={onSchliessen}
      fuss={fuss}
    >
      {fehler && (
        <div className="karte__inhalt">
          <div className="hinweis hinweis--fehler" role="alert">
            {fehler}
          </div>
        </div>
      )}
      {aktion.fehler && (
        <div className="nk-abstand">
          <div className="hinweis hinweis--fehler" role="alert">
            {aktion.fehler}
          </div>
        </div>
      )}
      {daten && modus === 'ansehen' && <Ansehen d={daten} />}
      {daten && modus === 'aendern' && (
        <AbrechnungFormular start={daten.eingabe} arten={daten.arten} formId={formId} onFertig={() => {
            onSchliessen();
            melden('Abrechnung gespeichert.');
          }} />
      )}
      {daten && modus === 'widerspruch' && <Widerspruch id={daten.id} />}
    </Seitenpanel>
  );
}

function Ansehen({ d }: { d: NkDetails }) {
  const aktion = useAktion();
  const [rechenweg, setRechenweg] = useState<Kennzahl | null>(null);
  const einwand = (wert: string) => void aktion.ausfuehren(() => aufrufen('nebenkosten_einwand', { id: d.id, wert }));
  const offeneFristen = d.fristen.filter((f) => f.ton !== 'neutral');

  return (
    <>
      <div className="bz-angaben nk-angaben">
        {d.angaben.map((a) => (
          <div key={a.name}>
            <span className="bz-angaben__name">{a.name}</span> · {a.wert}
          </div>
        ))}
      </div>
      {d.fehlt && (
        <div className="nk-abstand">
          <Hinweis>{d.fehlt}</Hinweis>
        </div>
      )}

      <div className="kennzahlen nk-kennzahlen">
        {d.kennzahlen.map((k) => (
          <KennzahlKachel
            key={k.schluessel}
            titel={k.titel}
            wert={k.betrag}
            schluessel={k.schluessel}
            untertitel={k.untertitel}
            onRechenweg={() => setRechenweg(k)}
          />
        ))}
      </div>

      <Abschnitt
        titel="Einwand"
        flach
        offen
        kurz={d.einwand_text}
        merkmale={{ 'data-nk-einwand': '' }}
      >
        <p className="bz-klein">{d.einwand_text}</p>
        {!d.nur_lesen && d.einwand_knoepfe.length > 0 && (
          <div className="bz-knoepfe">
            {d.einwand_knoepfe.map((k) => (
              <button key={k.wert} type="button" className="knopf knopf--klein" onClick={() => einwand(k.wert)}>
                {k.text}
              </button>
            ))}
          </div>
        )}
        {aktion.fehler && (
          <div className="nk-abstand">
            <div className="hinweis hinweis--fehler" role="alert">
              {aktion.fehler}
            </div>
          </div>
        )}
      </Abschnitt>

      {d.hinweise.length > 0 && (
        <Abschnitt
          titel="Hinweise"
          flach
          offen
          rechts={d.hinweise.length === 1 ? '1 Hinweis' : `${d.hinweise.length} Hinweise`}
        >
          <ul className="nk-hinweise">
            {d.hinweise.map((h) => (
              <li key={h}>{h}</li>
            ))}
          </ul>
        </Abschnitt>
      )}

      <Abschnitt
        titel="Fristen"
        flach
        status={(offeneFristen.length > 0 ? offeneFristen : d.fristen.slice(0, 1)).map((f) => (
          <span key={f.titel} className={`pille pille--${f.ton}`}>
            {f.text}
          </span>
        ))}
        rechts={d.fristen.length === 1 ? '1 Frist' : `${d.fristen.length} Fristen`}
      >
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
      </Abschnitt>

      <Abschnitt
        titel="Posten"
        flach
        merken="nebenkosten.posten"
        kurz={d.posten_hinweis}
        rechts={d.posten.length === 1 ? '1 Posten' : `${d.posten.length} Posten`}
      >
        <ul className="nk-posten" aria-label="Posten">
          {d.posten.map((p) => (
            <Posten key={p.id} p={p} arten={d.arten} nurLesen={d.nur_lesen} />
          ))}
        </ul>
        <p className="bz-klein">
          {d.posten_hinweis} {d.vergleich_text}
        </p>
      </Abschnitt>

      {rechenweg && (
        <Dialog titel={rechenweg.titel} untertitel={d.titel} breite="schmal" onSchliessen={() => setRechenweg(null)}>
          <div className="seitenpanel__gross">
            <span className="kennzahl__titel">{rechenweg.untertitel ?? 'Ergebnis'}</span>
            <span className="kennzahl__wert zahl" data-kennzahl={rechenweg.schluessel}>
              {rechenweg.betrag.text}
            </span>
          </div>
          <h3 className="abschnitt-titel">Wie gerechnet?</h3>
          <Rechenweg
            zeilen={rechenweg.rechenweg}
            ergebnisTitel={rechenweg.titel}
            ergebnis={rechenweg.betrag}
            schluessel={rechenweg.schluessel}
          />
        </Dialog>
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

function Widerspruch({ id }: { id: number }) {
  const { daten, fehler } = useLaden('nebenkosten_widerspruch', { id });
  return (
    <div className="bz-formular">
      {fehler && (
        <div className="hinweis hinweis--fehler" role="alert">
          {fehler}
        </div>
      )}
      {daten && <SchreibenEntwurf schreiben={daten as Schreiben} />}
    </div>
  );
}
