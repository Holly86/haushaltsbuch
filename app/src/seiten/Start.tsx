// Start: oben die Kennzahlen aus dem Kern (die erste sehr groß; der Wert öffnet den Rechenweg),
// darunter „Was braucht Aufmerksamkeit?“ als kompakte Liste, rechts die Konten knapp.
// Es stehen nur Kennzahlen da, die der Kern für den Start liefert – keine erfundenen.
// Schritt 7 · A: Start modular – Kacheln ein-/ausblenden und ordnen (Anordnung aus dem Kern,
// `ansicht.kacheln`), gespeicherte Auswertungen als eigene Kacheln.
import { useCallback, useState, type ReactNode } from 'react';
import '../aufgaben/aufgaben.css';
import '../auswertung/auswertung.css';
import { BudgetsKachelAnsicht, MonatsberichtKachelAnsicht } from '../auswertung/BerichtKacheln';
import { AuswertungKachel } from '../auswertung/Kachel';
import { StartAnpassen } from '../auswertung/StartAnpassen';
import { KalenderExport } from '../kalender/KalenderExport'; // Schritt 10 · V
import { Aufgefallen } from '../ki/Aufgefallen'; // Schritt 10 · I
import { Bankzeichen } from '../teile/Bankzeichen';
import { Kennzahl } from '../teile/Kennzahl';
import { Rechenweg } from '../teile/Rechenweg';
import { Seitenpanel } from '../teile/Seitenpanel';
import { ZuErledigen } from '../teile/ZuErledigen';
import type { StartAnsicht } from '../vertrag';
import type { StartKachel } from '../vertrag/auswertung';

interface Eigenschaften {
  ansicht: StartAnsicht;
  /** Springt zu Geld › Konten und zeigt dort dieses Konto im Dialog. */
  onKonto: (kontoId: number) => void;
}

export function Start({ ansicht, onKonto }: Eigenschaften) {
  const [offen, setOffen] = useState<string | null>(null);
  const [anpassen, setAnpassen] = useState(false);
  // Schritt 10 · V: Fristen und Termine als Kalender-Datei (Knopf in der Liste „Offene Fristen“).
  const [kalender, setKalender] = useState(false);
  const fristen = ansicht.fristen;
  const kacheln = ansicht.kacheln;
  const sichtbar = (bereich: StartKachel['bereich']) => kacheln.filter((k) => k.bereich === bereich && k.sichtbar);
  const gewaehlt = ansicht.kennzahlen.find((k) => k.schluessel === offen) ?? null;

  const schliessen = useCallback(() => {
    setOffen((bisher) => {
      if (bisher) {
        // Fokus zurück auf den Wert, der den Rechenweg geöffnet hat.
        requestAnimationFrame(() => {
          document
            .querySelector<HTMLElement>(`.start__kennzahlen [data-kennzahl="${CSS.escape(bisher)}"], .bk [data-kennzahl="${CSS.escape(bisher)}"]`)
            ?.closest<HTMLElement>('button')
            ?.focus();
        });
      }
      return null;
    });
  }, []);

  const kennzahlKachel = (k: StartKachel, platz: number): ReactNode => {
    if (k.kennung === 'fristen') {
      return (
        <Kennzahl
          key={k.kennung}
          titel={fristen.titel}
          wert={fristen.wert}
          schluessel={fristen.schluessel}
          untertitel={fristen.untertitel}
          hilfe={fristen.hinweis}
          ton={fristen.achtung ? 'achtung' : undefined}
          onRechenweg={() => setOffen(fristen.schluessel)}
        />
      );
    }
    const kennzahl = ansicht.kennzahlen.find((x) => x.schluessel === k.schluessel);
    if (!kennzahl) return null;
    // Zweiter Wert derselben Kachel (z. B. „Überschuss bisher“ unter „Übrig laut Plan“), eigener Rechenweg.
    const zweit = k.zweit_schluessel ? ansicht.kennzahlen.find((x) => x.schluessel === k.zweit_schluessel) : undefined;
    return (
      <Kennzahl
        key={k.kennung}
        titel={kennzahl.titel}
        wert={kennzahl.betrag}
        schluessel={kennzahl.schluessel}
        gross={platz === 0}
        untertitel={
          zweit ? (
            <>
              {kennzahl.untertitel}
              <button
                type="button"
                className="kennzahl__zweit"
                aria-label={`${k.zweit_titel}: ${zweit.betrag.text} – Wie gerechnet?`}
                title="Wie gerechnet?"
                onClick={() => setOffen(zweit.schluessel)}
              >
                <span className="kennzahl__zweit-titel">{k.zweit_titel}</span>{' '}
                <span className="zahl" data-kennzahl={zweit.schluessel}>
                  {zweit.betrag.text}
                </span>
              </button>
            </>
          ) : (
            kennzahl.untertitel
          )
        }
        onRechenweg={() => setOffen(kennzahl.schluessel)}
      />
    );
  };

  const block = (k: StartKachel): ReactNode => {
    if (k.kennung === 'zu_erledigen') return <ZuErledigen key={k.kennung} />;
    if (k.kennung.startsWith('auswertung:')) return <AuswertungKachel key={k.kennung} kachel={k} />;
    // Schritt 10 · R: Monatsbericht und Budgets im Blick (Daten aus `ansicht.berichte`).
    if (k.kennung === 'monatsbericht') {
      const m = ansicht.berichte?.monatsbericht;
      return m ? <MonatsberichtKachelAnsicht key={k.kennung} kachel={m} kennzahlen={ansicht.kennzahlen} onRechenweg={(z) => setOffen(z.schluessel)} /> : null;
    }
    if (k.kennung === 'budgets_im_blick') {
      const b = ansicht.berichte?.budgets;
      return b ? <BudgetsKachelAnsicht key={k.kennung} kachel={b} onRechenweg={(z) => setOffen(z.schluessel)} /> : null;
    }
    // Schritt 10 · I: Funde der Analyse im Hintergrund (die Kachel lädt sich selbst).
    if (k.kennung === 'aufgefallen') return <Aufgefallen key={k.kennung} />;
    if (k.kennung !== 'konten') return null;
    return (
      <section key={k.kennung} className="karte start__konten" aria-labelledby="start-konten-titel">
        <div className="karte__kopf">
          <h2 id="start-konten-titel" className="karte__titel">
            Konten
          </h2>
        </div>
        {ansicht.konten.length === 0 && <p className="karte__leer">Noch keine Konten angelegt.</p>}
        {ansicht.konten.map((konto) => (
          <button
            key={konto.id}
            type="button"
            className="kontozeile"
            title={konto.erklaerung ?? undefined}
            onClick={() => onKonto(konto.id)}
          >
            <Bankzeichen konto={konto.id} groesse="klein" />
            <span className="kontozeile__text">
              <span className="kontozeile__name">{konto.name}</span>
              <span className="kontozeile__unter">
                {konto.bank} ·{' '}
                <span className={konto.zustand === 'achtung' ? 'kontozeile__achtung' : undefined}>{konto.aktualitaet}</span>
              </span>
            </span>
            <span className="kontozeile__stand zahl" data-kennzahl={konto.stand_schluessel}>
              {konto.stand.text}
            </span>
          </button>
        ))}
      </section>
    );
  };

  const oben = sichtbar('oben');
  const seite = sichtbar('seite');

  return (
    <div className="start">
      <div className="start__haupt">
        {oben.length > 0 && (
          <section className="kennzahlen start__kennzahlen" aria-label="Kennzahlen">
            {oben.map(kennzahlKachel)}
          </section>
        )}
        {sichtbar('haupt').map(block)}
        <div className="start__anpassen">
          <button type="button" className="knopf knopf--klein" onClick={() => setAnpassen(true)} data-start-anpassen-knopf>
            Start anpassen …
          </button>
        </div>
      </div>

      {seite.length > 0 && <div className="start__seite">{seite.map(block)}</div>}

      {anpassen && <StartAnpassen kacheln={kacheln} onSchliessen={() => setAnpassen(false)} />}

      {offen === fristen.schluessel && !kalender && (
        <Seitenpanel
          titel={fristen.titel}
          untertitel="Offene Punkte mit Frist, früheste zuerst"
          breite="schmal"
          onSchliessen={schliessen}
          fuss={
            // Schritt 10 · V: alle Fristen und Termine (auch spätere) als Datei für den eigenen Kalender.
            <button type="button" className="knopf" onClick={() => setKalender(true)} data-kalender-knopf>
              Als Kalender-Datei …
            </button>
          }
        >
          {fristen.zeilen.length === 0 ? (
            <p className="start__fristen-hinweis" data-fristen-leer>
              Zurzeit ist keine Frist offen. Spätere Fristen und Termine lassen sich als Kalender-Datei speichern.
            </p>
          ) : (
            <>
              <ul className="start__fristen" data-fristen-liste>
                {fristen.zeilen.map((z) => (
                  <li key={z.aufgabe_id} className="start__frist">
                    <span>{z.titel}</span>
                    <span className={`pille ${z.achtung ? 'pille--achtung' : 'pille--neutral'}`}>{z.frist}</span>
                  </li>
                ))}
              </ul>
              <p className="start__fristen-hinweis">Antworten gibt es unten in „Was braucht Aufmerksamkeit?“.</p>
            </>
          )}
        </Seitenpanel>
      )}
      {kalender && (
        <KalenderExport
          onSchliessen={() => {
            setKalender(false);
            schliessen();
          }}
        />
      )}

      {gewaehlt && (
        <Seitenpanel titel={`${gewaehlt.titel} – wie gerechnet?`} untertitel="Rechenweg" onSchliessen={schliessen}>
          <Rechenweg
            zeilen={gewaehlt.rechenweg}
            ergebnisTitel={gewaehlt.titel}
            ergebnis={gewaehlt.betrag}
            schluessel={gewaehlt.schluessel}
          />
        </Seitenpanel>
      )}
    </div>
  );
}
