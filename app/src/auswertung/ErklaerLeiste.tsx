// Schritt 10 · B2a: „Erklären lassen“ – Leiste am rechten Rand (ein Dialog: Fokus bleibt darin,
// Esc schließt, der Fokus kehrt zum Auslöser zurück).
// Ablauf in Schritten: 1. Das Programm stellt die Belege zusammen (sofort da), 2. die KI formuliert
// (im Hintergrund, abbrechbar), 3. jede Zahl ihres Textes wird gegen die Belege geprüft.
// Ohne KI: nur die Belege und der feste Satz des Programms. Die Belege sind anklickbar.
import { useEffect, useRef, useState } from 'react';
import { aufrufen, fehlertext } from '../api';
import { Dialog } from '../teile/Dialog';
import { Rechenweg } from '../teile/Rechenweg';
import { Vorlaeufig } from '../teile/Vorlaeufig';
import type { Kennzahl } from '../vertrag';
import type { Beleg, DrillAnfrage, ErklaerBelege, Erklaert } from '../vertrag/auswertung';

interface Eigenschaften {
  anfrage: DrillAnfrage;
  onSchliessen: () => void;
  /** Sprung in eine Ebene des Drill-downs. */
  onPfad: (pfad: string[]) => void;
  /** Öffnet den Buchungsdialog. */
  onBuchung: (id: number) => void;
}

type Stand = 'belege' | 'ki' | 'fertig' | 'abgebrochen';

let naechsteKennung = Date.now() % 1_000_000;

export function ErklaerLeiste({ anfrage, onSchliessen, onPfad, onBuchung }: Eigenschaften) {
  const [belege, setBelege] = useState<ErklaerBelege | null>(null);
  const [text, setText] = useState<Erklaert | null>(null);
  const [stand, setStand] = useState<Stand>('belege');
  const [fehler, setFehler] = useState<string | null>(null);
  const [rechenweg, setRechenweg] = useState<Kennzahl | null>(null);
  const kennung = useRef(0);
  const anfrageText = JSON.stringify(anfrage);

  useEffect(() => {
    let aktuell = true;
    const a = JSON.parse(anfrageText) as DrillAnfrage;
    setBelege(null);
    setText(null);
    setFehler(null);
    setStand('belege');
    aufrufen('auswertung_erklaer_belege', { anfrage: a })
      .then((b) => {
        if (!aktuell) return;
        setBelege(b);
        if (!b.ki_bereit) {
          setStand('fertig');
          return;
        }
        // Die KI formuliert im Hintergrund; die Belege stehen schon da.
        naechsteKennung += 1;
        const meine = naechsteKennung;
        kennung.current = meine;
        setStand('ki');
        aufrufen('auswertung_erklaeren', { anfrage: a, kennung: meine })
          .then((t) => {
            if (!aktuell || kennung.current !== meine) return;
            kennung.current = 0;
            setText(t);
            setStand('fertig');
          })
          .catch((g: unknown) => {
            if (!aktuell || kennung.current !== meine) return;
            kennung.current = 0;
            setFehler(fehlertext(g));
            setStand('fertig');
          });
      })
      .catch((g: unknown) => {
        if (!aktuell) return;
        setFehler(fehlertext(g));
        setStand('fertig');
      });
    return () => {
      aktuell = false;
      // Die Leiste geht zu, während die KI noch schreibt: die Frage abbrechen.
      if (kennung.current) void aufrufen('auswertung_erklaeren_abbrechen', { kennung: kennung.current }).catch(() => undefined);
      kennung.current = 0;
    };
  }, [anfrageText]);

  const abbrechen = () => {
    const meine = kennung.current;
    kennung.current = 0;
    setStand('abgebrochen');
    if (meine) void aufrufen('auswertung_erklaeren_abbrechen', { kennung: meine }).catch(() => undefined);
  };

  const beleg = (b: Beleg, nr: number) => {
    const inhalt = (
      <>
        <span className="ds-beleg__text">{b.text}</span>
        <span className="zahl ds-beleg__betrag" data-kennzahl={b.wert?.schluessel}>
          {b.betrag}
        </span>
      </>
    );
    const ziel = b.sprung;
    if (ziel?.buchung_id != null) {
      const id = ziel.buchung_id;
      return (
        <li key={nr}>
          <button type="button" className="ds-beleg ds-beleg--knopf" data-beleg={b.art} title="Buchung öffnen" onClick={() => onBuchung(id)}>
            {inhalt}
          </button>
        </li>
      );
    }
    if (ziel?.pfad) {
      const pfad = ziel.pfad;
      return (
        <li key={nr}>
          <button
            type="button"
            className="ds-beleg ds-beleg--knopf"
            data-beleg={b.art}
            title="Hineinsehen"
            onClick={() => {
              onSchliessen();
              onPfad(pfad);
            }}
          >
            {inhalt}
          </button>
        </li>
      );
    }
    if (b.wert) {
      const k = b.wert;
      return (
        <li key={nr}>
          <button type="button" className="ds-beleg ds-beleg--knopf" data-beleg={b.art} title="Wie gerechnet?" onClick={() => setRechenweg(k)}>
            {inhalt}
          </button>
        </li>
      );
    }
    return (
      <li key={nr} className="ds-beleg" data-beleg={b.art}>
        {inhalt}
      </li>
    );
  };

  const satz = text?.text ?? belege?.satz ?? null;
  const vonKi = text?.von_ki === true;
  const schritte: { text: string; zustand: 'fertig' | 'laeuft' | 'offen' | 'aus' | 'verworfen' }[] = [
    { text: 'Belege zusammenstellen', zustand: belege ? 'fertig' : fehler ? 'aus' : 'laeuft' },
    {
      text: 'Die KI formuliert',
      zustand: !belege ? 'offen' : !belege.ki_bereit || stand === 'abgebrochen' ? 'aus' : stand === 'ki' ? 'laeuft' : 'fertig',
    },
    {
      text: 'Zahlen gegen die Belege prüfen',
      zustand: !belege || stand === 'ki' ? 'offen' : !belege.ki_bereit || stand === 'abgebrochen' || !text ? 'aus' : text.von_ki ? 'fertig' : 'verworfen',
    },
  ];

  return (
    <Dialog
      titel={belege ? `${belege.titel} erklären` : 'Erklären lassen'}
      untertitel={belege?.untertitel}
      breite="schmal"
      onSchliessen={onSchliessen}
      merkmale={{ 'data-erklaeren': '', 'data-lage': 'rechts' }}
      fuss={
        <>
          {stand === 'ki' && (
            <button type="button" className="knopf" data-erklaeren-abbrechen onClick={abbrechen}>
              Abbrechen
            </button>
          )}
          <button type="button" className="knopf" onClick={onSchliessen}>
            Schließen
          </button>
        </>
      }
    >
      <div className="ds-erkl" aria-busy={stand === 'belege' || stand === 'ki'}>
        <ol className="ds-erkl__schritte" aria-label="Fortschritt" data-erklaeren-schritte>
          {schritte.map((s) => (
            <li key={s.text} className={`ds-erkl__schritt ds-erkl__schritt--${s.zustand}`} data-zustand={s.zustand}>
              <span className="ds-erkl__zeichen" aria-hidden="true" />
              {s.text}
              <span className="ds-nur-vorleser">
                {s.zustand === 'fertig' ? ' – erledigt' : s.zustand === 'laeuft' ? ' – läuft' : s.zustand === 'aus' ? ' – entfällt' : s.zustand === 'verworfen' ? ' – nicht bestanden, es gilt der feste Satz' : ' – steht noch aus'}
              </span>
            </li>
          ))}
        </ol>

        {fehler && (
          <p className="hinweis hinweis--fehler" role="alert">
            {fehler}
          </p>
        )}

        {belege && (
          <>
            <div className="ds-erkl__wert">
              <button
                type="button"
                className="kennzahl__wert kennzahl__wert--knopf"
                title="Wie gerechnet?"
                aria-label={`${belege.wert.titel}: ${belege.wert.betrag.text} – Wie gerechnet?`}
                onClick={() => setRechenweg(belege.wert)}
              >
                <span className="zahl" data-kennzahl={belege.wert.schluessel}>
                  {belege.wert.betrag.text}
                </span>
              </button>
              {belege.vorlaeufig && <Vorlaeufig kurzinfo="Für diesen Zeitraum fehlt noch ein Kontoauszug; der Wert kann sich ändern." rechts />}
            </div>

            <section aria-label="Erklärung" className="ds-erkl__text" aria-live="polite">
              {stand === 'ki' ? (
                <p className="leise" data-erklaeren-wartet>
                  Die KI formuliert aus den Belegen … Sie können derweil weiterlesen.
                </p>
              ) : (
                satz && (
                  <p className="ds-erkl__satz" data-erklaeren-text data-von-ki={vonKi ? 'ja' : 'nein'}>
                    {satz}
                  </p>
                )
              )}
              {stand !== 'ki' && (
                <p className="ds-erkl__quelle" data-erklaeren-quelle>
                  {vonKi ? text.hinweis : 'Zahlen und Satz vom Programm – ohne KI.'}
                </p>
              )}
              {stand === 'abgebrochen' && <p className="leise">Abgebrochen – es gilt der feste Satz des Programms.</p>}
              {stand === 'fertig' && text && !text.von_ki && text.grund && belege.ki_bereit && (
                <p data-hinweis-stufe="achtung" className="hw hw--achtung hw--kasten" data-erklaeren-grund>
                  {text.grund}
                </p>
              )}
            </section>

            <section aria-label="Belege" className="ds-erkl__belege">
              <h3 className="abschnitt-titel">Belege</h3>
              <p className="karte__hinweis">Jede Zahl stammt aus dem Programm. Anklicken öffnet die Buchung, die Ebene oder den Rechenweg.</p>
              {belege.gruppen.map((g) => (
                <div key={g.titel} className="ds-erkl__gruppe">
                  <h4 className="etikett">{g.titel}</h4>
                  <ul className="ds-belege">{g.belege.map(beleg)}</ul>
                </div>
              ))}
              {belege.gruppen.length === 0 && <p className="leise">Für diesen Wert gibt es keine Buchungen.</p>}
            </section>
          </>
        )}
      </div>
      {rechenweg && (
        <Dialog titel={`${rechenweg.titel} – wie gerechnet?`} untertitel="Rechenweg" onSchliessen={() => setRechenweg(null)} merkmale={{ 'data-seitenpanel': '' }}>
          <Rechenweg zeilen={rechenweg.rechenweg} ergebnisTitel={rechenweg.titel} ergebnis={rechenweg.betrag} schluessel={rechenweg.schluessel} />
        </Dialog>
      )}
    </Dialog>
  );
}
