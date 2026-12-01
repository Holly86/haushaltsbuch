// P3 · Verträge (Verträge, Kredite, Versicherungen, Wächter) (docs/PLAN-SCHRITT-2.md). Nur dieses Arbeitspaket ändert diese Datei.
import { useCallback, useState } from 'react';
import { useAnsicht } from '../ansicht';
import { startReiter } from '../bereiche';
import { idAusAdresse } from '../springen';
import { Reiter } from '../teile/Reiter';
import { SchreibenEntwurf } from '../teile/SchreibenEntwurf';
import { Seitenpanel } from '../teile/Seitenpanel';
import type { Kennzahl } from '../vertrag';
import type { Schreiben } from '../vertrag/schreiben';
import type { VertragEingabe } from '../vertrag/vertraege';
import { Einzelheiten } from '../vertraege/Einzelheiten';
import { Erstattungen } from '../vertraege/Erstattungen';
import { Massnahmen } from '../vertraege/Massnahmen';
import { Vergleichen } from '../vertraege/Vergleichen';
import { VertragFormular } from '../vertraege/VertragFormular';
import { Waechter } from '../vertraege/Waechter';
import { Pille, RechenwegPanel } from '../vertraege/teile';
import '../vertraege/vertraege.css';

/** Hat dieser Teil schon Inhalt? Erst auf true setzen, wenn er fertig ist. */
export const VERFUEGBAR = true;

// Schritt 4 (T2): „Vergleichen“ und „Maßnahmen“ gehören zum Bereich Verträge – kein neuer Menüpunkt.
const NAMEN = ['Verträge', 'Vergleichen', 'Maßnahmen', 'Wächter', 'Erstattungen'];

type Panel =
  | { art: 'rechenweg'; kennzahl: Kennzahl }
  | { art: 'formular'; eingabe: VertragEingabe }
  | { art: 'schreiben'; schreiben: Schreiben };

export function Vertraege() {
  const { daten, fehler } = useAnsicht('vertraege_ansicht');
  const [reiter, setReiter] = useState(() => startReiter(NAMEN, NAMEN));
  const [gewaehlt, setGewaehlt] = useState<number | null>(idAusAdresse);
  const [panel, setPanel] = useState<Panel | null>(null);
  const schliessen = useCallback(() => setPanel(null), []);

  if (!daten) {
    return fehler ? (
      <div className="hinweis hinweis--fehler" role="alert">
        {fehler}
      </div>
    ) : null;
  }

  const alle = daten.gruppen.flatMap((g) => g.zeilen);
  // Ohne Wahl steht der erste Vertrag rechts – die Seite ist nie halb leer.
  const aktiv = alle.find((z) => z.id === gewaehlt)?.id ?? alle[0]?.id ?? null;
  const offeneHinweise = daten.hinweise.filter((w) => w.status === 'offen').length;
  const zuVertrag = (id: number) => {
    setGewaehlt(id);
    setReiter('Verträge');
  };

  return (
    <>
      <Reiter namen={NAMEN} aktiv={reiter} verfuegbar={NAMEN} onWahl={setReiter} />

      {fehler && (
        <div className="hinweis hinweis--fehler" role="alert">
          {fehler}
        </div>
      )}

      {reiter === 'Verträge' && (
        <>
          {daten.kennzahlen.length > 0 && (
            <section className="kennzahlen vt-kennzahlen" aria-label="Kennzahlen">
              {daten.kennzahlen.map((kennzahl) => (
                <div key={kennzahl.schluessel} className="karte kennzahl">
                  <span className="kennzahl__titel">{kennzahl.titel}</span>
                  <span className="kennzahl__wert zahl" data-kennzahl={kennzahl.schluessel}>
                    {kennzahl.betrag.text}
                  </span>
                  {kennzahl.untertitel && <span className="kennzahl__titel">{kennzahl.untertitel}</span>}
                  <button
                    type="button"
                    className="knopf knopf--klein"
                    onClick={() => setPanel({ art: 'rechenweg', kennzahl })}
                  >
                    Wie gerechnet?
                  </button>
                </div>
              ))}
            </section>
          )}

          <div className="vt-kopfzeile">
            <span className="vt-kopfzeile__text">
              {offeneHinweise > 0 &&
                (offeneHinweise === 1 ? '1 Hinweis des Wächters wartet. ' : `${offeneHinweise} Hinweise des Wächters warten. `)}
            </span>
            {offeneHinweise > 0 && (
              <button type="button" className="knopf" onClick={() => setReiter('Wächter')}>
                Zum Wächter <span aria-hidden="true">→</span>
              </button>
            )}
            <button
              type="button"
              className="knopf knopf--dunkel"
              onClick={() => setPanel({ art: 'formular', eingabe: daten.neu })}
            >
              Vertrag anlegen
            </button>
          </div>

          {alle.length === 0 ? (
            <section className="karte">
              <p className="karte__leer">{daten.leer}</p>
            </section>
          ) : (
            <div className="vt-spalten">
              <nav className="karte vt-liste" aria-label="Verträge nach Art" data-vertragsliste>
                {daten.gruppen.map((gruppe) => (
                  <div key={gruppe.kennung}>
                    <div className="vt-gruppe">
                      <span>{gruppe.titel}</span>
                      {gruppe.summe && (
                        <span className="vt-gruppe__summe">
                          <span className="zahl" data-kennzahl={gruppe.summe.schluessel}>
                            {gruppe.summe.betrag.text}
                          </span>{' '}
                          im Jahr
                        </span>
                      )}
                    </div>
                    {gruppe.zeilen.map((zeile) => (
                      <button
                        key={zeile.id}
                        type="button"
                        className="vt-zeile"
                        aria-current={zeile.id === aktiv ? 'true' : undefined}
                        data-vertrag-zeile={zeile.id}
                        onClick={() => setGewaehlt(zeile.id)}
                      >
                        <span className="vt-zeile__name">{zeile.name}</span>
                        <span className="vt-zeile__betrag zahl">{zeile.betrag.text}</span>
                        <span className="vt-zeile__unter">{zeile.unter}</span>
                        <span className="vt-zeile__pille">{zeile.pille && <Pille pille={zeile.pille} />}</span>
                      </button>
                    ))}
                  </div>
                ))}
              </nav>

              {aktiv !== null && (
                <div className="vt-einzel" data-seitenpanel="vertrag">
                  <Einzelheiten
                    ansicht={daten}
                    id={aktiv}
                    onRechenweg={(kennzahl) => setPanel({ art: 'rechenweg', kennzahl })}
                    onBearbeiten={(eingabe) => setPanel({ art: 'formular', eingabe })}
                    onSchreiben={(schreiben) => setPanel({ art: 'schreiben', schreiben })}
                  />
                </div>
              )}
            </div>
          )}
        </>
      )}

      {reiter === 'Vergleichen' && <Vergleichen onRechenweg={(kennzahl) => setPanel({ art: 'rechenweg', kennzahl })} />}

      {reiter === 'Maßnahmen' && <Massnahmen onRechenweg={(kennzahl) => setPanel({ art: 'rechenweg', kennzahl })} />}

      {reiter === 'Wächter' && (
        <Waechter
          ansicht={daten}
          onSchreiben={(schreiben) => setPanel({ art: 'schreiben', schreiben })}
          onVertrag={zuVertrag}
          onAnlegen={(eingabe) => setPanel({ art: 'formular', eingabe })}
        />
      )}

      {reiter === 'Erstattungen' && <Erstattungen ansicht={daten} />}

      {panel?.art === 'rechenweg' && <RechenwegPanel kennzahl={panel.kennzahl} onSchliessen={schliessen} />}
      {panel?.art === 'formular' && (
        <VertragFormular
          key={panel.eingabe.id ?? 'neu'}
          ansicht={daten}
          start={panel.eingabe}
          onSchliessen={schliessen}
          onGespeichert={(id) => {
            setPanel(null);
            zuVertrag(id);
          }}
        />
      )}
      {panel?.art === 'schreiben' && (
        <Seitenpanel titel={panel.schreiben.titel} onSchliessen={schliessen} schwebend>
          <div className="vt-panel-inhalt">
            <SchreibenEntwurf schreiben={panel.schreiben} />
          </div>
        </Seitenpanel>
      )}
    </>
  );
}
