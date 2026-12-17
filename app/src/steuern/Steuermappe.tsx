// S1 · Steuermappe (docs/PLAN-SCHRITT-3.md). Nur dieses Arbeitspaket ändert diese Datei.
// Reiter Steuern › Steuermappe: je Person und Jahr; ?id=… springt zu einem Fall.
// Alle Texte, Beträge und Summen kommen fertig aus dem Kern (kern::steuermappe::ansicht).
import { useCallback, useEffect, useId, useState } from 'react';
import { aufrufen } from '../api';
import { useLaden } from '../buchungen/laden';
import { useAktion } from '../besitz/aktion';
import { idAusAdresse } from '../springen';
import '../steuermappe/steuermappe.css';
import { FallFormular } from '../steuermappe/FallFormular';
import { FallPanel } from '../steuermappe/FallPanel';
import { SummePanel } from '../steuermappe/SummePanel';
import { FussSpeichern } from '../besitz/Fuss';
import { Abschnitt } from '../teile/Abschnitt';
import { Hilfe } from '../teile/Hilfe';
import { ImKopf, kontextJahr, kontextPersonId, kontextSetzen } from '../teile/ImKopf';
import { Kennzahl } from '../teile/Kennzahl';
import { Seitenpanel } from '../teile/Seitenpanel';
import type { FallEingabe, MappeSumme, SteuermappeAnsicht } from '../vertrag/steuermappe';
import { melden } from '../teile/Meldungen';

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
  // Person und Jahr wie zuletzt in dieser Sitzung gewählt (Buchungen, Betriebe, Übergabe, Belege).
  const [wahl, setWahl] = useState<Wahl>(() => ({ personId: kontextPersonId(), jahr: kontextJahr(), fallId: start }));
  // Warten und Ladefehler (mit „Erneut laden“) zeigt der Seitenbereich.
  const { daten } = useLaden('steuermappe_ansicht', wahl, true);

  // Eine gemerkte Person oder ein Jahr, das die Steuermappe nicht kennt, gilt hier nicht.
  useEffect(() => {
    if (!daten) return;
    const personFremd = wahl.personId !== null && !daten.personen.some((p) => p.id === wahl.personId);
    const jahrFremd = wahl.jahr !== null && !daten.jahre.includes(wahl.jahr);
    if (personFremd || jahrFremd) {
      setWahl((alt) => ({ ...alt, personId: personFremd ? null : alt.personId, jahr: jahrFremd ? null : alt.jahr }));
    }
  }, [daten, wahl.personId, wahl.jahr]);
  const [panel, setPanel] = useState<Panel>(start !== null ? { art: 'fall', id: start } : null);
  const formId = useId();
  const personId = useId();
  const jahrId = useId();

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

  if (!daten) return null;

  const waehlen = (personId: number, jahr: number) => {
    kontextSetzen('person', `person:${personId}`);
    kontextSetzen('jahr', String(jahr));
    setPanel(null);
    setWahl({ personId, jahr, fallId: null });
  };

  return (
    <>
      <ImKopf>
        {/* Schritt 10 · A: Bei nur einer Person gibt es nichts zu wählen. */}
        <label htmlFor={personId} hidden={daten.personen.length === 1}>
          <span className="v5-kopftext">Person</span>
          <select
            id={personId}
            className="auswahl"
            value={daten.person_id}
            onChange={(x) => waehlen(Number(x.target.value), daten.jahr)}
          >
            {daten.personen.map((p) => (
              <option key={p.id} value={p.id}>
                {p.name}
              </option>
            ))}
          </select>
        </label>
        <label htmlFor={jahrId}>
          <span className="v5-kopftext">Jahr</span>
          <select
            id={jahrId}
            className="auswahl"
            value={daten.jahr}
            onChange={(x) => waehlen(daten.person_id, Number(x.target.value))}
          >
            {daten.jahre.map((j) => (
              <option key={j} value={j}>
                {j}
              </option>
            ))}
          </select>
        </label>
      </ImKopf>

      <div className="sm-oben">
        <section className="kennzahlen sm-zaehler" aria-label={daten.titel}>
          {daten.zaehler.map((z) => (
            <Kennzahl
              key={z.schluessel}
              titel={z.titel}
              wert={z.wert}
              schluessel={z.schluessel}
              untertitel={z.ton === 'achtung' ? <span className="pille pille--achtung">{z.unter}</span> : z.unter}
            />
          ))}
        </section>
        <div className="sm-leiste">
          <span className="karte__hinweis">
            {daten.titel} <Hilfe titel="Was die Steuermappe tut">{daten.hinweis}</Hilfe>
          </span>
          {!daten.nur_lesen && (
            <button
              type="button"
              className="knopf knopf--haupt"
              onClick={() => setPanel({ art: 'neu', eingabe: daten.neu })}
            >
              + Fall anlegen
            </button>
          )}
        </div>
      </div>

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
          <Seitenpanel titel="Fall anlegen" onSchliessen={schliessen} fuss={<FussSpeichern formId={formId} onAbbrechen={schliessen} />}>
            <FallFormular
              start={panel.eingabe}
              personen={daten.personen}
              arten={daten.arten}
              formId={formId}
              onFertig={(id) => {
                // Schließen und melden; „Ansehen →“ öffnet den neuen Fall.
                schliessen();
                melden(
                  'Fall angelegt.',
                  'gut',
                  id > 0 ? { text: 'Ansehen →', tun: () => setPanel({ art: 'fall', id }) } : undefined,
                );
              }}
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
    <Abschnitt
      titel="Summen für WISO"
      offen
      merken="steuermappe.summen"
      kurz="Zeile anklicken zeigt die Einzelposten"
      status={daten.summen.some((x) => x.vorlaeufig) ? <span className="pille pille--neutral">vorläufig</span> : undefined}
      rechts={daten.summen.length === 1 ? '1 Stelle' : `${daten.summen.length} Stellen`}
      merkmale={{ 'aria-label': 'Summen je Stelle in der Steuererklärung' }}
    >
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
    </Abschnitt>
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
  const fehlt = daten.pruefliste.filter((p) => p.ton === 'achtung').length;
  return (
    <Abschnitt
      titel="Prüfliste"
      offen
      merken="steuermappe.pruefliste"
      status={
        fehlt > 0 ? (
          <span className="pille pille--achtung">{fehlt} fehlt</span>
        ) : daten.pruefliste.length === 0 ? (
          <span className="pille pille--gut">nichts offen</span>
        ) : undefined
      }
      rechts={daten.pruefliste.length === 1 ? '1 Punkt' : `${daten.pruefliste.length} Punkte`}
      merkmale={{ 'aria-label': 'Prüfliste' }}
    >
      {daten.pruefliste.length === 0 && <p className="karte__leer">Nichts offen. Alle Fälle haben Betrag, Datum und Beleg.</p>}
      {daten.pruefliste.map((p) => (
        <div key={p.schluessel} className="sm-pruef" data-pruefpunkt={p.schluessel}>
          <span className={`pille pille--${p.ton}`}>{p.ton === 'achtung' ? 'fehlt' : 'Hinweis'}</span>
          <div className="sm-pruef__inhalt">
            <span>{p.text}</span>
            <div className="sm-pruef__knoepfe">
              {p.fall_id !== null && (
                <button type="button" className="knopf knopf--klein knopf--text knopf--weiter" onClick={() => onFall(p.fall_id ?? 0)}>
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
    </Abschnitt>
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
  // Ein Fall mit Lücke („Rechnung fehlt“) steht auch zugeklappt in der Kopfzeile.
  const luecken = daten.faelle.filter((f) => f.status.ton === 'achtung');
  return (
    <Abschnitt
      titel="Fälle"
      offen
      merken="steuermappe.faelle"
      status={luecken.length > 0 ? <span className={`pille pille--${luecken[0]?.status.ton}`}>{luecken[0]?.status.text}</span> : undefined}
      kurz={daten.titel}
      rechts={daten.faelle.length === 1 ? '1 Fall' : `${daten.faelle.length} Fälle`}
      merkmale={{ 'aria-label': 'Fälle' }}
    >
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
    </Abschnitt>
  );
}

function Vorschlaege({ daten, onFall }: { daten: SteuermappeAnsicht; onFall: (id: number) => void }) {
  const aktion = useAktion();
  if (daten.vorschlaege.length === 0) return null;
  return (
    <Abschnitt
      titel="Vielleicht steuerlich?"
      merken="steuermappe.vorschlaege"
      kurz="Buchungen mit passender Kategorie, die noch nirgends steuerlich zählen"
      rechts={daten.vorschlaege.length === 1 ? '1 Buchung' : `${daten.vorschlaege.length} Buchungen`}
      merkmale={{ 'aria-label': 'Vielleicht steuerlich?' }}
    >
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
    </Abschnitt>
  );
}
