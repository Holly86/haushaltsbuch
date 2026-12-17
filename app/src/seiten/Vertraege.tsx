// P3 · Verträge (Verträge, Kredite, Versicherungen, Wächter) (docs/PLAN-SCHRITT-2.md). Nur dieses Arbeitspaket ändert diese Datei.
import { useCallback, useState } from 'react';
import { useAnsicht } from '../ansicht';
import { imProgramm } from '../api';
import { useLaden } from '../buchungen/laden';
import { Abschnitt } from '../teile/Abschnitt';
import { melden } from '../teile/Meldungen';
import { VorschlagListe } from '../vorschlaege/VorschlagListe';
import { idAusAdresse } from '../springen';
import { useUnterseite } from '../unterseite';
import { SchreibenEntwurf } from '../teile/SchreibenEntwurf';
import { Seitenpanel } from '../teile/Seitenpanel';
import { Kennzahl } from '../teile/Kennzahl';
import type { Kennzahl as KennzahlDaten } from '../vertrag';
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
  | { art: 'rechenweg'; kennzahl: KennzahlDaten }
  | { art: 'formular'; eingabe: VertragEingabe }
  | { art: 'schreiben'; schreiben: Schreiben };

export function Vertraege() {
  const { daten, fehler } = useAnsicht('vertraege_ansicht');
  // R3: Verträge, die in den Buchungen stecken könnten (dieselben Vorgänge wie in „Zu erledigen“).
  const vorschlaege = useLaden('vorschlaege_ansicht', { art: 'vertrag' }).daten;
  // Schritt 7 · V: Auch nur Ausgeblendetes zeigt den Abschnitt (dort steht „Doch anzeigen“).
  const vorschlaegeDa = !!vorschlaege && (vorschlaege.aufgaben.length > 0 || vorschlaege.ausgeblendet.length > 0);
  const [reiter, setReiter] = useUnterseite(NAMEN);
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

      {fehler && (
        <div className="hinweis hinweis--fehler" role="alert">
          {fehler}
        </div>
      )}

      {reiter === 'Verträge' && (
        <>
<div className="vt-oben">
          {daten.kennzahlen.length > 0 && (
            <section className="kennzahlen vt-kennzahlen" aria-label="Kennzahlen">
              {daten.kennzahlen.map((kennzahl) => (
                <Kennzahl
                  key={kennzahl.schluessel}
                  titel={kennzahl.titel}
                  wert={kennzahl.betrag}
                  schluessel={kennzahl.schluessel}
                  untertitel={kennzahl.untertitel}
                  onRechenweg={() => setPanel({ art: 'rechenweg', kennzahl })}
                />
              ))}
            </section>
          )}

          <div className="vt-kopfzeile vt-kopfzeile--seite">
            <span className="vt-kopfzeile__text">
              {offeneHinweise > 0 &&
                (offeneHinweise === 1 ? '1 Hinweis des Wächters wartet. ' : `${offeneHinweise} Hinweise des Wächters warten. `)}
            </span>
            {offeneHinweise > 0 && (
              <button type="button" className="knopf knopf--text knopf--weiter" onClick={() => setReiter('Wächter')}>
                Zum Wächter <span aria-hidden="true">→</span>
              </button>
            )}
            <button
              type="button"
              className="knopf knopf--haupt"
              onClick={() => setPanel({ art: 'formular', eingabe: daten.neu })}
            >
              Vertrag anlegen
            </button>
          </div>

          </div>

          {alle.length > 0 && vorschlaege && vorschlaegeDa && (
            <Abschnitt
              titel={vorschlaege.titel}
              merken="vertraege.vorschlaege"
              status={<span className="pille pille--info">{vorschlaege.aufgaben.length}</span>}
              merkmale={{ 'data-vertrag-vorschlaege': '' }}
            >
              <VorschlagListe ansicht={vorschlaege} />
            </Abschnitt>
          )}

          {alle.length === 0 ? (
            <section className="karte" data-vertrag-vorschlaege={vorschlaegeDa ? '' : undefined}>
              {vorschlaege && vorschlaegeDa ? (
                <div className="karte__inhalt">
                  <h2 className="karte__titel">{vorschlaege.titel}</h2>
                  <p className="leise vs-seite__hinweis">{vorschlaege.hinweis}</p>
                  <VorschlagListe ansicht={vorschlaege} />
                </div>
              ) : (
                <p className="karte__leer">{daten.leer}</p>
              )}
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
                <div className="vt-einzel" data-vertrag-einzel>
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
          onGespeichert={(id, name) => {
            const neu = panel.eingabe.id === null;
            setPanel(null);
            if (!imProgramm) {
              melden('Vorschau: Hier würde jetzt gespeichert. Es wurde nichts geändert.');
              return;
            }
            melden(neu ? `Vertrag „${name}“ angelegt.` : `Vertrag „${name}“ gespeichert.`);
            zuVertrag(id);
          }}
          onGeloescht={(name) => {
            setPanel(null);
            melden(imProgramm ? `Vertrag „${name}“ gelöscht.` : 'Vorschau: Hier würde jetzt gelöscht. Es wurde nichts geändert.');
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
