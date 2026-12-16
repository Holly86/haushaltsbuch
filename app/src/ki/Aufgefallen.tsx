// Schritt 10 · I: Start-Kachel „Aufgefallen“. Das Programm sieht die Zahlen im Hintergrund selbst
// durch (Ausreißer, Trends, Preiserhöhungen, Fristen, Prognosen); die KI ordnet und formuliert,
// wenn sie angebunden ist. Hier wird nichts gerechnet und nichts formatiert: Titel, Sätze, Zahlen
// und Rechenwege kommen fertig aus dem Kern (`analyse_ansicht`).
//
// - Die Kennzahl eines Fundes ist anklickbar und öffnet ihren Rechenweg.
// - „Ansehen →“ springt in die passende Auswertung oder Seite; „Später“ und „Nicht interessant“
//   blenden aus (mit „Rückgängig“ in der Meldung).
// - Themen sind Folgefragen als Chips; ein Klick öffnet die Abfrage in Überblick › Auswertungen.
// - Ist ein Lauf fällig (erster Start des Tages, nach dem Einlesen), stößt die Kachel ihn an; er
//   läuft ohne Sperre, die Statusanzeige unten rechts zeigt die Wartezeit und „Abbrechen“.
import { useCallback, useEffect, useRef, useState } from 'react';
import '../auswertung/berichte.css';
import '../teile/laden.css';
import './aufgefallen.css';
import { aufrufen, fehlertext } from '../api';
import { springen, springenMitFilter } from '../springen';
import { melden } from '../teile/Meldungen';
import { Rechenweg } from '../teile/Rechenweg';
import { Seitenpanel } from '../teile/Seitenpanel';
import type { Abfrage } from '../vertrag/auswertung';
import type { AufgefallenAnsicht, FundKennzahl, FundRueckmeldung, FundSprung, FundZeile } from '../vertrag/analyse';

/** Öffnet eine Abfrage in Überblick › Auswertungen (die Seite liest sie beim Aufbau). */
export function auswertungOeffnen(abfrage: Abfrage): void {
  springenMitFilter({ seite: 'auswertungen', reiter: 'abfrage', id: null }, { abfrage: JSON.stringify(abfrage) });
}

function ansehen(sprung: FundSprung): void {
  if (sprung.abfrage) auswertungOeffnen(sprung.abfrage);
  else springen({ seite: sprung.seite, reiter: sprung.reiter, id: sprung.id });
}

function Wert({ kennzahl, onRechenweg }: { kennzahl: FundKennzahl; onRechenweg: (k: FundKennzahl) => void }) {
  return (
    <button
      type="button"
      className="af__wert"
      title="Wie gerechnet?"
      aria-label={`${kennzahl.titel}: ${kennzahl.betrag.text} – Wie gerechnet?`}
      onClick={() => onRechenweg(kennzahl)}
    >
      <span className="af__wert-titel">{kennzahl.titel}</span>{' '}
      <span className="zahl" data-kennzahl={kennzahl.schluessel}>
        {kennzahl.betrag.text}
      </span>
    </button>
  );
}

export function Aufgefallen() {
  const [ansicht, setAnsicht] = useState<AufgefallenAnsicht | null>(null);
  const [fehler, setFehler] = useState<string | null>(null);
  const [laeuft, setLaeuft] = useState(false);
  const [alle, setAlle] = useState(false);
  const [rechenweg, setRechenweg] = useState<FundKennzahl | null>(null);
  const angestossen = useRef(false);
  const lebt = useRef(true);

  const laufen = useCallback((erzwingen: boolean) => {
    setLaeuft(true);
    setFehler(null);
    aufrufen('analyse_laufen', { erzwingen })
      .then((a) => lebt.current && setAnsicht(a))
      .catch((g: unknown) => lebt.current && setFehler(fehlertext(g)))
      .finally(() => lebt.current && setLaeuft(false));
  }, []);

  useEffect(() => {
    lebt.current = true;
    aufrufen('analyse_ansicht', {})
      .then((a) => {
        if (!lebt.current) return;
        setAnsicht(a);
        // Einmal je Anzeige: Ist ein Lauf fällig, startet er jetzt im Hintergrund.
        if (a.lauf_faellig && !angestossen.current) {
          angestossen.current = true;
          laufen(false);
        }
      })
      .catch((g: unknown) => lebt.current && setFehler(fehlertext(g)));
    return () => {
      lebt.current = false;
    };
  }, [laufen]);

  const rueckmelden = (fund: FundZeile, was: FundRueckmeldung, rueckgaengig = true) => {
    aufrufen('analyse_rueckmelden', { schluessel: fund.schluessel, was })
      .then((r) => {
        if (lebt.current) setAnsicht(r.ansicht);
        if (r.meldung) {
          melden(
            r.meldung,
            'gut',
            rueckgaengig && was !== 'zurueck' ? { text: 'Rückgängig', tun: () => rueckmelden(fund, 'zurueck', false) } : undefined,
          );
        }
      })
      .catch((g: unknown) => melden(fehlertext(g), 'fehler'));
  };

  if (!ansicht) {
    return fehler ? (
      <section className="karte bk af" aria-label="Aufgefallen" data-start-kachel="aufgefallen">
        <h2 className="bk__titel">Aufgefallen</h2>
        <p className="af__fehler" role="alert">
          {fehler}
        </p>
      </section>
    ) : null;
  }

  const funde = alle ? ansicht.funde : ansicht.funde.slice(0, ansicht.sichtbar);
  const weitere = ansicht.funde.length - ansicht.sichtbar;

  return (
    <section className="karte bk af" aria-labelledby="start-aufgefallen-titel" data-start-kachel="aufgefallen" aria-busy={laeuft}>
      <div className="bk__kopf">
        <h2 id="start-aufgefallen-titel" className="bk__titel">
          Aufgefallen
        </h2>
        {ansicht.aktiv && !ansicht.nur_lesen && (
          <button type="button" className="knopf knopf--klein" disabled={laeuft} onClick={() => laufen(true)} data-aufgefallen-neu>
            Neu analysieren
          </button>
        )}
      </div>

      {laeuft && (
        <p className="af__laeuft" role="status" data-aufgefallen-laeuft>
          <span className="kreisel" aria-hidden="true" />
          Die Zahlen werden gerade durchgesehen … Die Seite bleibt benutzbar.
        </p>
      )}
      {fehler && (
        <p className="af__fehler" role="alert">
          {fehler}
        </p>
      )}
      {ansicht.leer && !laeuft && <p className="af__leer">{ansicht.leer}</p>}

      {funde.length > 0 && (
        <ul className="af__liste" data-aufgefallen-liste>
          {funde.map((f) => (
            <li key={f.schluessel} className={`af__fund af__fund--${f.ton}`} data-fund={f.schluessel} data-fund-art={f.art}>
              <div className="af__fund-kopf">
                <span className={`pille ${f.ton === 'achtung' ? 'pille--achtung' : 'pille--neutral'}`}>{f.art_titel}</span>
                <span className="af__titel">{f.titel}</span>
                {f.status === 'neu' && <span className="pille pille--info">neu</span>}
              </div>
              <p className="af__text">{f.text}</p>
              {f.zusammen.length > 0 && (
                <ul className="af__neben" aria-label="Gehört dazu">
                  {f.zusammen.map((n) => (
                    <li key={n.schluessel} data-fund-neben={n.schluessel}>
                      <span className="af__neben-titel">{n.titel}</span>
                      <Wert kennzahl={n.kennzahl} onRechenweg={setRechenweg} />
                      <button type="button" className="knopf knopf--klein knopf--text knopf--weiter" aria-label={`${n.titel} ansehen`} onClick={() => ansehen(n.sprung)}>
                        Ansehen →
                      </button>
                    </li>
                  ))}
                </ul>
              )}
              <div className="af__fuss">
                <Wert kennzahl={f.kennzahl} onRechenweg={setRechenweg} />
                <span className="af__aktionen">
                  <button
                    type="button"
                    className="knopf knopf--klein knopf--text knopf--weiter"
                    aria-label={`${f.titel} ansehen`}
                    data-fund-ansehen
                    onClick={() => {
                      if (!ansicht.nur_lesen && f.status === 'neu') void aufrufen('analyse_rueckmelden', { schluessel: f.schluessel, was: 'gesehen' }).catch(() => undefined);
                      ansehen(f.sprung);
                    }}
                  >
                    Ansehen →
                  </button>
                  {!ansicht.nur_lesen && (
                    <>
                      <button type="button" className="af__leise" aria-label={`${f.titel}: später`} data-fund-spaeter onClick={() => rueckmelden(f, 'spaeter')}>
                        Später
                      </button>
                      <button
                        type="button"
                        className="af__leise"
                        aria-label={`${f.titel}: nicht interessant`}
                        data-fund-nicht
                        onClick={() => rueckmelden(f, 'nicht_interessant')}
                      >
                        Nicht interessant
                      </button>
                    </>
                  )}
                </span>
              </div>
            </li>
          ))}
        </ul>
      )}

      {weitere > 0 && (
        <button type="button" className="knopf knopf--klein af__mehr" aria-expanded={alle} onClick={() => setAlle((a) => !a)} data-aufgefallen-mehr>
          {alle ? 'Weniger zeigen' : weitere === 1 ? '1 weiterer Fund' : `${weitere} weitere Funde`}
        </button>
      )}

      {ansicht.themen.length > 0 && (
        <div className="af__themen" role="group" aria-label="Themen zum Weiterfragen">
          <span className="af__themen-titel">Weiterfragen</span>
          {ansicht.themen.map((t) => (
            <button key={t.frage} type="button" className="af__chip" data-thema onClick={() => auswertungOeffnen(t.abfrage)}>
              {t.frage} →
            </button>
          ))}
        </div>
      )}

      <p className="af__zeile" data-aufgefallen-zeile>
        {ansicht.zeile}
        {ansicht.hinweis && <span className="af__hinweis"> · {ansicht.hinweis}</span>}
      </p>

      {rechenweg && (
        <Seitenpanel titel={`${rechenweg.titel} – wie gerechnet?`} untertitel="Rechenweg" onSchliessen={() => setRechenweg(null)}>
          <Rechenweg zeilen={rechenweg.rechenweg} ergebnisTitel={rechenweg.titel} ergebnis={rechenweg.betrag} schluessel={rechenweg.schluessel} />
        </Seitenpanel>
      )}
    </section>
  );
}
