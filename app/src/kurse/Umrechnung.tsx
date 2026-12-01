// T4 · Fremdwährung und Kurse (docs/PLAN-SCHRITT-4.md). Nur dieses Arbeitspaket ändert diese Datei.
// Abschnitt „In Euro“ im Seitenpanel eines Kontos in Fremdwährung (Geld › Konten): Euro-Gegenwert
// mit Rechenweg, die hinterlegten Kurse und „Kurs eintragen“. Das ist der eine Ort für Kurse.
// Alle Zahlen und Texte kommen fertig aus dem Kern; hier wird nichts gerechnet.
import { useEffect, useId, useRef, useState, type FormEvent } from 'react';
import { aufrufen, fehlertext } from '../api';
import { datenGeaendert } from '../ansicht';
import { springen } from '../springen';
import { Rechenweg } from '../teile/Rechenweg';
import type { KontoKurse, KursEingabe, KurseAnsicht } from '../vertrag/kurse';
import './kurse.css';

interface Eigenschaften {
  konto: KontoKurse;
  ansicht: KurseAnsicht;
  /** Neue Ansicht nach Eintragen oder Entfernen. */
  onGeaendert: (ansicht: KurseAnsicht) => void;
}

export function Umrechnung({ konto, ansicht, onGeaendert }: Eigenschaften) {
  const [formular, setFormular] = useState(false);
  const [meldung, setMeldung] = useState<{ art: 'gut' | 'fehler'; text: string } | null>(null);
  // Nach dem Speichern zurück auf „Kurs eintragen“ – erst, wenn der Knopf wieder da ist.
  const fokusZurueck = useRef(false);
  useEffect(() => {
    if (!formular && fokusZurueck.current) {
      fokusZurueck.current = false;
      document.querySelector<HTMLElement>('[data-kurs-neu]')?.focus();
    }
  }, [formular]);
  const g = konto.gegenwert;

  const entfernen = (id: number) => {
    aufrufen('kurs_loeschen', { id })
      .then((antwort) => {
        setMeldung({ art: 'gut', text: antwort.text });
        onGeaendert(antwort.ansicht);
        datenGeaendert();
      })
      .catch((grund: unknown) => setMeldung({ art: 'fehler', text: fehlertext(grund) }));
  };

  return (
    <section className="kurse" aria-label="Umrechnung in Euro" data-kurse={konto.konto_id}>
      <h3 className="abschnitt-titel">In Euro</h3>
      <div className="kurse__kopf">
        <span className="kurse__wert">
          {g ? (
            <span className="kennzahl__wert zahl" data-kennzahl={g.schluessel}>
              {g.betrag.text}
            </span>
          ) : (
            <span className="kennzahl__wert" data-kurs-fehlt>
              nicht umgerechnet
            </span>
          )}
        </span>
        <span className={`pille pille--${konto.ton}`} data-kurs-zustand>
          {konto.zustand}
        </span>
      </div>
      {g && <Rechenweg zeilen={g.rechenweg} ergebnisTitel="In Euro" ergebnis={g.betrag} schluessel={g.schluessel} />}
      <p className="kurse__hinweis">{konto.hinweis}</p>

      <div role="status" aria-live="polite">
        {meldung && (
          <div className={`hinweis hinweis--${meldung.art}`} data-meldung={meldung.art}>
            {meldung.text}
          </div>
        )}
      </div>

      {formular ? (
        <KursFormular
          waehrung={konto.waehrung}
          ansicht={ansicht}
          onAbbrechen={() => setFormular(false)}
          onGespeichert={(text, neu) => {
            setFormular(false);
            setMeldung({ art: 'gut', text });
            onGeaendert(neu);
            datenGeaendert();
            fokusZurueck.current = true;
          }}
        />
      ) : (
        <>
          <h3 className="abschnitt-titel">Kurse für {konto.waehrung}</h3>
          {konto.kurse.length === 0 ? (
            <p className="kurse__hinweis">Noch kein Kurs hinterlegt.</p>
          ) : (
            <ul className="kurse__liste">
              {konto.kurse.map((k) => (
                <li key={k.id} className="kurse__zeile" data-kurs={k.id}>
                  <span className="kurse__text">
                    <span className="kurse__kurs">
                      <span className="zahl">{k.kurs}</span>
                      {k.gilt && <span className="pille pille--neutral">gilt heute</span>}
                    </span>
                    <span className="kurse__unter">
                      {k.tag} · {k.quelle} · {k.herkunft}
                      {k.eingabe && ` · ${k.eingabe}`}
                    </span>
                  </span>
                  <span className="kurse__knoepfe">
                    {k.buchung_id !== null && (
                      <button
                        type="button"
                        className="knopf knopf--klein"
                        onClick={() => springen({ seite: 'geld', reiter: 'buchungen', id: k.buchung_id })}
                      >
                        Zur Buchung →
                      </button>
                    )}
                    {k.loeschbar && (
                      <button
                        type="button"
                        className="knopf knopf--klein"
                        disabled={ansicht.nur_lesen}
                        aria-label={`Kurs vom ${k.tag} entfernen`}
                        onClick={() => entfernen(k.id)}
                      >
                        Entfernen
                      </button>
                    )}
                  </span>
                </li>
              ))}
            </ul>
          )}
          <div className="formular__knoepfe formular__knoepfe--links">
            <button
              type="button"
              className="knopf knopf--dunkel"
              data-kurs-neu
              disabled={ansicht.nur_lesen}
              onClick={() => {
                setMeldung(null);
                setFormular(true);
              }}
            >
              Kurs eintragen
            </button>
          </div>
          <p className="kurse__erklaerung">{ansicht.erklaerung}</p>
        </>
      )}
    </section>
  );
}

function KursFormular({
  waehrung,
  ansicht,
  onAbbrechen,
  onGespeichert,
}: {
  waehrung: string;
  ansicht: KurseAnsicht;
  onAbbrechen: () => void;
  onGespeichert: (text: string, ansicht: KurseAnsicht) => void;
}) {
  const k = useId();
  const [eingabe, setEingabe] = useState<KursEingabe>({
    waehrung,
    tag: ansicht.heute,
    kurs: '',
    richtung: 'einheiten_je_euro',
    quelle: '',
  });
  const [fehler, setFehler] = useState<string | null>(null);
  const [sendet, setSendet] = useState(false);

  const absenden = (ereignis: FormEvent) => {
    ereignis.preventDefault();
    setSendet(true);
    setFehler(null);
    aufrufen('kurs_eintragen', { eingabe })
      .then((antwort) => onGespeichert(antwort.text, antwort.ansicht))
      .catch((grund: unknown) => {
        setFehler(fehlertext(grund));
        setSendet(false);
      });
  };

  return (
    <form className="kurse__formular" onSubmit={absenden} noValidate data-kurs-formular>
      <h3 className="abschnitt-titel">Kurs für {waehrung} eintragen</h3>
      <label className="feld" htmlFor={`${k}-richtung`}>
        Wie ist der Kurs angegeben?
        <select
          id={`${k}-richtung`}
          className="eingabe auswahl"
          value={eingabe.richtung}
          onChange={(e) => setEingabe({ ...eingabe, richtung: e.target.value as KursEingabe['richtung'] })}
        >
          <option value="einheiten_je_euro">1 € sind … {waehrung} (wie bei der EZB)</option>
          <option value="euro_je_einheit">1 {waehrung} kostet … €</option>
        </select>
      </label>
      <div className="kurse__paar">
        <label className="feld" htmlFor={`${k}-kurs`}>
          Kurs
          <input
            id={`${k}-kurs`}
            className="eingabe"
            type="text"
            inputMode="decimal"
            autoComplete="off"
            placeholder="z. B. 1,0870"
            value={eingabe.kurs}
            autoFocus
            onChange={(e) => setEingabe({ ...eingabe, kurs: e.target.value })}
          />
        </label>
        <label className="feld" htmlFor={`${k}-tag`}>
          Tag, an dem er galt
          <input
            id={`${k}-tag`}
            className="eingabe"
            type="text"
            inputMode="numeric"
            autoComplete="off"
            placeholder="TT.MM.JJJJ"
            value={eingabe.tag}
            onChange={(e) => setEingabe({ ...eingabe, tag: e.target.value })}
          />
        </label>
      </div>
      <label className="feld" htmlFor={`${k}-quelle`}>
        Quelle
        <input
          id={`${k}-quelle`}
          className="eingabe"
          type="text"
          maxLength={120}
          placeholder="z. B. EZB-Referenzkurs"
          value={eingabe.quelle}
          onChange={(e) => setEingabe({ ...eingabe, quelle: e.target.value })}
        />
        <span className="feld__hilfe">Woher stammt der Kurs? Die Angabe steht später im Rechenweg.</span>
      </label>
      {fehler && (
        <div className="hinweis hinweis--fehler" role="alert">
          {fehler}
        </div>
      )}
      <div className="formular__knoepfe formular__knoepfe--links">
        <button type="submit" className="knopf knopf--dunkel" disabled={sendet}>
          Kurs speichern
        </button>
        <button type="button" className="knopf" onClick={onAbbrechen}>
          Abbrechen
        </button>
      </div>
    </form>
  );
}
