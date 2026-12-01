// S1 · Steuermappe (docs/PLAN-SCHRITT-3.md). Nur dieses Arbeitspaket ändert diese Datei.
// Reiter Steuern › Steuermappe: je Person und Jahr; ?id=… springt zu einem Fall.
// Alle Texte, Beträge und Summen kommen fertig aus dem Kern (kern::steuermappe::ansicht).
import { useCallback, useState } from 'react';
import { aufrufen } from '../api';
import { useLaden } from '../buchungen/laden';
import { useAktion } from '../besitz/aktion';
import { idAusAdresse } from '../springen';
import '../steuermappe/steuermappe.css';
import { FallFormular } from '../steuermappe/FallFormular';
import { FallPanel } from '../steuermappe/FallPanel';
import { SummePanel } from '../steuermappe/SummePanel';
import { Seitenpanel } from '../teile/Seitenpanel';
import type { FallEingabe, MappeSumme, SteuermappeAnsicht } from '../vertrag/steuermappe';

/** Hat dieser Teil schon Inhalt? Erst auf true setzen, wenn er fertig ist. */
export const VERFUEGBAR = true;

type Panel =
  | { art: 'fall'; id: number }
  | { art: 'neu'; eingabe: FallEingabe }
  | { art: 'summe'; summe: MappeSumme }
  | null;

interface Wahl {
  personId: number | null;
  jahr: number | null;
  fallId: number | null;
}

/** Fall-Id nur, wenn die Adresse wirklich hierher zeigt (?seite=steuern&reiter=steuermappe&id=…). */
function sprungId(): number | null {
  const adresse = new URLSearchParams(window.location.search);
  return adresse.get('seite') === 'steuern' && adresse.get('reiter') === 'steuermappe' ? idAusAdresse() : null;
}

export function Steuermappe() {
  const [start] = useState(sprungId);
  const [wahl, setWahl] = useState<Wahl>({ personId: null, jahr: null, fallId: start });
  const { daten, fehler } = useLaden('steuermappe_ansicht', wahl);
  const [panel, setPanel] = useState<Panel>(start !== null ? { art: 'fall', id: start } : null);

  const schliessen = useCallback(() => {
    const zurueck = panel;
    setPanel(null);
    requestAnimationFrame(() => {
      const ziel =
        zurueck?.art === 'fall'
          ? `[data-fall-zeile="${zurueck.id}"]`
          : zurueck?.art === 'summe'
            ? `[data-summe-zeile="${zurueck.summe.art}"]`
            : null;
      if (ziel) document.querySelector<HTMLElement>(ziel)?.focus();
    });
  }, [panel]);

  if (!daten) {
    return fehler ? (
      <div className="hinweis hinweis--fehler" role="alert">
        {fehler}
      </div>
    ) : null;
  }

  const waehlen = (personId: number, jahr: number) => {
    setPanel(null);
    setWahl({ personId, jahr, fallId: null });
  };

  return (
    <>
      <div className="sm-leiste">
        <div className="sm-schalter" role="group" aria-label="Person">
          <span className="sm-schalter__name" aria-hidden="true">
            Person
          </span>
          {daten.personen.map((p) => (
            <button
              key={p.id}
              type="button"
              className="knopf knopf--klein"
              aria-pressed={p.id === daten.person_id}
              onClick={() => waehlen(p.id, daten.jahr)}
            >
              {p.name}
            </button>
          ))}
        </div>
        <div className="sm-schalter" role="group" aria-label="Jahr">
          <span className="sm-schalter__name" aria-hidden="true">
            Jahr
          </span>
          {daten.jahre.map((j) => (
            <button
              key={j}
              type="button"
              className="knopf knopf--klein"
              aria-pressed={j === daten.jahr}
              onClick={() => waehlen(daten.person_id, j)}
            >
              {j}
            </button>
          ))}
        </div>
        {!daten.nur_lesen && (
          <button
            type="button"
            className="knopf sm-leiste__rechts"
            onClick={() => setPanel({ art: 'neu', eingabe: daten.neu })}
          >
            + Fall anlegen
          </button>
        )}
      </div>
      <p className="sm-hinweis">{daten.hinweis}</p>

      <section className="kennzahlen sm-zaehler" aria-label={daten.titel}>
        {daten.zaehler.map((z) => (
          <div key={z.schluessel} className="karte kennzahl">
            <span className="kennzahl__titel">{z.titel}</span>
            <span className="kennzahl__wert zahl" data-kennzahl={z.schluessel}>
              {z.wert}
            </span>
            <span className={z.ton === 'achtung' ? 'pille pille--achtung' : 'sm-zaehler__unter'}>{z.unter}</span>
          </div>
        ))}
      </section>

      <div className="spalten">
        <div className="spalten__breit">
          <Summen daten={daten} gewaehlt={panel?.art === 'summe' ? panel.summe.art : null} onWahl={(summe) => setPanel({ art: 'summe', summe })} />
          <Pruefliste daten={daten} onFall={(id) => setPanel({ art: 'fall', id })} onVorlage={(eingabe) => setPanel({ art: 'neu', eingabe })} />
          <Faelle daten={daten} gewaehlt={panel?.art === 'fall' ? panel.id : null} onFall={(id) => setPanel({ art: 'fall', id })} />
          <Vorschlaege daten={daten} onFall={(id) => setPanel({ art: 'fall', id })} />
        </div>

        {panel?.art === 'fall' && (
          <FallPanel key={panel.id} id={panel.id} personen={daten.personen} arten={daten.arten} onSchliessen={schliessen} />
        )}
        {panel?.art === 'summe' && <SummePanel key={panel.summe.art} summe={panel.summe} onSchliessen={schliessen} />}
        {panel?.art === 'neu' && (
          <Seitenpanel titel="Fall anlegen" onSchliessen={schliessen}>
            <FallFormular
              start={panel.eingabe}
              personen={daten.personen}
              arten={daten.arten}
              onFertig={(id) => (id > 0 ? setPanel({ art: 'fall', id }) : setPanel(null))}
              onAbbrechen={schliessen}
            />
          </Seitenpanel>
        )}
      </div>
    </>
  );
}

function Summen({
  daten,
  gewaehlt,
  onWahl,
}: {
  daten: SteuermappeAnsicht;
  gewaehlt: string | null;
  onWahl: (s: MappeSumme) => void;
}) {
  return (
    <section className="karte" aria-label="Summen je Stelle in der Steuererklärung">
      <div className="karte__kopf">
        <h2 className="karte__titel">Summen für WISO</h2>
      </div>
      {daten.summen.length === 0 && <p className="karte__leer">{daten.leer}</p>}
      {daten.summen.map((s) => (
        <button
          key={s.art}
          type="button"
          className="sm-zeile"
          data-summe-zeile={s.art}
          aria-expanded={s.art === gewaehlt}
          onClick={() => onWahl(s)}
        >
          <span className="sm-zeile__text">
            <span className="sm-zeile__name">{s.kennzahl.titel}</span>
            <span className="sm-zeile__unter">
              {s.formular} · {s.anzahl}
            </span>
          </span>
          <span className="sm-zeile__rechts">
            <span className="zahl sm-zeile__betrag" data-kennzahl={s.kennzahl.schluessel}>
              {s.kennzahl.betrag.text}
            </span>
            {s.vorlaeufig && <span className="pille pille--neutral">{s.vorlaeufig}</span>}
          </span>
        </button>
      ))}
    </section>
  );
}

function Pruefliste({
  daten,
  onFall,
  onVorlage,
}: {
  daten: SteuermappeAnsicht;
  onFall: (id: number) => void;
  onVorlage: (e: FallEingabe) => void;
}) {
  const aktion = useAktion();
  return (
    <section className="karte" aria-label="Prüfliste">
      <div className="karte__kopf">
        <h2 className="karte__titel">Prüfliste</h2>
      </div>
      {daten.pruefliste.length === 0 && <p className="karte__leer">Nichts offen. Alle Fälle haben Betrag, Datum und Beleg.</p>}
      {daten.pruefliste.map((p) => (
        <div key={p.schluessel} className="sm-pruef" data-pruefpunkt={p.schluessel}>
          <span className={`pille pille--${p.ton}`}>{p.ton === 'achtung' ? 'fehlt' : 'Hinweis'}</span>
          <div className="sm-pruef__inhalt">
            <span>{p.text}</span>
            <div className="sm-pruef__knoepfe">
              {p.fall_id !== null && (
                <button type="button" className="knopf knopf--klein" onClick={() => onFall(p.fall_id ?? 0)}>
                  Fall ansehen →
                </button>
              )}
              {!daten.nur_lesen && p.vorlage && (
                <button type="button" className="knopf knopf--klein" onClick={() => p.vorlage && onVorlage(p.vorlage)}>
                  Fall anlegen
                </button>
              )}
              {!daten.nur_lesen && p.nicht_steuerlich && (
                <button
                  type="button"
                  className="knopf knopf--klein"
                  onClick={() =>
                    void aktion.ausfuehren(() =>
                      aufrufen('steuermappe_nicht_steuerlich', { schluessel: p.nicht_steuerlich ?? '' }),
                    )
                  }
                >
                  Nicht steuerlich
                </button>
              )}
            </div>
          </div>
        </div>
      ))}
      {aktion.fehler && (
        <div className="karte__inhalt">
          <div className="hinweis hinweis--fehler" role="alert">
            {aktion.fehler}
          </div>
        </div>
      )}
    </section>
  );
}

function Faelle({
  daten,
  gewaehlt,
  onFall,
}: {
  daten: SteuermappeAnsicht;
  gewaehlt: number | null;
  onFall: (id: number) => void;
}) {
  return (
    <section className="karte" aria-label="Fälle">
      <div className="karte__kopf">
        <h2 className="karte__titel">{daten.titel}</h2>
      </div>
      {daten.faelle.length === 0 && <p className="karte__leer">{daten.leer}</p>}
      {daten.faelle.map((f) => (
        <button
          key={f.id}
          type="button"
          className="sm-zeile"
          data-fall-zeile={f.id}
          aria-expanded={f.id === gewaehlt}
          onClick={() => onFall(f.id)}
        >
          <span className="sm-zeile__text">
            <span className="sm-zeile__name">{f.titel}</span>
            <span className="sm-zeile__unter">{f.unter}</span>
          </span>
          <span className="sm-zeile__rechts">
            <span className={`zahl sm-zeile__betrag${f.betrag ? '' : ' sm-zeile__betrag--fehlt'}`}>{f.betrag_text}</span>
            <span className={`pille pille--${f.status.ton}`}>{f.status.text}</span>
          </span>
        </button>
      ))}
    </section>
  );
}

function Vorschlaege({ daten, onFall }: { daten: SteuermappeAnsicht; onFall: (id: number) => void }) {
  const aktion = useAktion();
  if (daten.vorschlaege.length === 0) return null;
  return (
    <section className="karte" aria-label="Vielleicht steuerlich?">
      <div className="karte__kopf">
        <h2 className="karte__titel">Vielleicht steuerlich?</h2>
      </div>
      {daten.vorschlaege.map((v) => (
        <div key={v.schluessel} className="sm-zeile" data-vorschlag={v.schluessel}>
          <span className="sm-zeile__text">
            <span className="sm-zeile__name">{v.titel}</span>
            <span className="sm-zeile__unter">{v.unter}</span>
            <span className="sm-zeile__unter">{v.art}</span>
          </span>
          <span className="sm-zeile__rechts">
            <span className="zahl sm-zeile__betrag">{v.betrag.text}</span>
          </span>
          {!daten.nur_lesen && (
            <span className="sm-zeile__knoepfe">
              <button
                type="button"
                className="knopf knopf--klein"
                disabled={aktion.laeuft}
                onClick={() => {
                  let neu = 0;
                  void aktion
                    .ausfuehren(async () => {
                      neu = await aufrufen('steuermappe_uebernehmen', {
                        umsatzId: v.umsatz_id,
                        teilId: v.teil_id,
                        personId: daten.person_id,
                      });
                    })
                    .then((ok) => ok && neu > 0 && onFall(neu));
                }}
              >
                Übernehmen
              </button>
              <button
                type="button"
                className="knopf knopf--klein"
                disabled={aktion.laeuft}
                onClick={() => void aktion.ausfuehren(() => aufrufen('steuermappe_nicht_steuerlich', { schluessel: v.schluessel }))}
              >
                Nicht steuerlich
              </button>
            </span>
          )}
        </div>
      ))}
      <p className="sm-karte-fuss">
        Buchungen mit passender Kategorie, die noch nirgends steuerlich zählen. Nichts wird ohne Klick übernommen.
      </p>
      {aktion.fehler && (
        <div className="karte__inhalt">
          <div className="hinweis hinweis--fehler" role="alert">
            {aktion.fehler}
          </div>
        </div>
      )}
    </section>
  );
}
