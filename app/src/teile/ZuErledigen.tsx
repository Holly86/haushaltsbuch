// Liste „Zu erledigen“ auf dem Start: „Was braucht Aufmerksamkeit? (n)“ als kompakte Liste
//. Je Punkt eine Zeile mit Etikett, Titel und Frist; aufgeklappt stehen Text und
// Knöpfe darunter. Anfangs ist nur der erste offen. Alle Texte (Titel, Etikett, Fälligkeit, Antworten,
// Sprungziel) kommen fertig aus dem Kern; die Zahl in Klammern ist die Anzahl aus dem Kern.
// Schritt 10 · A: Ein Punkt ist eine Aufgabe oder ein Bündel gleichartiger Aufgaben („Kontoauszug
// fehlt für 4 Konten“) – Rangfolge und Bündelung legt der Kern fest (`erfassen::zu_erledigen`).
// Ein Bündel zeigt aufgeklappt seine Aufgaben und, wo es eine gemeinsame Seite gibt, einen Sprung.
// Sofort sichtbar sind die wichtigsten Punkte (Anzahl aus dem Kern), der Rest hinter „Alle n zeigen“.
import { nachAusblenden } from './bewegung';
import { useEffect, useRef, useState } from 'react';
import { aufrufen, fehlertext } from '../api';
import { datenGeaendert, useAnsicht } from '../ansicht';
import { Antworten } from '../aufgaben/Antworten';
import '../aufgaben/aufgaben.css';
import type { AufgabeAnzeige, Punkt } from '../vertrag/aufgaben';
import { formularDerAntwort, vorschlagOeffnen } from '../vorschlaege/oeffnen';

export { SPRUNG_EREIGNIS, springen } from '../springen';
import { springen } from '../springen';

export function ZuErledigen() {
  const { daten, fehler, setzen } = useAnsicht('zu_erledigen_ansicht');
  const [alle, setAlle] = useState(false);
  const [beschaeftigt, setBeschaeftigt] = useState<number | null>(null);
  const [meldung, setMeldung] = useState<{ art: 'gut' | 'fehler'; text: string } | null>(null);
  // Aufgeklappte Zeilen („a:12“, „b:<Art>“); null = noch nichts gewählt, dann ist die erste offen.
  const [offen, setOffen] = useState<Set<string> | null>(null);
  const titel = useRef<HTMLHeadingElement>(null);
  const liste = useRef<HTMLUListElement>(null);
  // Nach einer Antwort: Stelle, deren Zeile den Fokus bekommt, sobald die neue Liste gezeichnet ist.
  const [fokusStelle, setFokusStelle] = useState<number | null>(null);
  useEffect(() => {
    if (fokusStelle === null) return;
    const zeilen = liste.current?.querySelectorAll<HTMLElement>(':scope > [data-punkt]');
    const naechste = zeilen?.[Math.min(fokusStelle, (zeilen?.length ?? 1) - 1)];
    (naechste?.querySelector<HTMLElement>('button') ?? titel.current)?.focus();
    setFokusStelle(null);
  }, [fokusStelle, daten]);

  const erste = daten?.punkte[0]?.kennung;
  const offenMenge = offen ?? new Set(erste === undefined ? [] : [erste]);

  const umschalten = (kennung: string) => {
    const neu = new Set(offenMenge);
    if (neu.has(kennung)) neu.delete(kennung);
    else neu.add(kennung);
    setOffen(neu);
  };

  const antworten = (aufgabe: AufgabeAnzeige, antwort: string | null, position: number) => {
    if (beschaeftigt !== null) return;
    // R3: „Vertrag anlegen …“ usw. öffnet das vorausgefüllte Formular; beantwortet ist die Aufgabe
    // erst, wenn dort gespeichert wird.
    const formular = antwort === null ? null : formularDerAntwort(antwort);
    if (formular) {
      vorschlagOeffnen(aufgabe.id, formular);
      return;
    }
    setBeschaeftigt(aufgabe.id);
    aufrufen('aufgabe_beantworten', { id: aufgabe.id, antwort })
      .then((neu) =>
        // Schritt 10 · B: Die erledigte Zeile gleitet erst weg, dann steht die neue Liste da.
        nachAusblenden(liste.current?.querySelector(`[data-aufgabe="${aufgabe.id}"]`)).then(() => neu),
      )
      .then((neu) => {
        setzen(neu);
        setMeldung({ art: 'gut', text: `Erledigt: ${aufgabe.titel}` });
        // Der Punkt, der jetzt an dieser Stelle steht, klappt auf – so geht es Zeile für Zeile weiter.
        // Ein Bündel, aus dem gerade eine Aufgabe erledigt wurde, bleibt offen.
        const naechster = neu.punkte[Math.min(position, neu.punkte.length - 1)];
        const menge = new Set(offenMenge);
        menge.delete(`a:${aufgabe.id}`);
        if (naechster) menge.add(naechster.kennung);
        setOffen(menge);
        datenGeaendert();
        // Fokus auf die Zeile, die jetzt an dieser Stelle steht – sonst auf die Überschrift.
        // Erst nach dem Zeichnen der neuen Liste (siehe Effekt unten), sonst träfe er eine Zeile, die gleich verschwindet.
        setFokusStelle(position);
      })
      .catch((grund: unknown) => setMeldung({ art: 'fehler', text: fehlertext(grund) }))
      .finally(() => setBeschaeftigt(null));
  };

  if (fehler && !daten) {
    return (
      <section className="karte" aria-label="Zu erledigen">
        <div className="hinweis hinweis--fehler" role="alert">
          {fehler}
        </div>
      </section>
    );
  }

  const sichtbar = daten ? (alle ? daten.punkte : daten.punkte.slice(0, daten.sofort_sichtbar)) : [];
  const aufgabeVon = (id: number) => daten?.aufgaben.find((a) => a.id === id);

  /** Eine einzelne Aufgabe: Zeile, aufgeklappt Text und Knöpfe. `position` ist die Stelle des Punkts. */
  const aufgabeZeile = (aufgabe: AufgabeAnzeige, position: number, imBuendel: boolean) => {
    const kennung = `a:${aufgabe.id}`;
    const auf = offenMenge.has(kennung);
    const mehrId = `aufgabe-${aufgabe.id}-mehr`;
    return (
      <li
        key={kennung}
        className={`aufgabe${auf ? ' aufgabe--offen' : ''}${imBuendel ? ' aufgabe--im-buendel' : ''}`}
        data-aufgabe={aufgabe.id}
        {...(imBuendel ? {} : { 'data-punkt': kennung })}
      >
        <button type="button" className="aufgabe__zeile" aria-expanded={auf} aria-controls={mehrId} onClick={() => umschalten(kennung)}>
          {imBuendel ? (
            <span className="aufgabe__einzug" aria-hidden="true" />
          ) : (
            <span className={`aufgabe__etikett aufgabe__etikett--${aufgabe.ton}`}>
              {aufgabe.wichtig && <span className="nur-vorlesen">Achtung: </span>}
              {aufgabe.etikett}
            </span>
          )}
          <span className="aufgabe__titel">{aufgabe.titel}</span>
          <span className={`aufgabe__faellig${aufgabe.ueberfaellig ? ' aufgabe__faellig--vorbei' : ''}`}>{aufgabe.faellig}</span>
          <span className="aufgabe__pfeil" aria-hidden="true">
            ▸
          </span>
        </button>
        <div id={mehrId} className="aufgabe__mehr" hidden={!auf}>
          {auf && (
            <>
              {aufgabe.text && <p className="aufgabe__erklaerung">{aufgabe.text}</p>}
              <div className="aufgabe__knoepfe" role="group" aria-label={`Entscheidung: ${aufgabe.titel}`}>
                <Antworten
                  antworten={aufgabe.antworten}
                  gesperrt={beschaeftigt !== null}
                  klasse={(i) => `knopf knopf--klein${i === 0 ? ' knopf--dunkel' : ''}`}
                  onAntwort={(antwort) => antworten(aufgabe, antwort, position)}
                />
                {aufgabe.antworten.length === 0 && !aufgabe.von_selbst && (
                  <button
                    type="button"
                    className="knopf knopf--klein knopf--dunkel"
                    disabled={beschaeftigt !== null}
                    onClick={() => antworten(aufgabe, null, position)}
                  >
                    Erledigt
                  </button>
                )}
                {aufgabe.sprung && (
                  <button type="button" className="knopf knopf--klein knopf--text knopf--weiter" onClick={() => aufgabe.sprung && springen(aufgabe.sprung)}>
                    {aufgabe.sprung.text} <span aria-hidden="true">→</span>
                  </button>
                )}
              </div>
            </>
          )}
        </div>
      </li>
    );
  };

  /** Ein Bündel gleichartiger Aufgaben: eine Zeile; aufgeklappt der gemeinsame Sprung und die Aufgaben. */
  const buendelZeile = (punkt: Punkt, position: number) => {
    const auf = offenMenge.has(punkt.kennung);
    const mehrId = `buendel-${position}-mehr`;
    const mitglieder = punkt.aufgaben.map(aufgabeVon).filter((a): a is AufgabeAnzeige => a !== undefined);
    return (
      <li key={punkt.kennung} className={`aufgabe aufgabe--buendel${auf ? ' aufgabe--offen' : ''}`} data-punkt={punkt.kennung} data-buendel={punkt.kennung}>
        <button type="button" className="aufgabe__zeile" aria-expanded={auf} aria-controls={mehrId} onClick={() => umschalten(punkt.kennung)}>
          <span className={`aufgabe__etikett aufgabe__etikett--${punkt.ton}`}>{punkt.etikett}</span>
          <span className="aufgabe__titel">{punkt.titel}</span>
          <span className="aufgabe__faellig">{punkt.faellig}</span>
          <span className="aufgabe__pfeil" aria-hidden="true">
            ▸
          </span>
        </button>
        <div id={mehrId} className="aufgabe__mehr aufgabe__mehr--buendel" hidden={!auf}>
          {auf && (
            <>
              {punkt.sprung && (
                <div className="aufgabe__knoepfe">
                  <button type="button" className="knopf knopf--klein knopf--dunkel" onClick={() => punkt.sprung && springen(punkt.sprung)}>
                    {punkt.sprung.text} <span aria-hidden="true">→</span>
                  </button>
                </div>
              )}
              <ul className="aufgaben aufgaben--im-buendel" aria-label={punkt.titel}>
                {mitglieder.map((a) => aufgabeZeile(a, position, true))}
              </ul>
            </>
          )}
        </div>
      </li>
    );
  };

  return (
    <section className="karte" aria-labelledby="zu-erledigen-titel" data-zu-erledigen>
      <div className="karte__kopf aufgaben__kopf">
        <h2 id="zu-erledigen-titel" className="karte__titel" ref={titel} tabIndex={-1}>
          Was braucht Aufmerksamkeit?{daten && daten.anzahl > 0 && ` (${daten.anzahl})`}
        </h2>
        {daten && daten.anzahl > 1 && <span className="aufgaben__sortierung">das Wichtigste zuerst</span>}
      </div>

      <div role="status" aria-live="polite">
        {meldung && (
          <div className={`hinweis hinweis--${meldung.art} aufgaben__meldung`} data-meldung={meldung.art}>
            {meldung.text}
          </div>
        )}
      </div>

      {daten && daten.anzahl === 0 && <p className="karte__leer">{daten.leer}</p>}

      {sichtbar.length > 0 && (
        <ul className="aufgaben" ref={liste}>
          {sichtbar.map((punkt, position) => {
            if (punkt.buendel) return buendelZeile(punkt, position);
            const aufgabe = aufgabeVon(punkt.aufgaben[0] ?? -1);
            return aufgabe ? aufgabeZeile(aufgabe, position, false) : null;
          })}
        </ul>
      )}

      {daten?.alle_zeigen && (
        <div className="aufgaben__fuss">
          <button type="button" className="knopf knopf--klein" aria-expanded={alle} onClick={() => setAlle(!alle)}>
            {alle ? 'Weniger zeigen' : daten.alle_zeigen}
          </button>
        </div>
      )}
    </section>
  );
}
