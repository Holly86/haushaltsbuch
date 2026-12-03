// Seitenpanel einer Rechnung (Forderung oder Verbindlichkeit): offener Rest mit Rechenweg, Zahlungen,
// passende Buchungen zum Zuordnen, erwarteter Zahlungstag, Ändern. Auch zum Neuanlegen.
import { useId, useState, type FormEvent } from 'react';
import { aufrufen } from '../api';
import { useAktion } from '../besitz/aktion';
import { FussSpeichern } from '../besitz/Fuss';
import { Seitenpanel } from '../teile/Seitenpanel';
import type { Auswahl, RechnungEingabe, RechnungZeile } from '../vertrag/betrieb';
import { BuchungsListe, Fakten, Fehler, KennzahlBlock, TextFeld, WahlFeld } from './teile';
import { melden } from '../teile/Meldungen';

export function leereRechnung(betriebId: number, richtung: 'forderung' | 'verbindlichkeit'): RechnungEingabe {
  return {
    id: null,
    betrieb_id: betriebId,
    richtung,
    partner: '',
    nummer: '',
    beschreibung: '',
    rechnungsdatum: '',
    leistungsdatum: '',
    faellig: '',
    betrag: '',
    ust_satz: 0,
    zeile: '',
    dokument_id: null,
    notiz: '',
  };
}

function RechnungFormular({
  start,
  auswahl,
  onFertig,
  onAbbrechen,
  formId,
}: {
  start: RechnungEingabe;
  auswahl: Auswahl;
  onFertig: () => void;
  onAbbrechen: () => void;
  formId?: string;
}) {
  const [e, setE] = useState<RechnungEingabe>(start);
  const aktion = useAktion();
  const setze = (teil: Partial<RechnungEingabe>) => setE((alt) => ({ ...alt, ...teil }));
  const forderung = e.richtung === 'forderung';

  const speichern = async (ereignis: FormEvent) => {
    ereignis.preventDefault();
    const ok = await aktion.ausfuehren(() => aufrufen('betrieb_rechnung_speichern', { eingabe: e }));
    if (ok) {
      melden('Rechnung gespeichert.');
      onFertig();
    }
  };

  return (
    <form id={formId} className="bt-formular" onSubmit={(x) => void speichern(x)} aria-label="Rechnung">
      <TextFeld titel={forderung ? 'Kunde' : 'Rechnung von'} wert={e.partner} onWert={(partner) => setze({ partner })} />
      <div className="bt-formular__zeile">
        <TextFeld titel="Rechnungsnummer" wert={e.nummer} onWert={(nummer) => setze({ nummer })} />
        <TextFeld titel="Betrag in € (brutto)" wert={e.betrag} onWert={(betrag) => setze({ betrag })} platzhalter="z. B. 1.190,00" zahl />
      </div>
      <TextFeld titel="Wofür" wert={e.beschreibung} onWert={(beschreibung) => setze({ beschreibung })} />
      <div className="bt-formular__zeile">
        <TextFeld
          titel="Rechnung vom"
          wert={e.rechnungsdatum}
          onWert={(rechnungsdatum) => setze({ rechnungsdatum })}
          datum
        />
        <TextFeld
          titel="Leistung am"
          wert={e.leistungsdatum}
          onWert={(leistungsdatum) => setze({ leistungsdatum })}
          datum
        />
      </div>
      <TextFeld
        titel="Fällig am"
        hinweis="leer = 14 Tage nach dem Rechnungsdatum"
        wert={e.faellig}
        onWert={(faellig) => setze({ faellig })}
        datum
      />
      <WahlFeld
        titel="Umsatzsteuer im Betrag"
        hinweis="Zählt nur bei Regelbesteuerung; als Kleinunternehmer immer ohne."
        wert={String(e.ust_satz)}
        onWert={(satz) => setze({ ust_satz: Number(satz) })}
        punkte={auswahl.ust_saetze}
      />
      {forderung ? (
        <WahlFeld titel="Zeile der Anlage EÜR" wert={e.zeile} onWert={(zeile) => setze({ zeile })} punkte={auswahl.zeilen_einnahme} />
      ) : (
        <WahlFeld
          titel="Zeile der Anlage EÜR"
          wert={e.zeile}
          onWert={(zeile) => setze({ zeile })}
          punkte={[{ wert: '', text: 'Bitte wählen …' }, ...auswahl.zeilen_ausgabe]}
        />
      )}
      <TextFeld titel="Notiz" wert={e.notiz} onWert={(notiz) => setze({ notiz })} />
      <p className="bt-klein bt-klein--eng">
        Die Rechnung allein zählt noch nicht: Erst die Zahlung kommt in die EÜR, im Jahr der Zahlung.
      </p>
      <Fehler text={aktion.fehler} />
      {!formId && (
        <div className="reihe">
          <button type="submit" className="knopf knopf--dunkel" disabled={aktion.laeuft}>
            Speichern
          </button>
          <button type="button" className="knopf" onClick={onAbbrechen}>
            Abbrechen
          </button>
        </div>
      )}
    </form>
  );
}

interface Eigenschaften {
  /** Vorhandene Rechnung; fehlt beim Neuanlegen. */
  zeile: RechnungZeile | null;
  neu: RechnungEingabe | null;
  auswahl: Auswahl;
  nurLesen: boolean;
  onSchliessen: () => void;
}

export function RechnungPanel({ zeile, neu, auswahl, nurLesen, onSchliessen }: Eigenschaften) {
  const [aendern, setAendern] = useState(false);
  const formId = useId();
  const [erwartet, setErwartet] = useState(zeile?.erwartet ?? '');
  const [bar, setBar] = useState({ tag: '', betrag: '' });
  const aktion = useAktion();

  if (!zeile) {
    if (!neu) return null;
    return (
      <Seitenpanel
        titel={neu.richtung === 'forderung' ? 'Rechnung an einen Kunden' : 'Rechnung an den Betrieb'}
        onSchliessen={onSchliessen}
        fuss={<FussSpeichern formId={formId} onAbbrechen={onSchliessen} />}
      >
        <RechnungFormular start={neu} auswahl={auswahl} formId={formId} onFertig={onSchliessen} onAbbrechen={onSchliessen} />
      </Seitenpanel>
    );
  }
  const forderung = zeile.eingabe.richtung === 'forderung';

  return (
    <Seitenpanel
      titel={zeile.titel}
      onSchliessen={onSchliessen}
      fuss={aendern ? <FussSpeichern formId={formId} onAbbrechen={() => setAendern(false)} /> : undefined}
    >
      <div className="bt-kopfzeile">
        <span className={`pille pille--${zeile.status.ton}`}>{zeile.status.text}</span>
        <span className="zahl fett">{zeile.betrag.text}</span>
      </div>
      {aendern ? (
        <RechnungFormular
          start={zeile.eingabe}
          auswahl={auswahl}
          formId={formId}
          onFertig={onSchliessen}
          onAbbrechen={() => setAendern(false)}
        />
      ) : (
        <>
          <p className="bt-klein">{zeile.unter}</p>
          <Fakten fakten={zeile.fakten} />
          <KennzahlBlock kennzahl={zeile.offen} />
          {zeile.zahlungen.length > 0 && (
            <div className="bt-block">
              <h3 className="bt-titel">{forderung ? 'Eingegangen' : 'Bezahlt'}</h3>
              <ul className="rechenweg">
                {zeile.zahlungen.map((z) => (
                  <li key={z.posten_id}>
                    <span>{z.text}</span>
                    <span className="zahl">{z.betrag.text}</span>
                  </li>
                ))}
              </ul>
            </div>
          )}
          {zeile.ist_offen && !nurLesen && (
            <>
              <div className="bt-block">
                <h3 className="bt-titel">{forderung ? 'Zahlung zuordnen' : 'Abbuchung zuordnen'}</h3>
                {zeile.kandidaten.length === 0 && (
                  <p className="bt-klein bt-klein--eng">
                    Noch keine passende Buchung (gleicher Betrag, Name oder Rechnungsnummer im Text). Kommt sie später,
                    ordnet das Programm sie von selbst zu.
                  </p>
                )}
                <BuchungsListe
                  buchungen={zeile.kandidaten}
                  knopf="Als Zahlung zuordnen"
                  gesperrt={aktion.laeuft}
                  onWahl={(b) =>
                    void aktion.ausfuehren(() =>
                      aufrufen('betrieb_rechnung_zahlung', { rechnungId: zeile.id, umsatzId: b.umsatz_id }),
                    )
                  }
                />
              </div>
              <form
                className="bt-formular bt-formular--rand"
                aria-label="Bar bezahlt"
                onSubmit={(x) => {
                  x.preventDefault();
                  void aktion.ausfuehren(() =>
                    aufrufen('betrieb_rechnung_bar', { rechnungId: zeile.id, tagText: bar.tag, betragText: bar.betrag }),
                  );
                }}
              >
                <h3 className="bt-titel bt-titel--ohne">Bar bezahlt (ohne Bankbewegung)</h3>
                <div className="bt-formular__zeile">
                  <TextFeld titel="Am" wert={bar.tag} onWert={(tag) => setBar({ ...bar, tag })} datum />
                  <TextFeld titel="Betrag in €" wert={bar.betrag} onWert={(betrag) => setBar({ ...bar, betrag })} zahl />
                </div>
                <div className="reihe">
                  <button type="submit" className="knopf knopf--klein" disabled={aktion.laeuft}>
                    Barzahlung eintragen
                  </button>
                </div>
              </form>
              {forderung && (
                <form
                  className="bt-formular bt-formular--rand"
                  aria-label="Erwarteter Zahlungstag"
                  onSubmit={(x) => {
                    x.preventDefault();
                    void aktion.ausfuehren(() => aufrufen('betrieb_rechnung_erwartet', { id: zeile.id, tagText: erwartet }));
                  }}
                >
                  <TextFeld
                    titel="Zahlung erwartet am"
                    hinweis="Nur wenn der Kunde später zahlt als fällig. Die Vorschau und die mögliche Entnahme rechnen damit. Leer = Fälligkeit."
                    wert={erwartet}
                    onWert={setErwartet}
                    datum
                  />
                  <div className="reihe">
                    <button type="submit" className="knopf knopf--klein" disabled={aktion.laeuft}>
                      Übernehmen
                    </button>
                  </div>
                </form>
              )}
            </>
          )}
          <Fehler text={aktion.fehler} />
          {!nurLesen && (
            <div className="bt-knoepfe">
              <button type="button" className="knopf knopf--dunkel" onClick={() => setAendern(true)}>
                Ändern
              </button>
              {(zeile.ist_offen || zeile.aufgegeben) && (
                <button
                  type="button"
                  className="knopf"
                  disabled={aktion.laeuft}
                  onClick={() =>
                    void aktion.ausfuehren(() =>
                      aufrufen('betrieb_rechnung_aufgeben', { id: zeile.id, aufgegeben: !zeile.aufgegeben }),
                    )
                  }
                >
                  {zeile.aufgegeben ? 'Wieder offen' : 'Damit rechne ich nicht mehr'}
                </button>
              )}
              {zeile.zahlungen.length === 0 && (
                <button
                  type="button"
                  className="knopf"
                  disabled={aktion.laeuft}
                  onClick={() =>
                    void aktion
                      .ausfuehren(() => aufrufen('betrieb_rechnung_loeschen', { id: zeile.id }))
                      .then((ok) => ok && (onSchliessen(), melden('Rechnung gelöscht.')))
                  }
                >
                  Löschen
                </button>
              )}
            </div>
          )}
        </>
      )}
    </Seitenpanel>
  );
}
