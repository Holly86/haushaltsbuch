// Reiter „Energie“: Zähler mit Tarif, Ablesungen von Hand oder per Foto (U2) und Hochrechnung bis zur Abrechnung.
// Die Hochrechnung (Kennzahl mit Rechenweg und Annahmen) kommt fertig aus kern::energie.
import { useEffect, useId, useState, type FormEvent, type ReactNode } from 'react';
import { aufrufen } from '../api';
import { useAnsicht } from '../ansicht';
import { Abschnitt } from '../teile/Abschnitt';
import { Dialog } from '../teile/Dialog';
import { Hilfe } from '../teile/Hilfe';
import { Kennzahl as KennzahlKachel } from '../teile/Kennzahl';
import { Rechenweg } from '../teile/Rechenweg';
import { Seitenpanel } from '../teile/Seitenpanel';
import type { BesitzWahl, TarifEingabe, ZaehlerEingabe, ZaehlerKarte } from '../vertrag/besitz';
import { useAktion } from './aktion';
import { FotoAblesen, FotoBeleg } from './EnergieFoto';
import { FussSpeichern } from './Fuss';
import { DatumFeld } from '../teile/DatumFeld';
import { melden } from '../teile/Meldungen';
import { Hinweis } from '../teile/Hinweis';

type Panel =
  | { art: 'zaehler'; eingabe: ZaehlerEingabe }
  | { art: 'tarif'; eingabe: TarifEingabe; name: string }
  // U2: „Foto ablesen“ beim Zähler und das Foto einer Ablesung
  | { art: 'foto'; zaehlerId: number }
  | { art: 'bild'; dokumentId: number; titel: string }
  | { art: 'rechenweg'; zaehlerId: number }
  | null;

const NEUER_ZAEHLER: ZaehlerEingabe = {
  id: null,
  art: 'strom',
  name: '',
  nummer: '',
  einheit: '',
  anbieter: '',
  abrechnung_von: '',
  abrechnung_bis: '',
};

function Feld({ titel, children }: { titel: string; children: (id: string) => ReactNode }) {
  const id = useId();
  return (
    <div className="feld">
      <label htmlFor={id}>{titel}</label>
      {children(id)}
    </div>
  );
}

export function Energie({ startId }: { startId: number | null }) {
  const { daten, fehler } = useAnsicht('energie_ansicht');
  const [panel, setPanel] = useState<Panel>(null);
  const formId = useId();
  const schliessen = () => setPanel(null);

  // Sprung auf einen Zähler (?id=…): dorthin scrollen.
  useEffect(() => {
    if (daten && startId !== null) {
      document.querySelector<HTMLElement>(`[data-zaehler="${startId}"]`)?.scrollIntoView({ block: 'start' });
    }
  }, [daten, startId]);

  return (
    <>
      {fehler && (
        <div className="hinweis hinweis--fehler" role="alert">
          {fehler}
        </div>
      )}
      {daten && (
        <>
          {!daten.nur_lesen && (
            <div className="bz-leiste">
              <span className="karte__hinweis">
                Zähler anklicken klappt ihn auf.{' '}
                <Hilfe titel="Hinweis in „Zu erledigen“">{daten.grenze}</Hilfe>
              </span>
              <button
                type="button"
                className="knopf knopf--haupt bz-leiste__rechts"
                onClick={() => setPanel({ art: 'zaehler', eingabe: NEUER_ZAEHLER })}
              >
                + Zähler anlegen
              </button>
            </div>
          )}
          <div className="spalten">
            <div className="spalten__breit bz-zaehlerliste">
              {daten.zaehler.length === 0 && (
                <section className="karte">
                  <p className="karte__leer">{daten.leer}</p>
                </section>
              )}
              {daten.zaehler.map((z, nummer) => (
                <Zaehler
                  key={z.id}
                  z={z}
                  offen={startId !== null ? startId === z.id : nummer === 0}
                  onRechenweg={() => setPanel({ art: 'rechenweg', zaehlerId: z.id })}
                  nurLesen={daten.nur_lesen}
                  onAendern={() => setPanel({ art: 'zaehler', eingabe: z.eingabe })}
                  onTarif={() => setPanel({ art: 'tarif', eingabe: z.tarif_eingabe, name: z.titel })}
                  onFoto={() => setPanel({ art: 'foto', zaehlerId: z.id })}
                  onBild={(dokumentId, datum) =>
                    setPanel({ art: 'bild', dokumentId, titel: `Foto der Ablesung vom ${datum}` })
                  }
                />
              ))}
            </div>
            {panel?.art === 'zaehler' && (
              <Seitenpanel
                titel={panel.eingabe.id === null ? 'Zähler anlegen' : 'Zähler ändern'}
                onSchliessen={schliessen}
                fuss={<FussSpeichern formId={formId} onAbbrechen={schliessen} />}
              >
                <ZaehlerFormular
                  start={panel.eingabe}
                  arten={daten.arten}
                  formId={formId}
                  onFertig={() => {
                    schliessen();
                    melden(panel.eingabe.id === null ? 'Zähler angelegt.' : 'Zähler gespeichert.');
                  }}
                />
              </Seitenpanel>
            )}
            {panel?.art === 'tarif' && (
              <Seitenpanel
                titel={`Tarif · ${panel.name}`}
                onSchliessen={schliessen}
                fuss={<FussSpeichern formId={formId} onAbbrechen={schliessen} />}
              >
                <TarifFormular
                  start={panel.eingabe}
                  formId={formId}
                  onFertig={() => {
                    schliessen();
                    melden(`Tarif für „${panel.name}“ gespeichert.`);
                  }}
                />
              </Seitenpanel>
            )}
            {panel?.art === 'rechenweg' &&
              (() => {
                const z = daten.zaehler.find((x) => x.id === panel.zaehlerId);
                const h = z?.hochrechnung;
                return (
                  z &&
                  h && (
                    <Dialog titel={h.titel} untertitel={z.titel} onSchliessen={schliessen} merkmale={{ 'data-seitenpanel': '' }}>
                      <div className="seitenpanel__gross">
                        <span className="kennzahl__titel">{h.untertitel ?? 'Ergebnis'}</span>
                        <span className="kennzahl__wert zahl" data-kennzahl={h.schluessel}>
                          {h.betrag.text}
                        </span>
                      </div>
                      <h3 className="abschnitt-titel">Wie gerechnet?</h3>
                      <Rechenweg zeilen={h.rechenweg} ergebnisTitel={h.titel} ergebnis={h.betrag} schluessel={h.schluessel} />
                      <ul className="bz-annahmen" aria-label="Annahmen">
                        {z.annahmen.map((a) => (
                          <li key={a}>{a}</li>
                        ))}
                      </ul>
                    </Dialog>
                  )
                );
              })()}
            {panel?.art === 'foto' &&
              (() => {
                const z = daten.zaehler.find((x) => x.id === panel.zaehlerId);
                return (
                  z && (
                    <Seitenpanel titel={`Foto ablesen · ${z.titel}`} onSchliessen={() => setPanel(null)}>
                      <FotoAblesen
                        z={z}
                        onFotoAnsehen={(dokumentId) => {
                          const a = z.ablesungen.find((x) => x.foto === dokumentId);
                          setPanel({
                            art: 'bild',
                            dokumentId,
                            titel: a ? `Foto der Ablesung vom ${a.datum}` : 'Foto des Zählers',
                          });
                        }}
                      />
                    </Seitenpanel>
                  )
                );
              })()}
            {panel?.art === 'bild' && (
              <Seitenpanel titel={panel.titel} onSchliessen={() => setPanel(null)}>
                <FotoBeleg key={panel.dokumentId} dokumentId={panel.dokumentId} />
              </Seitenpanel>
            )}
          </div>
        </>
      )}
    </>
  );
}

function Zaehler({
  z,
  offen,
  onRechenweg,
  nurLesen,
  onAendern,
  onTarif,
  onFoto,
  onBild,
}: {
  z: ZaehlerKarte;
  offen: boolean;
  onRechenweg: () => void;
  nurLesen: boolean;
  onAendern: () => void;
  onTarif: () => void;
  onFoto: () => void;
  onBild: (dokumentId: number, datum: string) => void;
}) {
  const aktion = useAktion();
  const [datum, setDatum] = useState('');
  const [stand, setStand] = useState('');

  const erfassen = async (ereignis: FormEvent) => {
    ereignis.preventDefault();
    const ok = await aktion.ausfuehren(() => aufrufen('energie_ablesung_erfassen', { zaehlerId: z.id, datum, stand }));
    if (ok) {
      setDatum('');
      setStand('');
    }
  };

  return (
    <Abschnitt
      titel={z.titel}
      offen={offen}
      merken={`energie.zaehler.${z.id}`}
      status={z.bewertung && <span className={`pille pille--${z.bewertung.ton}`}>{z.bewertung.text}</span>}
      kurz={z.hochrechnung?.untertitel ?? z.unter}
      rechts={
        z.hochrechnung ? (
          <>
            {z.hochrechnung.titel}{' '}
            <span className="zahl" data-kennzahl={z.hochrechnung.schluessel}>
              {z.hochrechnung.betrag.text}
            </span>
          </>
        ) : undefined
      }
      aktionen={
        !nurLesen && (
          <>
            <button type="button" className="knopf knopf--klein" onClick={onFoto}>
              Foto ablesen
            </button>
            <button type="button" className="knopf knopf--klein" onClick={onTarif}>
              Tarif eintragen
            </button>
            <button type="button" className="knopf knopf--klein" onClick={onAendern}>
              Zähler ändern
            </button>
          </>
        )
      }
      merkmale={{ 'aria-label': z.titel, 'data-zaehler': String(z.id) }}
    >
      <div className="bz-zaehler">
        <div className="bz-zaehler__teil">
          <p className="klein leise">{z.tarif}</p>
          <p className="klein leise" style={{ marginBottom: 12 }}>
            {z.zeitraum}
          </p>
          <p className="klein leise">{z.unter}</p>
          {z.hochrechnung ? (
            <>
              <KennzahlKachel
                titel={z.hochrechnung.titel}
                wert={z.hochrechnung.betrag}
                schluessel={z.hochrechnung.schluessel}
                untertitel={z.hochrechnung.untertitel}
                marke={z.bewertung && <span className={`pille pille--${z.bewertung.ton}`}>{z.bewertung.text}</span>}
                onRechenweg={onRechenweg}
              />
              <ul className="bz-annahmen" aria-label="Annahmen">
                {z.annahmen.map((a) => (
                  <li key={a}>{a}</li>
                ))}
              </ul>
            </>
          ) : (
            <Hinweis>{z.hinweis}</Hinweis>
          )}
        </div>
        <div className="bz-zaehler__teil">
          {z.verbrauch.map((v) => (
            <div key={v.name} className="angabe angabe--erste" style={{ padding: '4px 0' }}>
              <span className="angabe__name">{v.name}</span>
              <span className="angabe__wert zahl">{v.wert}</span>
            </div>
          ))}
          <h3 className="abschnitt-titel" style={{ paddingLeft: 0, paddingRight: 0 }}>
            Ablesungen
          </h3>
          {z.ablesungen.length === 0 && <p className="klein leise">Noch keine Ablesung.</p>}
          {z.ablesungen.map((a) => (
            <div key={a.id} className="bz-ablesung">
              <span className="zahl">{a.datum}</span>
              <span>
                <span className="zahl fett">{a.stand}</span>
                <span className="bz-ablesung__verbrauch"> · {a.verbrauch}</span>
              </span>
              <span className="ef-ablesung-knoepfe">
                {a.foto !== null && (
                  <button
                    type="button"
                    className="knopf knopf--klein"
                    aria-label={`Foto der Ablesung vom ${a.datum} ansehen`}
                    onClick={() => onBild(a.foto!, a.datum)}
                  >
                    Foto
                  </button>
                )}
                {!nurLesen && (
                  <button
                    type="button"
                    className="knopf knopf--symbol"
                    aria-label={`Ablesung vom ${a.datum} entfernen`}
                    title="Entfernen"
                    onClick={() => void aktion.ausfuehren(() => aufrufen('energie_ablesung_entfernen', { id: a.id }))}
                  >
                    ×
                  </button>
                )}
              </span>
            </div>
          ))}
          {!nurLesen && (
            <form className="bz-ablesen" onSubmit={(e) => void erfassen(e)} aria-label={`Ablesung ${z.titel} erfassen`}>
              <Feld titel="Tag">
                {(id) => (
                  <DatumFeld id={id} wert={datum} onWert={setDatum} />
                )}
              </Feld>
              <Feld titel={`Stand in ${z.einheit}`}>
                {(id) => (
                  <input
                    id={id}
                    className="eingabe"
                    inputMode="decimal"
                    value={stand}
                    onChange={(e) => setStand(e.target.value)}
                  />
                )}
              </Feld>
              <button type="submit" className="knopf knopf--dunkel" disabled={aktion.laeuft}>
                Ablesung erfassen
              </button>
            </form>
          )}
          {aktion.fehler && (
            <div className="hinweis hinweis--fehler" role="alert" style={{ marginTop: 8 }}>
              {aktion.fehler}
            </div>
          )}
        </div>
      </div>
    </Abschnitt>
  );
}

function ZaehlerFormular({
  start,
  arten,
  formId,
  onFertig,
}: {
  start: ZaehlerEingabe;
  arten: BesitzWahl[];
  formId: string;
  onFertig: () => void;
}) {
  const [e, setE] = useState(start);
  const aktion = useAktion();
  const setze = (teil: Partial<ZaehlerEingabe>) => setE((alt) => ({ ...alt, ...teil }));
  const speichern = async (ereignis: FormEvent) => {
    ereignis.preventDefault();
    if (await aktion.ausfuehren(() => aufrufen('energie_zaehler_speichern', { eingabe: e }))) onFertig();
  };
  return (
    <form id={formId} className="bz-formular" onSubmit={(x) => void speichern(x)}>
      <Feld titel="Art">
        {(id) => (
          <select id={id} className="auswahl" value={e.art} onChange={(x) => setze({ art: x.target.value, einheit: '' })}>
            {arten.map((a) => (
              <option key={a.wert} value={a.wert}>
                {a.text}
              </option>
            ))}
          </select>
        )}
      </Feld>
      <Feld titel="Name">
        {(id) => <input id={id} className="eingabe" value={e.name} placeholder="z. B. Strom Wohnung" onChange={(x) => setze({ name: x.target.value })} />}
      </Feld>
      <div className="bz-formular__zeile">
        <Feld titel="Zählernummer">
          {(id) => <input id={id} className="eingabe" value={e.nummer} onChange={(x) => setze({ nummer: x.target.value })} />}
        </Feld>
        <Feld titel="Anbieter">
          {(id) => <input id={id} className="eingabe" value={e.anbieter} onChange={(x) => setze({ anbieter: x.target.value })} />}
        </Feld>
      </div>
      <div className="bz-formular__zeile">
        <Feld titel="Abrechnung von">
          {(id) => (
            <DatumFeld id={id} wert={e.abrechnung_von} onWert={(abrechnung_von) => setze({ abrechnung_von })} />
          )}
        </Feld>
        <Feld titel="Abrechnung bis">
          {(id) => (
            <DatumFeld id={id} wert={e.abrechnung_bis} onWert={(abrechnung_bis) => setze({ abrechnung_bis })} />
          )}
        </Feld>
      </div>
      {aktion.fehler && (
        <div className="hinweis hinweis--fehler" role="alert">
          {aktion.fehler}
        </div>
      )}
    </form>
  );
}

function TarifFormular({ start, formId, onFertig }: { start: TarifEingabe; formId: string; onFertig: () => void }) {
  const [e, setE] = useState(start);
  const aktion = useAktion();
  const setze = (teil: Partial<TarifEingabe>) => setE((alt) => ({ ...alt, ...teil }));
  const speichern = async (ereignis: FormEvent) => {
    ereignis.preventDefault();
    if (await aktion.ausfuehren(() => aufrufen('energie_tarif_speichern', { eingabe: e }))) onFertig();
  };
  return (
    <form id={formId} className="bz-formular" onSubmit={(x) => void speichern(x)}>
      <p className="klein leise">
        Ein neuer Tarif gilt ab dem eingetragenen Tag; der alte bleibt für die Zeit davor. Gleicher Tag = Tarif wird ersetzt.
      </p>
      <Feld titel="Gültig ab">
        {(id) => <DatumFeld id={id} wert={e.gueltig_ab} onWert={(gueltig_ab) => setze({ gueltig_ab })} />}
      </Feld>
      <Feld titel="Arbeitspreis in Cent je Einheit">
        {(id) => <input id={id} className="eingabe" inputMode="decimal" placeholder="z. B. 32,45" value={e.arbeitspreis} onChange={(x) => setze({ arbeitspreis: x.target.value })} />}
      </Feld>
      <div className="bz-formular__zeile">
        <Feld titel="Grundpreis in €">
          {(id) => <input id={id} className="eingabe" inputMode="decimal" value={e.grundpreis} onChange={(x) => setze({ grundpreis: x.target.value })} />}
        </Feld>
        <Feld titel="Grundpreis je">
          {(id) => (
            <select id={id} className="auswahl" value={e.grundpreis_je} onChange={(x) => setze({ grundpreis_je: x.target.value })}>
              <option value="monat">Monat</option>
              <option value="jahr">Jahr</option>
            </select>
          )}
        </Feld>
      </div>
      <Feld titel="Abschlag im Monat in €">
        {(id) => <input id={id} className="eingabe" inputMode="decimal" value={e.abschlag} onChange={(x) => setze({ abschlag: x.target.value })} />}
      </Feld>
      {aktion.fehler && (
        <div className="hinweis hinweis--fehler" role="alert">
          {aktion.fehler}
        </div>
      )}
    </form>
  );
}
