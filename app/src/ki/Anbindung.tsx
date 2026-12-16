// System › Anbindungen › KI (V6): KI ein/aus, Anbieter, Schlüssel, Wartezeit, Budget und Verbrauch,
// Verbindungstest. Jede Angabe als Zeile mit „Ändern“; geändert wird im Dialog.
// Der Schlüssel wird nur hingeschickt und nie zurückgegeben.
import { useState } from 'react';
import { aufrufen } from '../api';
import { EinstellungAmOrt } from '../einstellungen/EinstellungAmOrt';
import { Angabe, FormDialog } from '../einstellungen/FormDialog';
import type { KiTeil } from '../seiten/Ki';
import { Hilfe } from '../teile/Hilfe';
import { Rechenweg } from '../teile/Rechenweg';
import type { KiMeldung } from '../vertrag/ki';

type Offen = 'anbieter' | 'schluessel' | 'budget' | null;

export function Anbindung(teil: KiTeil) {
  const { ansicht, gesperrt, aendern, setzen } = teil;
  const a = ansicht.anbindung;
  const [offen, setOffen] = useState<Offen>(null);
  const [test, setTest] = useState<KiMeldung | null>(null);

  const testen = () =>
    aendern(async () => {
      const antwort = await aufrufen('ki_verbindung_testen');
      setTest({ text: antwort.ergebnis.text, ton: antwort.ergebnis.in_ordnung ? 'gut' : 'achtung' });
      return antwort.ansicht;
    });

  const aendernKnopf = (was: Exclude<Offen, null>, text = 'Ändern', name = '') => (
    <button type="button" className="knopf" disabled={gesperrt} onClick={() => setOffen(was)}>
      {text}
      {name && <span className="nur-vorlesen"> {name}</span>}
    </button>
  );

  return (
    <>
      <p className="karte__inhalt klein leise sy-einleitung">{ansicht.hinweis}</p>
      {teil.fehler && offen === null && (
        <div className="karte__inhalt" style={{ paddingTop: 0 }}>
          <div className="hinweis hinweis--fehler" role="alert">
            {teil.fehler}
          </div>
        </div>
      )}
      <Angabe name="KI verwenden">
        <select
          className="auswahl sy-schalter"
          aria-label="KI verwenden"
          value={a.aktiv ? 'ja' : 'nein'}
          disabled={gesperrt}
          onChange={(e) => void setzen('ki.aktiv', e.target.value)}
        >
          <option value="nein">aus</option>
          <option value="ja">ein</option>
        </select>
      </Angabe>
      <Angabe
        name={
          <>
            Anbieter{' '}
            <Hilfe titel="Anbieter der KI">
              Basis-Adresse einer OpenAI-kompatiblen Schnittstelle. Jeder Anbieter mit dieser Schnittstelle passt, auch
              ein Dienst auf diesem PC.
            </Hilfe>
          </>
        }
        knopf={aendernKnopf('anbieter', 'Ändern', 'Anbieter')}
        merkmale={{ 'data-ki-anbieter': '' }}
      >
        <strong>{a.adresse || 'keine Adresse'}</strong>
        <span className="angabe__notiz" data-ki-art>
          {a.art_text} · {a.modell ? `Modell: ${a.modell}` : 'noch kein Modell eingetragen'}
        </span>
      </Angabe>
      <Angabe
        name={
          <>
            Schlüssel{' '}
            <Hilfe titel="Schlüssel">
              Der Schlüssel liegt nur verschlüsselt in Ihrer Haushaltsdatei. Er wird nirgends angezeigt und steht in
              keinem Protokoll.
            </Hilfe>
          </>
        }
        knopf={aendernKnopf('schluessel', a.schluessel_eingetragen ? 'Ändern' : 'Eintragen', 'Schlüssel')}
      >
        <span className={`pille pille--${a.schluessel_eingetragen ? 'gut' : 'neutral'}`} data-ki-schluessel>
          {a.schluessel_eingetragen ? 'eingetragen' : a.lokal ? 'nicht nötig (lokales Modell)' : 'nicht eingetragen'}
        </span>
      </Angabe>
      {/* U4: Wartezeit an ihrem Ort änderbar (Dialog, geprüft im Kern: 5 bis 600 Sekunden). */}
      <EinstellungAmOrt
        ort="ki"
        schluessel="ki.zeitlimit_sekunden"
        name="Höchstens warten auf eine Antwort"
        darstellung="angabe"
      />
      <Angabe
        name={
          <>
            Monatsbudget{' '}
            <Hilfe titel="Monatsbudget und Preise">
              Ist das Budget erreicht, geht bis zum Monatsende nichts mehr an die KI. Die Preise (Cent je 1 Million
              Token, wie in der Preisliste des Anbieters) schätzen die Kosten je Auftrag.
            </Hilfe>
          </>
        }
        knopf={aendernKnopf('budget', 'Ändern', 'Monatsbudget und Preise')}
      >
        {a.kostenlos ? (
          // Schritt 7: Preis 0 (lokales Modell) – keine Kosten, kein Budget.
          <>
            <strong data-ki-kostenlos>keine Kosten</strong>
            <span className="angabe__notiz">
              {a.lokal
                ? 'Ein lokales Modell kostet nichts; das Budget gilt nicht.'
                : 'Preis 0 – es entstehen keine Kosten; das Budget gilt nicht.'}
            </span>
          </>
        ) : (
          <>
            <strong className="zahl">{a.budget_text}</strong>
            <span className="angabe__notiz">
              Preis Eingabe {a.preis_eingabe} · Preis Ausgabe {a.preis_ausgabe} (Cent je 1 Million Token)
            </span>
          </>
        )}
      </Angabe>

      {!a.kostenlos && (
      <section className="sy-teil" aria-label="Budget und Verbrauch">
        <div className="karte__inhalt">
          <div className="kennzahl__titel">
            {ansicht.kosten.titel}{' '}
            {ansicht.budget_erreicht && <span className="pille pille--achtung">Budget erreicht</span>}
          </div>
          <div className="ki-kosten">
            <span className="ki-kosten__wert zahl" data-kennzahl={ansicht.kosten.schluessel}>
              {ansicht.kosten.betrag.text}
            </span>
            <span className="klein leise">{ansicht.kosten.untertitel}</span>
          </div>
        </div>
        {ansicht.kosten.rechenweg.length > 0 && (
          <Rechenweg
            zeilen={ansicht.kosten.rechenweg}
            ergebnisTitel={ansicht.kosten.titel}
            ergebnis={ansicht.kosten.betrag}
            schluessel={ansicht.kosten.schluessel}
          />
        )}
      </section>
      )}

      <div className="knopfreihe">
        <button type="button" className="knopf" disabled={gesperrt} onClick={testen}>
          Verbindung testen
        </button>
        <span className="klein leise">Schickt eine winzige Frage ohne Daten des Haushalts.</span>
      </div>
      {test && (
        <div className="karte__inhalt" style={{ paddingTop: 0 }}>
          <div className={`hinweis hinweis--${test.ton}`} role="status" data-ki-test>
            {test.text}
          </div>
        </div>
      )}

      {offen === 'anbieter' && <AnbieterDialog {...teil} onSchliessen={() => setOffen(null)} />}
      {offen === 'schluessel' && <SchluesselDialog {...teil} onSchliessen={() => setOffen(null)} />}
      {offen === 'budget' && <BudgetDialog {...teil} onSchliessen={() => setOffen(null)} />}
    </>
  );
}

type DialogTeil = KiTeil & { onSchliessen: () => void };

/** Schritt 7: Vorschläge für die Adresse je Art des Anbieters. */
const ADRESSE_LOKAL = 'http://localhost:11434/v1';
const ADRESSE_INTERNET = 'https://api.openai.com/v1';

function AnbieterDialog({ ansicht, gesperrt, setzen, fehler, onSchliessen }: DialogTeil) {
  const a = ansicht.anbindung;
  const [art, setArt] = useState<'lokal' | 'internet'>(a.lokal ? 'lokal' : 'internet');
  const [adresse, setAdresse] = useState(a.adresse);
  const [modell, setModell] = useState(a.modell);
  const [versucht, setVersucht] = useState(false);
  const artGeaendert = art !== (a.lokal ? 'lokal' : 'internet');

  const artWaehlen = (neu: 'lokal' | 'internet') => {
    setArt(neu);
    // Passt die Adresse nicht zur Art, die übliche vorschlagen (änderbar).
    if (neu === 'lokal' && !adresse.trim().startsWith('http://')) setAdresse(ADRESSE_LOKAL);
    if (neu === 'internet' && !adresse.trim().startsWith('https://')) setAdresse(ADRESSE_INTERNET);
  };

  async function speichern() {
    setVersucht(true);
    // Die Voreinstellung setzt Wartezeit und Preise (lokal: 300 s, Preis 0); danach Adresse und Modell.
    if (artGeaendert && !(await setzen('ki.vorlage', art))) return;
    if (adresse !== a.adresse && !(await setzen('ki.adresse', adresse))) return;
    if (modell !== a.modell && !(await setzen('ki.modell', modell))) return;
    onSchliessen();
  }

  return (
    <FormDialog
      titel="Anbieter der KI"
      breite="mittel"
      onSchliessen={onSchliessen}
      onSpeichern={() => void speichern()}
      gesperrt={gesperrt || (!artGeaendert && adresse === a.adresse && modell === a.modell)}
      fehler={versucht ? fehler : null}
    >
      <div className="feld">
        <label htmlFor="sy-art-des-anbieters">Art</label>
        <select
          id="sy-art-des-anbieters"
          className="auswahl"
          value={art}
          disabled={gesperrt}
          onChange={(e) => artWaehlen(e.target.value as 'lokal' | 'internet')}
        >
          <option value="internet">Anbieter im Internet (z. B. OpenAI)</option>
          <option value="lokal">Lokales Modell (Ollama, LM Studio) – auf diesem PC oder im Heimnetz</option>
        </select>
        {art === 'lokal' && (
          <span className="sy-hinweis" data-ki-lokal-hinweis>
            Ohne Schlüssel und ohne Kosten; gewartet wird bis zu 300 Sekunden. Auf diesem PC: Ollama
            http://localhost:11434/v1, LM Studio http://localhost:1234/v1. Auf einem anderen PC im Heimnetz dessen
            Adresse, z. B. http://192.168.178.20:11434/v1 – dort muss das Modell Verbindungen von anderen Geräten
            annehmen (Ollama: OLLAMA_HOST=0.0.0.0). Tipp: Bei Ollama die Kontextlänge erhöhen
            (OLLAMA_CONTEXT_LENGTH=8192), damit lange Aufträge nicht abgeschnitten werden.
          </span>
        )}
      </div>
      <div className="feld">
        <label htmlFor="sy-adresse-des-anbieters">Adresse des Anbieters</label>
        <input
          id="sy-adresse-des-anbieters"
          className="eingabe"
          value={adresse}
          disabled={gesperrt}
          onChange={(e) => setAdresse(e.target.value)}
        />
        <span className="sy-hinweis">
          Basis-Adresse einer OpenAI-kompatiblen Schnittstelle. Im Internet nur verschlüsselt (https://), auf diesem
          PC oder im eigenen Netz auch http://.
        </span>
      </div>
      <div className="feld">
        <label htmlFor="sy-modell">Modell</label>
        <input
          id="sy-modell"
          className="eingabe"
          value={modell}
          disabled={gesperrt}
          placeholder={art === 'lokal' ? 'z. B. deepseek-r1:14b' : 'Name des Modells beim Anbieter'}
          onChange={(e) => setModell(e.target.value)}
        />
      </div>
    </FormDialog>
  );
}

function SchluesselDialog({ ansicht, gesperrt, setzen, fehler, onSchliessen }: DialogTeil) {
  const a = ansicht.anbindung;
  const [schluessel, setSchluessel] = useState('');
  const [versucht, setVersucht] = useState(false);

  async function eintragen(wert: string) {
    setVersucht(true);
    if (await setzen('ki.schluessel', wert)) {
      setSchluessel('');
      onSchliessen();
    }
  }

  return (
    <FormDialog
      titel="Schlüssel der KI"
      onSchliessen={onSchliessen}
      onSpeichern={() => void eintragen(schluessel)}
      speichernText="Eintragen"
      gesperrt={gesperrt || schluessel.trim() === ''}
      fehler={versucht ? fehler : null}
      weitere={
        a.schluessel_eingetragen && (
          <button type="button" className="knopf" disabled={gesperrt} onClick={() => void eintragen('')}>
            Entfernen
          </button>
        )
      }
    >
      <div className="feld">
        <label htmlFor="ki-schluessel">Schlüssel</label>
        <input
          id="ki-schluessel"
          className="eingabe"
          type="password"
          autoComplete="off"
          value={schluessel}
          disabled={gesperrt}
          placeholder={a.schluessel_eingetragen ? 'Neuen Schlüssel eintragen' : 'Schlüssel vom Anbieter'}
          onChange={(e) => setSchluessel(e.target.value)}
        />
        <span className="sy-hinweis">
          Der Schlüssel liegt nur verschlüsselt in Ihrer Haushaltsdatei. Er wird nirgends angezeigt und steht in keinem
          Protokoll.
        </span>
      </div>
    </FormDialog>
  );
}

function BudgetDialog({ ansicht, gesperrt, setzen, fehler, onSchliessen }: DialogTeil) {
  const a = ansicht.anbindung;
  const [budget, setBudget] = useState(a.budget_text);
  const [preisEin, setPreisEin] = useState(a.preis_eingabe);
  const [preisAus, setPreisAus] = useState(a.preis_ausgabe);
  const [versucht, setVersucht] = useState(false);

  async function speichern() {
    setVersucht(true);
    if (budget !== a.budget_text && !(await setzen('ki.monatsbudget', budget))) return;
    if (preisEin !== a.preis_eingabe && !(await setzen('ki.preis_eingabe_cent_je_million', preisEin))) return;
    if (preisAus !== a.preis_ausgabe && !(await setzen('ki.preis_ausgabe_cent_je_million', preisAus))) return;
    onSchliessen();
  }

  return (
    <FormDialog
      titel="Monatsbudget und Preise"
      onSchliessen={onSchliessen}
      onSpeichern={() => void speichern()}
      gesperrt={gesperrt || (budget === a.budget_text && preisEin === a.preis_eingabe && preisAus === a.preis_ausgabe)}
      fehler={versucht ? fehler : null}
    >
      <div className="feld">
        <label htmlFor="sy-monatsbudget">Monatsbudget</label>
        <input
          id="sy-monatsbudget"
          className="eingabe zahl"
          inputMode="decimal"
          value={budget}
          disabled={gesperrt}
          onChange={(e) => setBudget(e.target.value)}
        />
        <span className="sy-hinweis">Ist es erreicht, geht bis zum Monatsende nichts mehr an die KI.</span>
      </div>
      <div className="ki-paar">
        <label className="feld">
          Preis Eingabe
          <input
            className="eingabe zahl"
            inputMode="numeric"
            value={preisEin}
            disabled={gesperrt}
            onChange={(e) => setPreisEin(e.target.value)}
          />
        </label>
        <label className="feld">
          Preis Ausgabe
          <input
            className="eingabe zahl"
            inputMode="numeric"
            value={preisAus}
            disabled={gesperrt}
            onChange={(e) => setPreisAus(e.target.value)}
          />
        </label>
      </div>
      <span className="sy-hinweis">
        Preise in Cent je 1 Million Token, wie in der Preisliste des Anbieters. Daraus schätzt das Programm die Kosten
        je Auftrag.
      </span>
    </FormDialog>
  );
}
