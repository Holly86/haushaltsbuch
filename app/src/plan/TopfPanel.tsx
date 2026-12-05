import { useEffect, useId, useState, type FormEvent, type ReactNode } from 'react';
import { datenGeaendert } from '../ansicht';
import { aufrufen, fehlertext, imProgramm } from '../api';
import { Rechenweg } from '../teile/Rechenweg';
import { Seitenpanel } from '../teile/Seitenpanel';
import type { Befehle } from '../vertrag';
import type { RuecklagenAnsicht, TopfAngaben, TopfEingabe, ZahlungZeile } from '../vertrag/plan';
import { Rueckfrage } from './Rueckfrage';
import { DatumFeld } from '../teile/DatumFeld';
import { melden } from '../teile/Meldungen';

interface Eigenschaften {
  ansicht: RuecklagenAnsicht;
  /** null = neue Rücklage */
  topfId: number | null;
  /** Schritt 8 · P/A: vorbelegtes Formular für eine neue Rücklage (Jahreszahlung, Sparziel vom Assistenten). */
  vorlage?: TopfEingabe | null;
  /** Review 4 (rein ergänzend): Satz über dem Formular, z. B. „Vom Assistenten vorausgefüllt – bitte prüfen“. */
  kopf?: ReactNode;
  untertitel?: string;
  merkmale?: Record<string, string>;
  onSchliessen: () => void;
}

function Feld({ titel, children }: { titel: string; children: (id: string) => ReactNode }) {
  const id = useId();
  return (
    <div className="feld">
      <label htmlFor={id}>{titel}</label>
      {children(id)}
    </div>
  );
}

const VORSCHAU_MELDUNG = 'Vorschau: Hier würde jetzt gespeichert. Es wurde nichts geändert.';

/** Seitenpanel einer Rücklage: Zahlen mit Rechenweg, Formular, Zahlungen aus der Rücklage. */
export function TopfPanel({ ansicht, topfId, vorlage, kopf, untertitel, merkmale, onSchliessen }: Eigenschaften) {
  const formId = useId();
  const [angaben, setAngaben] = useState<TopfAngaben | null>(null);
  const [eingabe, setEingabe] = useState<TopfEingabe | null>(null);
  const [fehler, setFehler] = useState<string | null>(null);
  const [meldung, setMeldung] = useState<string | null>(null);
  const [vonHand, setVonHand] = useState('');
  const [loeschen, setLoeschen] = useState(false);
  const [stand, setStand] = useState(0);

  useEffect(() => {
    let aktuell = true;
    if (topfId === null) {
      setEingabe(vorlage ?? {
        id: null,
        name: '',
        art: ansicht.auswahl.arten[0]?.wert ?? 'sonstiges',
        konto_id: ansicht.auswahl.konten[0]?.id ?? 0,
        ziel: '',
        faellig: '',
        zufuehrung: '',
        zufuehrung_tag: 1,
        planposten_id: null,
        reserviert: '',
      });
      return;
    }
    aufrufen('plan_topf', { id: topfId })
      .then((antwort) => {
        if (!aktuell) return;
        setAngaben(antwort);
        setEingabe(antwort.eingabe);
      })
      .catch((grund: unknown) => {
        if (aktuell) setFehler(fehlertext(grund));
      });
    return () => {
      aktuell = false;
    };
    // Die Auswahl ändert sich beim Neuladen nicht; neu geladen wird bei anderer Rücklage oder nach einer Änderung.
  }, [topfId, stand]);

  /** `schliessen`: Text der Meldung; der Dialog schließt nach Erfolg. */
  const ausfuehren = <K extends keyof Befehle>(befehl: K, args: Befehle[K]['args'], schliessen: string | null = null) => {
    setFehler(null);
    setMeldung(null);
    aufrufen(befehl, args)
      .then(() => {
        datenGeaendert();
        if (!imProgramm) {
          setMeldung(VORSCHAU_MELDUNG);
        } else if (schliessen !== null) {
          onSchliessen();
          melden(schliessen);
        } else {
          setStand((n) => n + 1);
        }
      })
      .catch((grund: unknown) => setFehler(fehlertext(grund)));
  };

  if (!eingabe) {
    return (
      <Seitenpanel titel="Rücklage" onSchliessen={onSchliessen} schwebend>
        {fehler && (
          <div className="karte__inhalt">
            <div className="hinweis hinweis--fehler" role="alert">
              {fehler}
            </div>
          </div>
        )}
      </Seitenpanel>
    );
  }

  const setze = (teil: Partial<TopfEingabe>) => setEingabe({ ...eingabe, ...teil });
  const speichern = (ereignis: FormEvent) => {
    ereignis.preventDefault();
    ausfuehren('plan_topf_speichern', { topf: eingabe }, `Rücklage „${eingabe.name}“ gespeichert.`);
  };
  const zahlung = (z: ZahlungZeile, knopf: string, aktion: () => void) => (
    <div key={z.umsatz_id} className="plan-buchung">
      <div>
        <strong>{z.text || 'ohne Text'}</strong>
        <div className="plan-buchung__unter">
          {z.datum} · {z.konto}
          {z.automatisch ? ' · von selbst zugeordnet' : ''}
        </div>
      </div>
      <div className="plan-buchung__rechts">
        <span className="zahl fett">{z.betrag.text}</span>
        <button type="button" className="knopf knopf--klein" onClick={aktion}>
          {knopf}
        </button>
      </div>
    </div>
  );
  const zeile = angaben?.zeile;

  return (
    <Seitenpanel
      titel={topfId === null ? 'Neue Rücklage' : eingabe.name || 'Rücklage'}
      untertitel={untertitel ?? 'Rücklage'}
      merkmale={merkmale}
      onSchliessen={onSchliessen}
      fuss={
        <>
          {topfId !== null && (
            <button type="button" className="knopf" onClick={() => setLoeschen(true)}>
              Löschen
            </button>
          )}
          <button type="button" className="knopf" onClick={onSchliessen}>
            Abbrechen
          </button>
          <button type="submit" form={formId} className="knopf knopf--haupt">
            {topfId === null ? 'Rücklage anlegen' : 'Speichern'}
          </button>
        </>
      }
    >
      {zeile && (
        <>
          <div className="seitenpanel__gross">
            <span className="kennzahl__titel">{zeile.reserviert.titel}</span>
            <span className="kennzahl__wert zahl" data-kennzahl={zeile.reserviert.schluessel}>
              {zeile.reserviert.betrag.text}
            </span>
            <span className={`pille pille--${zeile.zustand}`}>{zeile.stand}</span>
          </div>
          <h3 className="abschnitt-titel">Wie gerechnet?</h3>
          <Rechenweg
            zeilen={zeile.reserviert.rechenweg}
            ergebnisTitel="Reserviert"
            ergebnis={zeile.reserviert.betrag}
            schluessel={zeile.reserviert.schluessel}
          />
          {zeile.fehlt && (
            <ul className="rechenweg">
              <li>
                <span>Fehlt bis zum Ziel</span>
                <span className="zahl" data-kennzahl={zeile.fehlt.schluessel}>
                  {zeile.fehlt.betrag.text}
                </span>
              </li>
              {zeile.je_termin && (
                <li>
                  <span>
                    Nötig je Einzahltermin
                    <span className="leise"> · {zeile.je_termin.untertitel}</span>
                  </span>
                  <span className="zahl" data-kennzahl={zeile.je_termin.schluessel}>
                    {zeile.je_termin.betrag.text}
                  </span>
                </li>
              )}
            </ul>
          )}
        </>
      )}

      <form id={formId} className="plan-formular" onSubmit={speichern}>
        {kopf}
        <Feld titel="Name">
          {(id) => (
            <input
              id={id}
              className="eingabe"
              value={eingabe.name}
              onChange={(e) => setze({ name: e.target.value })}
              required
              data-topf-feld="name"
            />
          )}
        </Feld>
        <div className="plan-formular__paar">
          <Feld titel="Wofür">
            {(id) => (
              <select id={id} className="auswahl" value={eingabe.art} onChange={(e) => setze({ art: e.target.value })}>
                {ansicht.auswahl.arten.map((a) => (
                  <option key={a.wert} value={a.wert}>
                    {a.text}
                  </option>
                ))}
              </select>
            )}
          </Feld>
          <Feld titel="Liegt auf Konto">
            {(id) => (
              <select
                id={id}
                className="auswahl"
                value={eingabe.konto_id}
                onChange={(e) => setze({ konto_id: Number(e.target.value) })}
              >
                {ansicht.auswahl.konten.map((k) => (
                  <option key={k.id} value={k.id}>
                    {k.name}
                  </option>
                ))}
              </select>
            )}
          </Feld>
        </div>
        <div className="plan-formular__paar">
          <Feld titel="Ziel in € (leer = ohne Ziel)">
            {(id) => (
              <input
                id={id}
                className="eingabe zahl"
                inputMode="decimal"
                placeholder="0,00"
                value={eingabe.ziel}
                onChange={(e) => setze({ ziel: e.target.value })}
              />
            )}
          </Feld>
          <Feld titel="Fällig am (leer = ohne Termin)">
            {(id) => (
              <DatumFeld id={id} wert={eingabe.faellig} onWert={(faellig) => setze({ faellig })} />
            )}
          </Feld>
        </div>
        <div className="plan-formular__paar">
          <Feld titel="Zuführung im Monat in €">
            {(id) => (
              <input
                id={id}
                className="eingabe zahl"
                inputMode="decimal"
                placeholder="0,00"
                value={eingabe.zufuehrung}
                onChange={(e) => setze({ zufuehrung: e.target.value })}
              />
            )}
          </Feld>
          <Feld titel="Einzahltag (31 = Monatsletzter)">
            {(id) => (
              <input
                id={id}
                className="eingabe zahl"
                type="number"
                min={1}
                max={31}
                value={eingabe.zufuehrung_tag}
                onChange={(e) => setze({ zufuehrung_tag: Number(e.target.value) })}
              />
            )}
          </Feld>
        </div>
        <Feld titel="Schon reserviert in € (Stand heute)">
          {(id) => (
            <input
              id={id}
              className="eingabe zahl"
              inputMode="decimal"
              placeholder="0,00"
              value={eingabe.reserviert}
              onChange={(e) => setze({ reserviert: e.target.value })}
            />
          )}
        </Feld>
        <Feld titel="Wird bezahlt mit der geplanten Ausgabe">
          {(id) => (
            <select
              id={id}
              className="auswahl"
              value={eingabe.planposten_id ?? ''}
              onChange={(e) => setze({ planposten_id: e.target.value === '' ? null : Number(e.target.value) })}
            >
              <option value="">keine</option>
              {ansicht.auswahl.posten.map((p) => (
                <option key={p.id} value={p.id}>
                  {p.name}
                </option>
              ))}
            </select>
          )}
        </Feld>
        <span className="plan-formular__hilfe">
          Mit einer geplanten Ausgabe zählt die Zahlung in der Vorschau nicht doppelt: Die Fälligkeit kommt aus dem
          Plan, und die Buchung löst die Bindung von selbst.
        </span>
        {fehler && (
          <div className="hinweis hinweis--fehler" role="alert">
            {fehler}
          </div>
        )}
        {meldung && (
          <div className="hinweis hinweis--info" role="status">
            {meldung}
          </div>
        )}
      </form>

      {topfId !== null && angaben && (
        <>
          <div className="plan-abschnitt">
            <h3>Von Hand hineinlegen oder herausnehmen</h3>
            <div className="reihe">
              <label className="nur-vorlesen" htmlFor="topf-von-hand">
                Betrag in €
              </label>
              <input
                id="topf-von-hand"
                className="eingabe zahl topf-von-hand"
                inputMode="decimal"
                placeholder="0,00"
                value={vonHand}
                onChange={(e) => setVonHand(e.target.value)}
              />
              <button
                type="button"
                className="knopf"
                onClick={() => ausfuehren('plan_topf_von_hand', { id: topfId, betrag: vonHand, entnehmen: false })}
              >
                Hineinlegen
              </button>
              <button
                type="button"
                className="knopf"
                onClick={() => ausfuehren('plan_topf_von_hand', { id: topfId, betrag: vonHand, entnehmen: true })}
              >
                Herausnehmen
              </button>
            </div>
            <span className="leise">Das bucht nichts – das Geld bleibt auf dem Konto.</span>
          </div>

          <h3 className="abschnitt-titel">Zahlungen aus dieser Rücklage</h3>
          {angaben.zahlungen.length === 0 && <p className="karte__leer">Noch keine Zahlung zugeordnet.</p>}
          {angaben.zahlungen.map((z) =>
            zahlung(z, 'Lösen', () => ausfuehren('plan_topf_zahlung_loesen', { umsatzId: z.umsatz_id })),
          )}
          {angaben.moeglich.length > 0 && (
            <>
              <h3 className="abschnitt-titel">Ausgaben der letzten Wochen</h3>
              {angaben.moeglich.map((z) =>
                zahlung(z, 'Aus Rücklage bezahlt', () =>
                  ausfuehren('plan_topf_zahlung_zuordnen', { id: topfId, umsatzId: z.umsatz_id }),
                ),
              )}
            </>
          )}
          <p className="vorschau-fuss">
            Eine Zahlung löst die Bindung genau einmal – auch wenn derselbe Auszug noch einmal eingelesen wird.
          </p>
        </>
      )}

      {loeschen && topfId !== null && (
        <Rueckfrage
          titel="Rücklage löschen?"
          text={`„${eingabe.name}“ wird gelöscht. Das Geld bleibt auf dem Konto und gilt wieder als frei. Buchungen bleiben, wie sie sind.`}
          ja="Löschen"
          onJa={() => {
            setLoeschen(false);
            ausfuehren('plan_topf_loeschen', { id: topfId }, 'Rücklage gelöscht.');
          }}
          onNein={() => setLoeschen(false)}
        />
      )}
    </Seitenpanel>
  );
}
