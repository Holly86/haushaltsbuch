// S2 · Übergabe an WISO (docs/PLAN-SCHRITT-3.md). Nur dieses Arbeitspaket ändert diese Datei.
// Reiter Steuern › Übergabe an WISO: Paket je Jahr, Status je Posten, Fassungen mit Prüfsumme.
// Die Seite ist zugleich die Druckfassung (Drucken über das Fenster, Druck-Regeln in betrieb.css).
// Schritt 6 (R4): oben die drei Schritte (ZIP, Steuer-Box, eintragen und abhaken), je Posten die
// Belege für die WISO-Steuer-Box; die Prüfsumme steht nur noch unter „Einzelheiten“.
import { useEffect, useId, useState } from 'react';
import { aufrufen } from '../api';
import '../betrieb/betrieb.css';
import { useAktion } from '../besitz/aktion';
import { Fehler } from '../betrieb/teile';
import { useGeladen } from '../plan/laden';
import { Abschnitt } from '../teile/Abschnitt';
import { springen } from '../springen';
import { Hilfe } from '../teile/Hilfe';
import { ImKopf, kontextJahr, kontextSetzen } from '../teile/ImKopf';
import { melden } from '../teile/Meldungen';
import { Seitenpanel } from '../teile/Seitenpanel';
import type { SteuerboxBeleg, UebergabeAbschnitt, UebergabeAnsicht, UebergabePosten, UebergabeStatus } from '../vertrag/betrieb';
import './uebergabe.css';

/** Hat dieser Teil schon Inhalt? Erst auf true setzen, wenn er fertig ist. */
export const VERFUEGBAR = true;

const TON: Record<UebergabeStatus, string> = { offen: 'neutral', in_wiso: 'info', abgeglichen: 'gut' };

/** Fehlt ein Beleg (nicht nur auf Papier), ist die Kurzzeile ein Hinweis zum Handeln. */
function belegeTon(belege: SteuerboxBeleg[]): string {
  return belege.some((b) => b.art === 'fehlt') ? 'ub-belege ub-belege--fehlt' : 'ub-belege';
}

function Drucktabelle({ titel, kopf, zeilen }: { titel: string; kopf: string[]; zeilen: string[][] }) {
  if (zeilen.length === 0) return null;
  return (
    <div className="ub-druck">
      <h3 className="bt-titel">{titel}</h3>
      <table className="ub-tabelle">
        <thead>
          <tr>
            {kopf.map((k, nummer) => (
              <th key={k} className={nummer === kopf.length - 1 ? 'rechts' : undefined}>
                {k}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {zeilen.map((z, nummer) => (
            <tr key={nummer}>
              {z.map((wert, spalte) => (
                <td key={spalte} className={spalte === z.length - 1 ? 'zahl rechts' : undefined}>
                  {wert}
                </td>
              ))}
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

/** Ein Teil der Übergabe (Privat je Person, je Betrieb) als aufklappbarer Abschnitt auf dem Bildschirm. */
function Teil({
  a,
  gewaehlt,
  onWahl,
}: {
  a: UebergabeAbschnitt;
  gewaehlt: string | null;
  onWahl: (schluessel: string) => void;
}) {
  const letzte = a.summen[a.summen.length - 1];
  return (
    <div className="ub-nicht-drucken">
      <Abschnitt
        titel={a.titel}
        merken={`uebergabe.${a.titel}`}
        status={
          <>
            <span className="bt-summe">{a.unter}</span>
            {a.hinweis_kurz && (
              <span className={`pille pille--${a.betrieb ? 'neutral' : 'achtung'}`} data-hinweis-kurz>
                {a.hinweis_kurz}
              </span>
            )}
          </>
        }
        rechts={
          letzte ? (
            <>
              {letzte.text}{' '}
              <span className="zahl" data-kennzahl={letzte.kennzahl ?? undefined}>
                {letzte.betrag.text}
              </span>
            </>
          ) : a.posten.length === 1 ? (
            '1 Posten'
          ) : (
            `${a.posten.length} Posten`
          )
        }
        merkmale={{ 'aria-label': a.titel, 'data-uebergabe-teil': '' }}
      >
        {a.hinweis && <p className="bt-klein">{a.hinweis}</p>}
        {a.posten.length > 0 && (
          <div className="schiebekasten">
            <div className="tabelle bt-tabelle ub-posten">
              <div className="tabelle__kopf" aria-hidden="true">
                <span>Posten</span>
                <span className="rechts">Betrag</span>
                <span>Belege</span>
                <span>Status</span>
              </div>
              {a.posten.map((p) => (
                <button
                  key={p.schluessel}
                  type="button"
                  className="tabellenzeile"
                  data-uebergabe-posten={p.schluessel}
                  aria-expanded={p.schluessel === gewaehlt}
                  onClick={() => onWahl(p.schluessel)}
                >
                  <span>
                    <span className="tabellenzeile__name">{p.text}</span>
                    <span className="tabellenzeile__unter">{p.unter}</span>
                  </span>
                  <span className="zahl rechts fett" data-kennzahl={p.kennzahl ?? undefined}>
                    {p.betrag.text}
                  </span>
                  <span className={belegeTon(p.belege)} data-belege={p.belege_text}>
                    {p.belege_text}
                  </span>
                  <span className={`pille pille--${TON[p.status]}`}>{p.status_text}</span>
                </button>
              ))}
              {a.summen.map((s) => (
                <div key={s.text} className="tabelle__summe">
                  <span>{s.text}</span>
                  <span className="zahl rechts" data-kennzahl={s.kennzahl ?? undefined}>
                    {s.betrag.text}
                  </span>
                  <span />
                  <span />
                </div>
              ))}
            </div>
          </div>
        )}
      </Abschnitt>
    </div>
  );
}

/** Derselbe Teil vollständig für den Druck (auf dem Bildschirm verborgen): Posten, Summen und Anhänge. */
function TeilDruck({ a }: { a: UebergabeAbschnitt }) {
  return (
    <section className="karte ub-abschnitt ub-nur-druck">
      <div className="karte__kopf">
        <h2 className="karte__titel">{a.titel}</h2>
        <span className="bt-summe">{a.unter}</span>
      </div>
      {a.hinweis && <p className="bt-klein">{a.hinweis}</p>}
      <Drucktabelle
        titel="Posten"
        kopf={['Posten', 'Stelle', 'Status', 'Betrag']}
        zeilen={[
          ...a.posten.map((p) => [p.text, p.unter, p.status_text, p.betrag.text]),
          ...a.summen.map((s) => [s.text, '', '', s.betrag.text]),
        ]}
      />
      <Drucktabelle
        titel="Einzelposten"
        kopf={['Posten', 'Datum', 'Text', 'Betrag']}
        zeilen={a.posten.flatMap((p) => p.einzel.map((e) => [p.text, e.datum, e.text, e.betrag.text]))}
      />
      <Drucktabelle
        titel="Journal"
        kopf={['Datum', 'Text', 'Art', 'Zeile', 'Zahlweg', 'Beleg', 'Betrag']}
        zeilen={a.journal.map((j) => [j.datum, j.text, j.art, j.zeile, j.zahlweg, j.beleg, j.betrag.text])}
      />
      <Drucktabelle
        titel="Anlagenverzeichnis"
        kopf={['Anlage', 'Gekauft am', 'Kosten', 'Nutzung', 'Abgang', 'Abzug im Jahr', 'Buchwert am Ende']}
        zeilen={a.anlagen.map((x) => [x.name, x.angeschafft, x.kosten.text, x.nutzung, x.abgang, x.afa.text, x.buchwert.text])}
      />
      <Drucktabelle titel="Belegindex" kopf={['Nr.', 'Datei', 'Gehört zu']} zeilen={a.belege.map((x) => [String(x.nr), x.dateiname, x.wozu])} />
      <Drucktabelle
        titel="Belege für die WISO-Steuer-Box"
        kopf={['Posten', 'Gehört zu', 'Stand']}
        zeilen={a.posten.flatMap((p) => p.belege.map((b) => [p.text, b.wozu, b.text]))}
      />
    </section>
  );
}

function PostenPanel({
  ansicht,
  abschnitt,
  posten,
  onSchliessen,
}: {
  ansicht: UebergabeAnsicht;
  abschnitt: UebergabeAbschnitt;
  posten: UebergabePosten;
  onSchliessen: () => void;
}) {
  const aktion = useAktion();
  return (
    <Seitenpanel titel={posten.text} onSchliessen={onSchliessen}>
      <div className="bt-kopfzeile">
        <span className={`pille pille--${TON[posten.status]}`}>{posten.status_text}</span>
        <span className="zahl fett">{posten.betrag.text}</span>
      </div>
      <p className="bt-klein">
        {abschnitt.titel} · {posten.unter}
      </p>
      {!ansicht.nur_lesen && (
        <div className="bt-block">
          <h3 className="bt-titel">Stand in WISO</h3>
          <div className="bt-wahl bt-wahl--panel" role="group" aria-label="Status">
            {ansicht.status_wahl.map((s) => (
              <button
                key={s.wert}
                type="button"
                className="bt-wahl__knopf"
                aria-pressed={posten.status === s.wert}
                disabled={aktion.laeuft}
                onClick={() =>
                  void aktion
                    .ausfuehren(() =>
                      aufrufen('uebergabe_status_setzen', {
                        jahr: ansicht.jahr,
                        schluessel: posten.schluessel,
                        status: s.wert as UebergabeStatus,
                      }),
                    )
                    .then((geklappt) => {
                      if (!geklappt) return;
                      onSchliessen();
                      melden(`„${posten.text}“: ${s.text}.`);
                    })
                }
              >
                {s.text}
              </button>
            ))}
          </div>
          <p className="bt-klein bt-klein--eng">
            Der Status gilt für diesen Betrag. Ändert sich der Posten später, ist er wieder offen.
          </p>
        </div>
      )}
      <Fehler text={aktion.fehler} />
      {posten.belege.length > 0 && (
        <div className="bt-block" data-steuerbox-belege>
          <h3 className="bt-titel">Belege für die WISO-Steuer-Box</h3>
          <ul className="ub-belegliste">
            {posten.belege.map((b, nummer) => (
              <li key={nummer} className={b.art === 'datei' ? undefined : `ub-belegliste--${b.art}`}>
                <span>{b.wozu}</span>
                <span className="ub-belegliste__stand">{b.text}</span>
              </li>
            ))}
          </ul>
        </div>
      )}
      <div className="bt-block">
        <h3 className="bt-titel">Einzelposten</h3>
        <ul className="rechenweg">
          {posten.einzel.map((e, nummer) => (
            <li key={nummer}>
              <span>
                {e.datum} · {e.text}
              </span>
              <span className="zahl">{e.betrag.text}</span>
            </li>
          ))}
          <li className="rechenweg__ergebnis">
            <span>{posten.text}</span>
            <span className="zahl" data-kennzahl={posten.kennzahl ?? undefined}>
              {posten.betrag.text}
            </span>
          </li>
        </ul>
      </div>
    </Seitenpanel>
  );
}

export function Uebergabe() {
  // Jahr wie zuletzt in dieser Sitzung gewählt (Steuermappe, Betriebe).
  const [jahr, setJahr] = useState<number | null>(kontextJahr);
  const [gewaehlt, setGewaehlt] = useState<string | null>(null);
  const { daten, fehler } = useGeladen(() => aufrufen('uebergabe_ansicht', { jahr }), String(jahr));

  // Ein gemerktes Jahr, das die Übergabe nicht anbietet, gilt hier nicht.
  useEffect(() => {
    if (daten && jahr !== null && !daten.jahre.some((j) => j.jahr === jahr)) setJahr(null);
  }, [daten, jahr]);
  const aktion = useAktion();
  const jahrId = useId();

  const abschnitt = daten?.abschnitte.find((a) => a.posten.some((p) => p.schluessel === gewaehlt));
  const posten = abschnitt?.posten.find((p) => p.schluessel === gewaehlt);
  const schliessen = () => {
    const zurueck = gewaehlt;
    setGewaehlt(null);
    if (zurueck) {
      requestAnimationFrame(() =>
        document.querySelector<HTMLElement>(`[data-uebergabe-posten="${CSS.escape(zurueck)}"]`)?.focus(),
      );
    }
  };

  return (
    <>
      {fehler && (
        <div className="hinweis hinweis--fehler" role="alert">
          {fehler}
        </div>
      )}
      {daten && (
        <div className="ub-seite">
          <div className="ub-druckkopf">
            <strong>
              Übergabe an WISO {daten.jahr} · {daten.haushalt}
            </strong>
            <span>
              {daten.stand} · {daten.fassung_text} · Prüfsumme {daten.pruefsumme}
            </span>
          </div>
          <ImKopf>
            <label htmlFor={jahrId}>
              <span className="v5-kopftext">Jahr</span>
              <select
                id={jahrId}
                className="auswahl"
                value={daten.jahr}
                onChange={(x) => {
                  setGewaehlt(null);
                  setJahr(Number(x.target.value));
                  kontextSetzen('jahr', x.target.value);
                }}
              >
                {daten.jahre.map((j) => (
                  <option key={j.jahr} value={j.jahr}>
                    {j.text}
                  </option>
                ))}
              </select>
            </label>
          </ImKopf>
          {daten.abschnitte.length > 0 && (
            <section className="karte ub-weiter ub-nicht-drucken" aria-label="So geht es weiter">
              <div className="ub-weiter__text">
                <h2 className="ub-weiter__titel">
                  So geht es weiter{' '}
                  <Hilfe titel="Übergabe an WISO">
                    WISO Steuer kann diese Angaben nicht direkt einlesen. Darum gehen die Belege über die Steuer-Box und die
                    Beträge von Hand. Die Anleitung im ZIP sagt, was wohin gehört. Teil aufklappen zeigt die Posten; Zeile
                    anklicken setzt den Stand in WISO.
                  </Hilfe>
                </h2>
                <ol className="ub-schritte" data-schritte>
                  {daten.schritte.map((schritt) => (
                    <li key={schritt}>{schritt}</li>
                  ))}
                </ol>
              </div>
              <div className="reihe ub-weiter__knoepfe">
                <button
                  type="button"
                  className="knopf"
                  disabled={aktion.laeuft}
                  onClick={() =>
                    void aktion.ausfuehren(async () => {
                      const text = await aufrufen('uebergabe_exportieren', { jahr: daten.jahr });
                      if (text) melden(text);
                    }, false)
                  }
                >
                  Als ZIP speichern
                </button>
                <button type="button" className="knopf" onClick={() => window.print()}>
                  Drucken
                </button>
                {!daten.nur_lesen && daten.bestaetigen_moeglich && (
                  <button
                    type="button"
                    className="knopf knopf--haupt"
                    disabled={aktion.laeuft}
                    onClick={() =>
                      void aktion.ausfuehren(async () => {
                        const nummer = await aufrufen('uebergabe_bestaetigen', { jahr: daten.jahr });
                        melden(`Jahresstand ${daten.jahr} als Fassung ${nummer} bestätigt.`);
                      })
                    }
                  >
                    {daten.bestaetigen_text}
                  </button>
                )}
              </div>
            </section>
          )}

          <section className="karte ub-stand ub-nicht-drucken" aria-label="Jahresstand">
            <div className="ub-stand__zeile">
              <span className={`pille pille--${daten.fassung_ton}`} data-fassung>
                {daten.fassung_text}
              </span>
              <strong data-stand>{daten.stand}</strong>
              <span className="bt-summe">{daten.zusammenfassung}</span>
            </div>
            {daten.steuerbox_text && (
              <div className="ub-stand__zeile">
                <span className="ub-stand__name">Belege für die WISO-Steuer-Box:</span>
                <span data-steuerbox>{daten.steuerbox_text}</span>
              </div>
            )}
            <Fehler text={aktion.fehler} />
            {daten.differenzen.length > 0 && (
              <div className="bt-block bt-block--ohne" data-differenzen>
                <h3 className="bt-titel bt-titel--ohne">Seit der letzten Fassung geändert</h3>
                <ul className="rechenweg">
                  {daten.differenzen.map((d, nummer) => (
                    <li key={nummer}>
                      <span>
                        <span className={`pille pille--${d.art === 'entfallen' ? 'achtung' : 'info'}`}>{d.art_text}</span> {d.text}
                      </span>
                      <span className="zahl">
                        {d.vorher ? d.vorher.text : '–'} → {d.jetzt ? d.jetzt.text : '–'}
                      </span>
                    </li>
                  ))}
                </ul>
              </div>
            )}
            <div className="ub-einzelheiten">
              <Abschnitt titel="Einzelheiten" flach merken="uebergabe.einzelheiten" merkmale={{ 'data-einzelheiten': '' }}>
                <p className="bt-klein bt-klein--eng">
                  Prüfsumme über den heutigen Inhalt: <span className="ub-pruefsumme">{daten.pruefsumme_kurz}</span>
                </p>
                <p className="bt-klein bt-klein--eng">{daten.export_hinweis}</p>
                {daten.fassungen.length > 0 && (
                  <ul className="bt-liste ub-fassungen">
                    {daten.fassungen.map((f) => (
                      <li key={f.nummer}>{f.text}</li>
                    ))}
                  </ul>
                )}
              </Abschnitt>
            </div>
          </section>

          <div className="spalten">
            <div className="spalten__breit">
              {daten.abschnitte.length === 0 && (
                <div className="karte karte__leer ub-leer">
                  <p>{daten.leer}</p>
                  <div className="reihe">
                    <button type="button" className="knopf knopf--klein" onClick={() => springen({ seite: 'steuern', reiter: 'steuermappe', id: null })}>
                      Steuermappe →
                    </button>
                    <button type="button" className="knopf knopf--klein" onClick={() => springen({ seite: 'steuern', reiter: 'betriebe', id: null })}>
                      Betriebe →
                    </button>
                  </div>
                </div>
              )}
              {daten.abschnitte.map((a) => (
                <Teil key={a.titel} a={a} gewaehlt={gewaehlt} onWahl={setGewaehlt} />
              ))}
              {daten.abschnitte.map((a) => (
                <TeilDruck key={`druck:${a.titel}`} a={a} />
              ))}
            </div>
            {abschnitt && posten && (
              <PostenPanel key={posten.schluessel} ansicht={daten} abschnitt={abschnitt} posten={posten} onSchliessen={schliessen} />
            )}
          </div>
        </div>
      )}
    </>
  );
}
