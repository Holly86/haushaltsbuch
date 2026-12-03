// P3 · Offene Erstattungen und Forderungen: Anspruch, Eingänge, offener Rest.
// Derselbe Eingang zählt nie zweimal – das stellt der Kern sicher.
import { useId, useState, type FormEvent } from 'react';
import { imProgramm } from '../api';
import { Abschnitt } from '../teile/Abschnitt';
import { Hilfe } from '../teile/Hilfe';
import { Rechenweg } from '../teile/Rechenweg';
import { Seitenpanel } from '../teile/Seitenpanel';
import type { ForderungEingabe, ForderungZeile, VertraegeAnsicht } from '../vertrag/vertraege';
import { Feld, Meldung, Pille, ausfuehren, type Rueckmeldung } from './teile';
import { DatumFeld } from '../teile/DatumFeld';

function Formular({
  ansicht,
  start,
  formId,
  onFertig,
}: {
  ansicht: VertraegeAnsicht;
  start: ForderungEingabe;
  /** Der Knopf „Speichern“ steht in der Fußleiste des Dialogs und gehört über diese Kennung zum Formular. */
  formId: string;
  onFertig: () => void;
}) {
  const [e, setE] = useState(start);
  const [meldung, setMeldung] = useState<Rueckmeldung | null>(null);
  const setze = (teil: Partial<ForderungEingabe>) => setE({ ...e, ...teil });
  const speichern = (ereignis: FormEvent) => {
    ereignis.preventDefault();
    ausfuehren('forderung_speichern', { forderung: e }, setMeldung, () => {
      if (imProgramm) onFertig();
    });
  };
  const text = (feld: 'name' | 'gegenpartei' | 'betrag' | 'entstanden' | 'faellig' | 'suchtext' | 'notiz', titel: string, platz = '', pflicht = false) => (
    <Feld titel={titel}>
      {(id) =>
        platz === 'TT.MM.JJJJ' ? (
          <DatumFeld id={id} wert={e[feld]} required={pflicht} onWert={(wert) => setze({ [feld]: wert })} />
        ) : (
          <input
            id={id}
            className="eingabe"
            value={e[feld]}
            placeholder={platz}
            required={pflicht}
            onChange={(x) => setze({ [feld]: x.target.value })}
          />
        )
      }
    </Feld>
  );
  return (
    <form id={formId} className="vt-formular" onSubmit={speichern}>
      <Meldung meldung={meldung} />
      {text('name', 'Worum geht es', 'z. B. Erstattung Zahnarzt', true)}
      {text('gegenpartei', 'Wer zahlt', 'so, wie er auf dem Kontoauszug steht')}
      <div className="vt-formular__paar">
        {text('betrag', 'Erwarteter Betrag in €', '0,00', true)}
        <Feld titel="Erwartet auf Konto">
          {(id) => (
            <select
              id={id}
              className="auswahl"
              value={e.konto_id ?? ''}
              onChange={(x) => setze({ konto_id: x.target.value === '' ? null : Number(x.target.value) })}
            >
              <option value="">egal</option>
              {ansicht.konten.map((k) => (
                <option key={k.id} value={k.id}>
                  {k.name}
                </option>
              ))}
            </select>
          )}
        </Feld>
      </div>
      <div className="vt-formular__paar">
        {text('entstanden', 'Anspruch seit', 'TT.MM.JJJJ', true)}
        {text('faellig', 'Erwartet bis', 'TT.MM.JJJJ')}
      </div>
      {text('suchtext', 'Erkennungstext', 'falls der Name im Auszug anders lautet')}
      {text('notiz', 'Notiz')}
    </form>
  );
}

export function Erstattungen({ ansicht }: { ansicht: VertraegeAnsicht }) {
  const [gewaehlt, setGewaehlt] = useState<number | 'neu' | null>(null);
  const [meldung, setMeldung] = useState<Rueckmeldung | null>(null);
  const f: ForderungZeile | null =
    typeof gewaehlt === 'number' ? (ansicht.forderungen.find((x) => x.id === gewaehlt) ?? null) : null;
  const schliessen = () => setGewaehlt(null);
  const formId = useId();
  const speichernKnopf = (
    <>
      <button type="button" className="knopf" onClick={schliessen}>
        Abbrechen
      </button>
      <button type="submit" form={formId} className="knopf knopf--haupt">
        Speichern
      </button>
    </>
  );

  return (
    <>
      <div className="vt-kopfzeile">
        <span className="vt-kopfzeile__text">
          Zeile anklicken öffnet die Einzelheiten.{' '}
          <Hilfe titel="Erstattungen">
            Geld, das dem Haushalt noch zusteht: Erstattungen, Rücksendungen, Auslagen. Eingänge werden von selbst
            angerechnet; derselbe Eingang zählt nie zweimal.
          </Hilfe>
        </span>
        <button type="button" className="knopf knopf--haupt" onClick={() => setGewaehlt('neu')}>
          Erstattung anlegen
        </button>
      </div>
      <section className="karte schiebekasten" aria-label="Erstattungen" data-erstattungen>
        {ansicht.forderungen.length === 0 ? (
          <p className="karte__leer">Keine offenen Erstattungen.</p>
        ) : (
          <table className="vt-tabelle">
            <thead>
              <tr>
                <th scope="col">Erstattung</th>
                <th scope="col" className="rechts">
                  Anspruch
                </th>
                <th scope="col" className="rechts">
                  Eingegangen
                </th>
                <th scope="col" className="rechts">
                  Noch offen
                </th>
                <th scope="col">Stand</th>
                <th scope="col" />
              </tr>
            </thead>
            <tbody>
              {ansicht.forderungen.map((z) => (
                <tr key={z.id} className="vt-tabelle__wahl" onClick={() => setGewaehlt(z.id)}>
                  <td>
                    <span className="vt-tabelle__stark">{z.name}</span>
                    <span className="vt-buchung">{z.unter}</span>
                  </td>
                  <td className="rechts zahl">{z.anspruch.text}</td>
                  <td className="rechts zahl">{z.eingegangen.text}</td>
                  <td className="rechts zahl vt-tabelle__stark" data-kennzahl={z.offen.schluessel}>
                    {z.offen.betrag.text}
                  </td>
                  <td>
                    <Pille pille={z.status} />
                  </td>
                  <td className="rechts">
                    <button
                      type="button"
                      className="knopf knopf--klein"
                      aria-expanded={gewaehlt === z.id}
                      onClick={(ereignis) => {
                        ereignis.stopPropagation();
                        setGewaehlt(z.id);
                      }}
                    >
                      Einzelheiten<span className="nur-vorlesen"> {z.name}</span>
                    </button>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
      </section>

      {gewaehlt === 'neu' && (
        <Seitenpanel titel="Neue Erstattung" onSchliessen={schliessen} fuss={speichernKnopf}>
          <Formular ansicht={ansicht} start={ansicht.neue_forderung} formId={formId} onFertig={schliessen} />
        </Seitenpanel>
      )}
      {f && (
        <Seitenpanel
          titel={f.name}
          untertitel={`Erstattung · ${f.status.text}`}
          onSchliessen={schliessen}
          fuss={
            <>
              <button
                type="button"
                className="knopf vt-fuss-links"
                onClick={() =>
                  ausfuehren('forderung_aufgeben', { id: f.id, aufgegeben: f.status.text !== 'aufgegeben' }, setMeldung)
                }
              >
                {f.status.text === 'aufgegeben' ? 'Wieder öffnen' : 'Kommt nicht mehr'}
              </button>
              <button
                type="button"
                className="knopf"
                onClick={() =>
                  ausfuehren('forderung_loeschen', { id: f.id }, setMeldung, () => {
                    if (imProgramm) schliessen();
                  })
                }
              >
                Löschen
              </button>
              {speichernKnopf}
            </>
          }
        >
          <div className="seitenpanel__gross">
            <span className="kennzahl__titel">Noch offen</span>
            <span className="kennzahl__wert zahl" data-kennzahl={f.offen.schluessel}>
              {f.offen.betrag.text}
            </span>
          </div>
          <div className="vt-panel-inhalt" style={{ paddingTop: 0, paddingBottom: 0 }}>
            <Meldung meldung={meldung} />
          </div>
          <Abschnitt titel="Wie gerechnet?" flach>
            <Rechenweg
              zeilen={f.offen.rechenweg}
              ergebnisTitel="Noch offen"
              ergebnis={f.offen.betrag}
              schluessel={f.offen.schluessel}
            />
          </Abschnitt>
          {f.eingaenge.length > 0 && (
            <Abschnitt titel="Eingänge" flach offen rechts={f.eingaenge.length === 1 ? '1 Eingang' : `${f.eingaenge.length} Eingänge`}>
              <ul className="vt-liste-schlicht">
                {f.eingaenge.map((b) => (
                  <li key={b.umsatz_id}>
                    <span>
                      {b.datum} · <span className="zahl">{b.betrag.text}</span> · {b.text}
                      {b.zusatz && ` · ${b.zusatz}`}
                    </span>
                    <button
                      type="button"
                      className="knopf knopf--klein"
                      onClick={() => ausfuehren('forderung_eingang_loesen', { umsatzId: b.umsatz_id }, setMeldung)}
                    >
                      Lösen
                    </button>
                  </li>
                ))}
              </ul>
            </Abschnitt>
          )}
          {f.offen_noch && (
            <Abschnitt titel="Geldeingang von Hand zuordnen" flach rechts={`${f.moegliche.length} möglich`}>
              <ul className="vt-liste-schlicht">
                {f.moegliche.length === 0 && <li>Seit dem Anspruch ist kein passender Eingang gebucht.</li>}
                {f.moegliche.map((b) => (
                  <li key={b.umsatz_id}>
                    <span>
                      {b.datum} · <span className="zahl">{b.betrag.text}</span> · {b.text}
                    </span>
                    <button
                      type="button"
                      className="knopf knopf--klein"
                      onClick={() =>
                        ausfuehren('forderung_eingang_zuordnen', { id: f.id, umsatzId: b.umsatz_id }, setMeldung)
                      }
                    >
                      Zuordnen
                    </button>
                  </li>
                ))}
              </ul>
            </Abschnitt>
          )}
          <h3 className="abschnitt-titel vt-trenner">Angaben</h3>
          <Formular key={f.id} ansicht={ansicht} start={f.eingabe} formId={formId} onFertig={schliessen} />
        </Seitenpanel>
      )}
    </>
  );
}
