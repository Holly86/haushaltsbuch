// AP4 · System › Konten und Banken (docs/PLAN-SCHRITT-1.md).
// Liste aller Konten (aufgelöste abgesetzt), Anlegen und Ändern im Dialog, die Liste bleibt dahinter stehen.
// Schritt 6 (R1): Nach dem Speichern schließt der Dialog, eine Meldung sagt, was geschah („Ansehen →“
// öffnet ein neues Konto). „Verwalten“ ist ein aufklappbarer Abschnitt. Fehler bleiben im Dialog stehen.
// Schritt 6: Der Abruf bei der Bank (direkt und über einen Dienst) ist ausgebaut – Umsätze kommen über Kontoauszüge und Exporte.
import { useCallback, useEffect, useState } from 'react';
import { aufrufen, fehlertext } from '../api';
import { datenGeaendert, useAnsicht } from '../ansicht';
import '../aufgaben/aufgaben.css';
import { KontoFormular } from '../aufgaben/KontoFormular';
import { Rueckfrage } from '../aufgaben/Rueckfrage';
import { Abschnitt } from '../teile/Abschnitt';
import { Bankzeichen } from '../teile/Bankzeichen';
import { melden } from '../teile/Meldungen';
import { Seitenpanel } from '../teile/Seitenpanel';
import { SPRUNG_EREIGNIS, type SprungZiel } from '../springen';
import type { KontoEintrag } from '../vertrag/aufgaben';

/** Hat dieser Teil schon Inhalt? Erst auf true setzen, wenn er fertig ist. */
export const VERFUEGBAR = true;

const REITER = 'konten-und-banken';

/** Konto aus der Adresse (?reiter=konten-und-banken&id=3), z. B. nach einem Sprung aus „Zu erledigen“. */
function kontoAusAdresse(): number | 'neu' | null {
  const adresse = new URLSearchParams(window.location.search);
  if (adresse.get('reiter') !== REITER) return null;
  const id = adresse.get('id');
  if (id === 'neu') return 'neu';
  return id && /^\d+$/.test(id) ? Number(id) : null;
}

type Frage = { art: 'aufloesen' | 'loeschen'; konto: KontoEintrag };

export function KontenUndBanken() {
  const { daten, fehler, setzen } = useAnsicht('konten_verwaltung');
  const [gewaehlt, setGewaehlt] = useState<number | 'neu' | null>(kontoAusAdresse);
  const [verwaltenFehler, setVerwaltenFehler] = useState<string | null>(null);
  const [frage, setFrage] = useState<Frage | null>(null);

  // Sprung aus „Zu erledigen“, während diese Seite schon offen ist.
  useEffect(() => {
    const beiSprung = (ereignis: Event) => {
      const ziel = (ereignis as CustomEvent<SprungZiel>).detail;
      if (ziel.seite === 'einstellungen' && ziel.reiter === REITER && ziel.id !== null) {
        setGewaehlt(ziel.id);
      }
    };
    window.addEventListener(SPRUNG_EREIGNIS, beiSprung);
    return () => window.removeEventListener(SPRUNG_EREIGNIS, beiSprung);
  }, []);

  const konto = typeof gewaehlt === 'number' ? (daten?.konten.find((x) => x.id === gewaehlt) ?? null) : null;

  const schliessen = useCallback(() => {
    setGewaehlt((bisher) => {
      requestAnimationFrame(() => {
        const ziel =
          bisher === 'neu'
            ? document.querySelector<HTMLElement>('[data-konto-neu]')
            : document.querySelector<HTMLElement>(`[data-konto-verwaltung="${bisher}"]`);
        ziel?.focus();
      });
      return null;
    });
  }, []);

  /** Auflösen, wieder öffnen, löschen: bei Erfolg Dialog zu und melden, sonst Fehler im Dialog. */
  const ausfuehren = (aufruf: Promise<string>) => {
    setVerwaltenFehler(null);
    aufruf
      .then((text) => {
        schliessen();
        melden(text);
        datenGeaendert();
      })
      .catch((grund: unknown) => setVerwaltenFehler(fehlertext(grund)));
  };

  const verschieben = (id: number, richtung: 'oben' | 'unten') => {
    aufrufen('konto_verschieben', { id, richtung })
      .then((neu) => {
        setzen(neu);
        datenGeaendert();
        requestAnimationFrame(() =>
          document.querySelector<HTMLElement>(`[data-verschieben="${richtung}"]:not(:disabled)`)?.focus(),
        );
      })
      .catch((grund: unknown) => setVerwaltenFehler(fehlertext(grund)));
  };

  const zeile = (k: KontoEintrag) => (
    <button
      key={k.id}
      type="button"
      className={`kontoliste__zeile${k.aktiv ? '' : ' kontoliste__zeile--aufgeloest'}`}
      data-konto-verwaltung={k.id}
      aria-expanded={k.id === gewaehlt}
      onClick={() => {
        setVerwaltenFehler(null);
        setGewaehlt(k.id);
      }}
    >
      <span className="mit-bankzeichen">
        <Bankzeichen konto={k.id} />
        <span>
          <span className="kontoliste__name">{k.name}</span>
          <span className="kontoliste__unter" data-konto-nummer>
            {[k.bank, k.nummer].filter(Boolean).join(' · ') ||
              (k.eingabe.art === 'kreditkarte' ? 'ohne Bank und Kartennummer' : 'ohne Bank und IBAN')}
          </span>
        </span>
      </span>
      <span>
        <span className="kontoliste__name">{k.art_text}</span>
        <span className="kontoliste__unter">{k.besitzer_text}</span>
      </span>
      <span>
        <span>{k.zugang_text}</span>
        {k.zustand_text && (
          <span className="kontoliste__unter">
            <span className="pille pille--neutral">{k.zustand_text}</span>
          </span>
        )}
      </span>
      <span>
        <span className="zahl">{k.anfangssaldo_text}</span>
        <span className="kontoliste__unter">
          {k.anfangsdatum_text} · {k.buchungen_text}
        </span>
      </span>
    </button>
  );

  const aktive = daten?.konten.filter((k) => k.aktiv) ?? [];
  const aufgeloeste = daten?.konten.filter((k) => !k.aktiv) ?? [];

  return (
    <>
      {/* Ohne Daten zeigt der Seitenbereich den Fehler mit „Erneut laden“ (teile/Laden.tsx). */}
      {fehler && daten && (
        <div className="hinweis hinweis--fehler" role="alert">
          {fehler}
        </div>
      )}

      {daten && (
        <div className="spalten">
          <section className="karte spalten__breit" aria-labelledby="konten-titel">
            <div className="karte__kopf">
              <h2 id="konten-titel" className="karte__titel">
                Konten und Zugang
              </h2>
              <button
                type="button"
                className="knopf knopf--haupt"
                data-konto-neu
                aria-expanded={gewaehlt === 'neu'}
                onClick={() => {
                  setVerwaltenFehler(null);
                  setGewaehlt('neu');
                }}
              >
                + Konto hinzufügen
              </button>
            </div>
            <div className="schiebekasten">
              <div className="kontoliste">
                <div className="kontoliste__kopf" aria-hidden="true">
                  <span>Konto</span>
                  <span>Art und Besitzer</span>
                  <span>Zugang</span>
                  <span>Anfangssaldo</span>
                </div>
                {aktive.length === 0 && <p className="karte__leer">Noch keine Konten angelegt.</p>}
                {aktive.map(zeile)}
                {aufgeloeste.length > 0 && (
                  <>
                    <div className="kontoliste__abschnitt">Aufgelöst – bleiben für alte Buchungen erhalten</div>
                    {aufgeloeste.map(zeile)}
                  </>
                )}
              </div>
            </div>
            <p className="tabelle__fuss kontoliste__fuss">
              Umsätze kommen über Kontoauszüge und Exporte (CSV, camt, Excel) im Eingang, über den beobachteten Ordner
              oder von Hand. Das Programm liest nur – Zahlungen löst es nie aus.
            </p>
          </section>

          {gewaehlt === 'neu' && (
            <KontoFormular
              key="neu"
              verwaltung={daten}
              id={null}
              start={daten.neu}
              onZurueck={schliessen}
              onGespeichert={(text, id) => {
                // Schließen und melden; „Ansehen →“ öffnet das neue Konto.
                schliessen();
                melden(text, 'gut', id === null ? undefined : { text: 'Ansehen →', tun: () => setGewaehlt(id) });
              }}
              rahmen={({ formular, knoepfe }) => (
                <Seitenpanel titel="Neues Konto" onSchliessen={schliessen} fuss={knoepfe}>
                  <div className="konto-panel__inhalt">{formular}</div>
                </Seitenpanel>
              )}
            />
          )}

          {konto && (
            <KontoFormular
              key={konto.id}
              verwaltung={daten}
              id={konto.id}
              start={konto.eingabe}
              onZurueck={schliessen}
              onGespeichert={(text) => {
                schliessen();
                melden(text);
              }}
              rahmen={({ formular, knoepfe }) => (
                <Seitenpanel titel={`${konto.name} ändern`} onSchliessen={schliessen} fuss={knoepfe}>
                  <div className="konto-panel__inhalt">{formular}</div>
                  <div className="konto-panel__abschnitte">
                    <Abschnitt
                      titel="Verwalten"
                      flach
                      kurz={konto.aktiv ? konto.buchungen_text : `aufgelöst · ${konto.buchungen_text}`}
                      merkmale={{ 'data-konto-verwalten': '' }}
                    >
                      <div className="konto-panel__verwalten">
                        {konto.aktiv && (
                          <div className="formular__knoepfe formular__knoepfe--links">
                            <button
                              type="button"
                              className="knopf"
                              data-verschieben="oben"
                              disabled={!konto.nach_oben}
                              onClick={() => verschieben(konto.id, 'oben')}
                            >
                              Nach oben
                            </button>
                            <button
                              type="button"
                              className="knopf"
                              data-verschieben="unten"
                              disabled={!konto.nach_unten}
                              onClick={() => verschieben(konto.id, 'unten')}
                            >
                              Nach unten
                            </button>
                          </div>
                        )}
                        <div className="formular__knoepfe formular__knoepfe--links">
                          {konto.aktiv ? (
                            <button type="button" className="knopf" onClick={() => setFrage({ art: 'aufloesen', konto })}>
                              Konto auflösen
                            </button>
                          ) : (
                            <button
                              type="button"
                              className="knopf"
                              onClick={() => ausfuehren(aufrufen('konto_wieder_oeffnen', { id: konto.id }))}
                            >
                              Wieder in Gebrauch nehmen
                            </button>
                          )}
                          {konto.loeschbar && (
                            <button type="button" className="knopf" onClick={() => setFrage({ art: 'loeschen', konto })}>
                              Konto löschen
                            </button>
                          )}
                        </div>
                        <span className="feld__hilfe">
                          {konto.loeschbar
                            ? 'Ohne Buchungen lässt sich das Konto ganz löschen.'
                            : 'Konten mit Buchungen werden aufgelöst statt gelöscht; die alten Buchungen bleiben.'}
                        </span>
                        {verwaltenFehler && (
                          <div className="hinweis hinweis--fehler" role="alert" data-meldung="fehler">
                            {verwaltenFehler}
                          </div>
                        )}
                      </div>
                    </Abschnitt>
                  </div>
                </Seitenpanel>
              )}
            />
          )}
        </div>
      )}

      {frage && (
        <Rueckfrage
          titel={frage.art === 'aufloesen' ? `„${frage.konto.name}“ auflösen?` : `„${frage.konto.name}“ löschen?`}
          text={
            frage.art === 'aufloesen'
              ? 'Das Konto bleibt mit allen alten Buchungen erhalten, wird aber nicht mehr bebucht und im Eingang nicht mehr gefunden. Das geht nur, wenn sein Stand 0,00 € ist.'
              : 'Das Konto wird ganz entfernt. Es hat keine Buchungen.'
          }
          ja={frage.art === 'aufloesen' ? 'Auflösen' : 'Löschen'}
          onAbbrechen={() => setFrage(null)}
          onJa={() => {
            const { art, konto: k } = frage;
            setFrage(null);
            ausfuehren(aufrufen(art === 'aufloesen' ? 'konto_aufloesen' : 'konto_loeschen', { id: k.id }));
          }}
        />
      )}
    </>
  );
}
