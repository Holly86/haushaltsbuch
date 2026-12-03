// S4 · PSD2 (docs/PLAN-SCHRITT-3.md). Nur dieses Arbeitspaket ändert diese Datei.
// Abschnitt im Seitenpanel eines Kontos: PSD2-Zugang je Konto einschalten (Standard: aus).
// Schritt 6 (R1): aufklappbar; nur, wenn im Konto der Zugang „PSD2-Dienst“ gewählt ist oder PSD2 schon an ist.
// Zeigt nur an: Jeder Satz und der Kontostand laut Bank kommen fertig aus dem Kern (kern::psd2::ansicht).
// Kennung und Schlüssel der Anwendung werden nur hingeschickt und nie zurückgegeben.
import { useEffect, useState } from 'react';
import { aufrufen, fehlertext } from '../api';
import { datenGeaendert } from '../ansicht';
import { EinstellungAmOrt } from '../einstellungen/EinstellungAmOrt';
import { springen } from '../springen';
import { Abschnitt } from '../teile/Abschnitt';
import type { Psd2Ansicht, Psd2Meldung } from '../vertrag/paperless';
import '../paperless/paperless.css';

/** Hat dieser Teil schon Inhalt? Erst auf true setzen, wenn er fertig ist. */
export const VERFUEGBAR = true;

type Meldung = Pick<Psd2Meldung, 'text' | 'ton'>;

/** Schritte, in denen nichts zu tun ist: Abschnitt anfangs zu. */
const RUHIG = new Set(['verbunden']);

/** `gewaehlt`: Ist im Konto gerade der Zugang „PSD2-Dienst“ gewählt? Ohne Angabe: ja. */
export function Psd2Zugang({ kontoId, gewaehlt = true }: { kontoId: number; gewaehlt?: boolean }) {
  const [daten, setDaten] = useState<Psd2Ansicht | null>(null);
  const [beschaeftigt, setBeschaeftigt] = useState(false);
  const [fehler, setFehler] = useState<string | null>(null);
  const [meldung, setMeldung] = useState<Meldung | null>(null);

  useEffect(() => {
    let aktuell = true;
    setDaten(null);
    setMeldung(null);
    setFehler(null);
    aufrufen('psd2_ansicht', { kontoId }).then(
      (antwort) => aktuell && setDaten(antwort),
      (grund: unknown) => aktuell && setFehler(fehlertext(grund)),
    );
    return () => {
      aktuell = false;
    };
  }, [kontoId]);

  /** Führt einen Befehl aus, der die neue Ansicht liefert. Gibt bei Erfolg `true` zurück. */
  async function aendern(arbeit: () => Promise<Psd2Ansicht>): Promise<boolean> {
    setBeschaeftigt(true);
    setFehler(null);
    try {
      setDaten(await arbeit());
      return true;
    } catch (grund) {
      setFehler(fehlertext(grund));
      return false;
    } finally {
      setBeschaeftigt(false);
    }
  }

  /** Wie `aendern`, für Befehle mit einem Ergebnis-Satz. */
  const mitMeldung = (arbeit: () => Promise<Psd2Meldung>, danachNeuLaden = false) =>
    aendern(async () => {
      setMeldung(null);
      const antwort = await arbeit();
      setMeldung({ text: antwort.text, ton: antwort.ton });
      if (danachNeuLaden) datenGeaendert();
      return antwort.ansicht;
    });

  if (!daten) {
    return fehler && gewaehlt ? (
      <section className="psd2" aria-label="PSD2-Dienst">
        <div className="hinweis hinweis--fehler" role="alert">
          {fehler}
        </div>
      </section>
    ) : null;
  }

  const a = daten;
  const gesperrt = beschaeftigt || a.nur_lesen;
  if (!gewaehlt && !a.eingeschaltet) return null;

  return (
    <Abschnitt
      titel="Abruf über einen PSD2-Dienst"
      flach
      offen={!RUHIG.has(a.schritt)}
      status={
        <span className={`pille pille--${a.ton}`} data-psd2-zustand>
          {a.zustand}
        </span>
      }
      kurz={a.eingeschaltet ? a.stand : undefined}
      merkmale={{ 'data-psd2': a.schritt, 'aria-label': 'PSD2-Dienst' }}
    >
    <div className="psd2">
      <label className="psd2__schalter">
        <input
          type="checkbox"
          checked={a.eingeschaltet}
          disabled={gesperrt}
          onChange={(e) => {
            setMeldung(null);
            void aendern(() => aufrufen('psd2_schalten', { kontoId, ein: e.target.checked })).then(
              (gut) => gut && datenGeaendert(),
            );
          }}
        />
        <span>Umsätze für dieses Konto über einen PSD2-Dienst abrufen</span>
      </label>
      <p className="pl-klein">
        Dafür ist ein fremder Dienst nötig (Enable Banking): Ihre Bank gibt Umsätze und Kontostand an diesen Dienst,
        das Programm holt sie dort ab. Sie registrieren dort selbst eine eigene Anwendung und tragen deren Kennung
        und Schlüssel hier ein. Standard ist aus – dann kommen Umsätze wie bisher über Kontoauszüge und Exporte im
        Eingang. Das Programm liest nur; Zahlungen löst es nie aus.
      </p>

      {fehler && (
        <div className="hinweis hinweis--fehler" role="alert">
          {fehler}
        </div>
      )}

      {a.eingeschaltet && (
        <>
          <p className="psd2__text" data-psd2-stand>
            {a.stand}
          </p>
          <Dienst key={`dienst-${a.dienst.vollstaendig}`} a={a} gesperrt={gesperrt} aendern={aendern} />
          {a.schritt !== 'dienst_fehlt' && (
            <Schritte key={a.schritt} a={a} gesperrt={gesperrt} aendern={aendern} mitMeldung={mitMeldung} />
          )}
        </>
      )}

      {meldung && (
        <div className={`hinweis hinweis--${meldung.ton}`} role="status" data-psd2-meldung>
          {meldung.text}
        </div>
      )}
    </div>
    </Abschnitt>
  );
}

interface TeilEigenschaften {
  a: Psd2Ansicht;
  gesperrt: boolean;
  aendern: (arbeit: () => Promise<Psd2Ansicht>) => Promise<boolean>;
}

/** Angaben zur eigenen Anwendung beim Dienst. Gelten für alle Konten. */
function Dienst({ a, gesperrt, aendern }: TeilEigenschaften) {
  const d = a.dienst;
  const kontoId = a.konto_id;
  const [adresse, setAdresse] = useState(d.adresse);
  const [rueckkehr, setRueckkehr] = useState(d.rueckkehr_adresse);
  const [tage, setTage] = useState(d.gueltigkeit_tage);
  const [anwendung, setAnwendung] = useState('');
  const [schluessel, setSchluessel] = useState('');

  const setzen = (name: string, wert: string) =>
    aendern(() => aufrufen('psd2_einstellung_setzen', { kontoId, schluessel: name, wert }));

  async function speichern() {
    if (adresse !== d.adresse && !(await setzen('psd2.adresse', adresse))) return;
    if (rueckkehr !== d.rueckkehr_adresse && !(await setzen('psd2.rueckkehr_adresse', rueckkehr))) return;
    if (tage !== d.gueltigkeit_tage) await setzen('psd2.gueltigkeit_tage', tage);
  }

  const unveraendert = adresse === d.adresse && rueckkehr === d.rueckkehr_adresse && tage === d.gueltigkeit_tage;

  return (
    <details open={!d.vollstaendig} data-psd2-dienst>
      <summary>Ihre Anwendung beim Dienst (gilt für alle Konten)</summary>
      <div className="pl-felder">
        <div className="feld">
          <label htmlFor="psd2-anwendung">Kennung der Anwendung</label>
          <div className="pl-zeile">
            <span className={`pille pille--${d.anwendung_eingetragen ? 'gut' : 'neutral'}`} data-psd2-anwendung>
              {d.anwendung_eingetragen ? 'eingetragen' : 'nicht eingetragen'}
            </span>
            <input
              id="psd2-anwendung"
              className="eingabe"
              type="password"
              autoComplete="off"
              value={anwendung}
              disabled={gesperrt}
              onChange={(e) => setAnwendung(e.target.value)}
            />
            <button
              type="button"
              className="knopf"
              disabled={gesperrt || anwendung.trim() === ''}
              onClick={() => void setzen('psd2.anwendung', anwendung).then((gut) => gut && setAnwendung(''))}
            >
              Eintragen
            </button>
          </div>
        </div>
        <div className="feld">
          <label htmlFor="psd2-schluessel">Privater Schlüssel der Anwendung</label>
          <span className={`pille pille--${d.schluessel_eingetragen ? 'gut' : 'neutral'}`} data-psd2-schluessel>
            {d.schluessel_eingetragen ? 'eingetragen' : 'nicht eingetragen'}
          </span>
          <textarea
            id="psd2-schluessel"
            className="eingabe psd2__schluessel"
            autoComplete="off"
            spellCheck={false}
            value={schluessel}
            disabled={gesperrt}
            placeholder="Ganzen Inhalt der Schlüsseldatei (.pem) einfügen"
            onChange={(e) => setSchluessel(e.target.value)}
          />
          <div className="pl-zeile">
            <button
              type="button"
              className="knopf"
              disabled={gesperrt || schluessel.trim() === ''}
              onClick={() => void setzen('psd2.schluessel', schluessel).then((gut) => gut && setSchluessel(''))}
            >
              Eintragen
            </button>
          </div>
          <small className="pl-klein">
            Kennung und Schlüssel liegen nur verschlüsselt in Ihrer Haushaltsdatei und werden nirgends angezeigt.
          </small>
        </div>
        <label className="feld">
          Rückkehr-Adresse
          <input
            className="eingabe"
            value={rueckkehr}
            disabled={gesperrt}
            placeholder="https://… – wie beim Dienst hinterlegt"
            onChange={(e) => setRueckkehr(e.target.value)}
          />
          <small className="pl-klein">
            Die Adresse, die Sie beim Dienst für Ihre Anwendung hinterlegt haben. Dorthin schickt die Bank Sie nach der
            Zustimmung; die Seite muss es nicht geben – wichtig ist nur, was dann in der Adresszeile steht.
          </small>
        </label>
        <div className="pl-paar">
          <label className="feld">
            Adresse des Dienstes
            <input className="eingabe" value={adresse} disabled={gesperrt} onChange={(e) => setAdresse(e.target.value)} />
          </label>
          <label className="feld">
            Zustimmung erbitten für (Tage)
            <input
              className="eingabe zahl"
              inputMode="numeric"
              value={tage}
              disabled={gesperrt}
              onChange={(e) => setTage(e.target.value)}
            />
          </label>
        </div>
        <div className="pl-zeile">
          <button
            type="button"
            className="knopf knopf--dunkel"
            disabled={gesperrt || unveraendert}
            onClick={() => void speichern()}
          >
            Angaben speichern
          </button>
        </div>
        {/* U4: Erinnerung vor Ablauf, an ihrem Ort änderbar (klappt hier im Konto-Panel auf). */}
        <EinstellungAmOrt
          ort="bankzugang"
          schluessel="psd2.erinnern_tage_vorher"
          name="An die Erneuerung erinnern"
          eingebettet
        />
      </div>
    </details>
  );
}

interface SchritteEigenschaften extends TeilEigenschaften {
  mitMeldung: (arbeit: () => Promise<Psd2Meldung>, danachNeuLaden?: boolean) => Promise<boolean>;
}

/** Bank nennen, bei der Bank zustimmen, Code einfügen, abrufen – je nach Stand. */
function Schritte({ a, gesperrt, aendern, mitMeldung }: SchritteEigenschaften) {
  const kontoId = a.konto_id;
  const [bank, setBank] = useState(a.bank);
  const [land, setLand] = useState(a.land);
  const [eingabe, setEingabe] = useState('');

  const beginnen = () => mitMeldung(() => aufrufen('psd2_zustimmung_beginnen', { kontoId }));
  const bankGeaendert = bank !== a.bank || land !== a.land;

  return (
    <>
      {(a.schritt === 'verbunden' || a.schritt === 'abgelaufen') && (
        <div className="pl-felder">
          {a.gueltig && (
            <p className="psd2__text" data-psd2-gueltig>
              {a.gueltig}
            </p>
          )}
          {/* T4: Abgerufen wird an einem Ort – in der Karte „Umsätze abrufen“ im Eingang, zusammen
              mit den Konten per FinTS. Hier steht nur die Einrichtung. */}
          <p className="pl-klein" data-psd2-abruf-ort>
            {a.abrufbar
              ? 'Abgerufen wird im Eingang, in der Karte „Umsätze abrufen“. Dort stehen auch der letzte Abruf und der Kontostand laut Bank.'
              : 'Sobald die Zustimmung gilt, lassen sich die Umsätze im Eingang abrufen (Karte „Umsätze abrufen“).'}
          </p>
          <div className="pl-zeile">
            <button type="button" className="knopf" onClick={() => springen({ seite: 'eingang', reiter: null, id: null })}>
              Zum Abruf im Eingang →
            </button>
          </div>
        </div>
      )}
      {a.schritt !== 'wartet_auf_code' && (
        <div className="pl-felder">
          <div className="pl-paar">
            <label className="feld">
              Bank beim Dienst
              <input className="eingabe" value={bank} disabled={gesperrt} onChange={(e) => setBank(e.target.value)} />
            </label>
            <label className="feld">
              Land (z. B. DE)
              <input
                className="eingabe"
                value={land}
                maxLength={2}
                disabled={gesperrt}
                onChange={(e) => setLand(e.target.value)}
              />
            </label>
          </div>
          <div className="pl-zeile">
            <button
              type="button"
              className="knopf"
              disabled={gesperrt || !bankGeaendert || bank.trim() === ''}
              onClick={() => void aendern(() => aufrufen('psd2_bank_setzen', { kontoId, bank, land }))}
            >
              Bank speichern
            </button>
            {a.schritt !== 'bank_fehlt' && (
              <button
                type="button"
                className="knopf knopf--dunkel"
                disabled={gesperrt || bankGeaendert}
                onClick={() => void beginnen()}
              >
                {a.schritt === 'zustimmung_fehlt' ? 'Zustimmung bei der Bank beginnen' : 'Zustimmung erneuern'}
              </button>
            )}
          </div>
        </div>
      )}

      {a.schritt === 'wartet_auf_code' && (
        <div className="pl-felder">
          {a.zustimmung_adresse && (
            <div className="feld">
              <span>Adresse der Bank für die Zustimmung</span>
              <span className="psd2__adresse" data-psd2-adresse>
                {a.zustimmung_adresse}
              </span>
              <div className="pl-zeile">
                <button
                  type="button"
                  className="knopf"
                  disabled={gesperrt}
                  onClick={() => void aufrufen('psd2_zustimmung_oeffnen', { kontoId }).catch(() => undefined)}
                >
                  Im Browser öffnen
                </button>
                <button type="button" className="knopf" disabled={gesperrt} onClick={() => void beginnen()}>
                  Neu beginnen
                </button>
              </div>
            </div>
          )}
          <label className="feld">
            Adresse nach der Zustimmung
            <input
              className="eingabe"
              value={eingabe}
              disabled={gesperrt}
              placeholder="Die ganze Adresse aus der Adresszeile einfügen"
              onChange={(e) => setEingabe(e.target.value)}
            />
            <small className="pl-klein">
              Nach der Zustimmung schickt die Bank Sie auf Ihre Rückkehr-Adresse. Kopieren Sie die ganze Adresse aus
              der Adresszeile hierher (es genügt auch nur der Code daraus).
            </small>
          </label>
          <div className="pl-zeile">
            <button
              type="button"
              className="knopf knopf--dunkel"
              disabled={gesperrt || eingabe.trim() === ''}
              onClick={() => void mitMeldung(() => aufrufen('psd2_code_eintragen', { kontoId, eingabe }))}
            >
              Eintragen
            </button>
          </div>
        </div>
      )}

    </>
  );
}
