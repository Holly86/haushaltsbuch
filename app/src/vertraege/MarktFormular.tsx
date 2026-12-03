// T2 · Angebot (Tarif) oder Marktkondition (Kredit) im Seitenpanel. Immer mit Quelle, Abrufdatum und
// „gültig bis“. Optional schlägt die KI die Felder aus einem eingefügten Text vor – gespeichert wird
// erst, wenn der Mensch das Formular bestätigt. Gelesen und geprüft wird im Kern.
import { useId, useState, type FormEvent } from 'react';
import { aufrufen, fehlertext, imProgramm } from '../api';
import { Seitenpanel } from '../teile/Seitenpanel';
import type { Rhythmus } from '../vertrag/plan';
import type { MarktEingabe, Wahl } from '../vertrag/vertraege';
import { Feld, Meldung, ausfuehren, type Rueckmeldung } from './teile';
import { DatumFeld } from '../teile/DatumFeld';

const ZAHLWEISEN: { wert: Rhythmus; text: string }[] = [
  { wert: 'monatlich', text: 'monatlich' },
  { wert: 'vierteljaehrlich', text: 'vierteljährlich' },
  { wert: 'halbjaehrlich', text: 'halbjährlich' },
  { wert: 'jaehrlich', text: 'jährlich' },
];

type TextFeld = Exclude<keyof MarktEingabe, 'id' | 'art' | 'vertrag_id' | 'rhythmus' | 'vergleichbar'>;

interface Eigenschaften {
  start: MarktEingabe;
  versicherungen: Wahl[];
  kiBereit: boolean;
  onSchliessen: () => void;
}

export function MarktFormular({ start, versicherungen, kiBereit, onSchliessen }: Eigenschaften) {
  const [e, setE] = useState(start);
  const [meldung, setMeldung] = useState<Rueckmeldung | null>(null);
  const formId = useId();
  const [text, setText] = useState('');
  const [hinweise, setHinweise] = useState<string[]>([]);
  const [liest, setLiest] = useState(false);
  const setze = (teil: Partial<MarktEingabe>) => setE((alt) => ({ ...alt, ...teil }));
  const tarif = e.art === 'tarif';
  const neu = e.id === null;

  const speichern = (ereignis: FormEvent) => {
    ereignis.preventDefault();
    ausfuehren('markt_speichern', { kondition: e }, setMeldung, () => {
      if (imProgramm) onSchliessen();
    });
  };

  const lesen = () => {
    setMeldung(null);
    setLiest(true);
    aufrufen('markt_aus_text', { art: e.art, vertragId: e.vertrag_id, text })
      .then((gelesen) => {
        // Quelle und Abrufdatum bleiben, wie der Mensch sie eingetragen hat.
        setE((alt) => ({
          ...gelesen.eingabe,
          id: alt.id,
          quelle: alt.quelle,
          quelle_adresse: alt.quelle_adresse,
          abgerufen: alt.abgerufen,
          notiz: alt.notiz,
        }));
        setHinweise(gelesen.hinweise);
      })
      .catch((grund: unknown) => setMeldung({ art: 'fehler', text: fehlertext(grund) }))
      .finally(() => setLiest(false));
  };

  const feld = (name: TextFeld, titel: string, platz = '', hilfe?: string, zahl = false, pflicht = false) => (
    <Feld titel={titel} hilfe={hilfe}>
      {(id) =>
        platz === 'TT.MM.JJJJ' ? (
          <DatumFeld id={id} wert={e[name]} required={pflicht} onWert={(wert) => setze({ [name]: wert })} />
        ) : (
          <input
            id={id}
            className={zahl ? 'eingabe zahl' : 'eingabe'}
            inputMode={zahl ? 'decimal' : undefined}
            value={e[name]}
            placeholder={platz}
            required={pflicht}
            onChange={(x) => setze({ [name]: x.target.value })}
          />
        )
      }
    </Feld>
  );
  const mehrzeilig = (name: TextFeld, titel: string, platz = '') => (
    <Feld titel={titel}>
      {(id) => (
        <textarea
          id={id}
          className="eingabe"
          rows={2}
          value={e[name]}
          placeholder={platz}
          onChange={(x) => setze({ [name]: x.target.value })}
        />
      )}
    </Feld>
  );

  const titel = neu
    ? tarif
      ? 'Neues Angebot'
      : 'Neue Marktkondition'
    : tarif
      ? 'Angebot bearbeiten'
      : 'Marktkondition bearbeiten';

  return (
    <Seitenpanel
      titel={titel}
      onSchliessen={onSchliessen}
      fuss={
        <>
          {e.id !== null && (
            <button
              type="button"
              className="knopf vt-fuss-links"
              onClick={() =>
                e.id !== null &&
                ausfuehren('markt_loeschen', { id: e.id }, setMeldung, () => {
                  if (imProgramm) onSchliessen();
                })
              }
            >
              Löschen
            </button>
          )}
          <button type="button" className="knopf" onClick={onSchliessen}>
            Abbrechen
          </button>
          <button type="submit" form={formId} className="knopf knopf--haupt">
            Speichern
          </button>
        </>
      }
    >
      <form id={formId} className="vt-formular" onSubmit={speichern} data-markt-formular={e.art}>
        <Meldung meldung={meldung} />

        {kiBereit && (
          <div className="vt-lesen" data-aus-text>
            <Feld
              titel="Aus Text lesen (KI)"
              hilfe="Text aus dem Angebot oder von der Produktseite einfügen. Die KI schlägt die Felder vor; Zahlen nur, wenn sie wörtlich im Text stehen. Persönliche Angaben werden vorher geschwärzt."
            >
              {(id) => (
                <textarea id={id} className="eingabe" rows={4} value={text} onChange={(x) => setText(x.target.value)} />
              )}
            </Feld>
            <div className="vt-knoepfe">
              <button type="button" className="knopf" disabled={liest || text.trim() === ''} onClick={lesen}>
                {liest ? 'Liest …' : 'Felder vorschlagen'}
              </button>
            </div>
            {hinweise.length > 0 && (
              <ul className="vt-saetze vt-saetze--eng" role="status">
                {hinweise.map((h) => (
                  <li key={h}>{h}</li>
                ))}
              </ul>
            )}
          </div>
        )}

        {tarif && (
          <Feld titel="Angebot zu Versicherung">
            {(id) => (
              <select
                id={id}
                className="auswahl"
                value={e.vertrag_id ?? ''}
                onChange={(x) => setze({ vertrag_id: x.target.value === '' ? null : Number(x.target.value) })}
              >
                <option value="">keine – nur als Tarif am Markt merken</option>
                {versicherungen.map((v) => (
                  <option key={v.id} value={v.id}>
                    {v.name}
                  </option>
                ))}
              </select>
            )}
          </Feld>
        )}
        <div className="vt-formular__paar">
          {feld('anbieter', 'Anbieter', tarif ? 'z. B. Versicherung Beispiel' : 'leer bei einer Statistik', undefined, false, tarif)}
          {feld('bezeichnung', tarif ? 'Tarif' : 'Bezeichnung', tarif ? 'z. B. Komfort' : 'z. B. Ratenkredit')}
        </div>

        {tarif ? (
          <>
            <div className="vt-formular__paar">
              {feld(
                'beitrag',
                'Beitrag je Zahlung in €',
                'leer = Angebot erforderlich',
                'Nur ein Beitrag aus einem echten Angebot. Geschätzt wird nichts.',
                true,
              )}
              <Feld titel="Zahlweise">
                {(id) => (
                  <select
                    id={id}
                    className="auswahl"
                    value={e.rhythmus}
                    onChange={(x) => setze({ rhythmus: x.target.value as Rhythmus })}
                  >
                    {ZAHLWEISEN.map((r) => (
                      <option key={r.wert} value={r.wert}>
                        {r.text}
                      </option>
                    ))}
                  </select>
                )}
              </Feld>
            </div>
            {mehrzeilig('leistung', 'Leistung', 'z. B. Hausrat bis 65.000 €')}
            <div className="vt-formular__paar">
              {feld('selbstbehalt', 'Selbstbehalt in €', 'leer = nicht angegeben', undefined, true)}
              {feld('kuendigungsfrist', 'Kündigungsfrist', 'z. B. 3 Monate zum Ablauf')}
            </div>
            {mehrzeilig('ausschluesse', 'Ausschlüsse', 'was nicht versichert ist')}
            {feld('wechselkosten', 'Einmalige Kosten des Wechsels in €', 'leer = keine', undefined, true)}
            <label className="vt-formular__haken">
              <input
                type="checkbox"
                checked={e.vergleichbar}
                onChange={(x) => setze({ vergleichbar: x.target.checked })}
              />
              Die Leistung ist mit dem eigenen Vertrag vergleichbar
            </label>
            <span className="vt-hilfe">
              Das entscheiden Sie. Nur dann nennt das Programm eine Ersparnis.
            </span>
          </>
        ) : (
          <>
            <div className="vt-formular__paar">
              {feld('zins_effektiv', 'Effektiver Jahreszins in %', 'z. B. 3,89', undefined, true)}
              {feld('zins_nominal', 'Sollzins in %', 'z. B. 3,82', 'Einer von beiden genügt.', true)}
            </div>
            <div className="vt-formular__paar">
              {feld('laufzeit_von', 'Laufzeit von (Monate)', 'leer = offen', undefined, true)}
              {feld('laufzeit_bis', 'Laufzeit bis (Monate)', 'leer = offen', undefined, true)}
            </div>
            <div className="vt-formular__paar">
              {feld('betrag_von', 'Betrag von in €', 'leer = offen', undefined, true)}
              {feld('betrag_bis', 'Betrag bis in €', 'leer = offen', undefined, true)}
            </div>
          </>
        )}

        <h3 className="vt-formular__gruppe">Beleg</h3>
        {feld(
          'quelle',
          'Quelle',
          tarif ? 'z. B. Angebot per Brief' : 'z. B. Bundesbank-Zinsstatistik',
          'Woher die Angabe stammt, in Worten. Ohne Quelle wird nichts gespeichert.',
          false,
          true,
        )}
        {feld('quelle_adresse', 'Adresse der Quelle', 'z. B. www.beispiel.example/zinsen', 'Wird als Text gezeigt, nicht geöffnet.')}
        <div className="vt-formular__paar">
          {feld('abgerufen', 'Abgerufen am', 'TT.MM.JJJJ', undefined, false, true)}
          {feld('gueltig_bis', 'Gültig bis', 'TT.MM.JJJJ', 'Danach gilt der Eintrag als veraltet.', false, true)}
        </div>
        {feld('notiz', 'Notiz')}

      </form>
    </Seitenpanel>
  );
}
