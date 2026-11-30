// Reiter „Anbindung und Kosten“: Anbieter, Schlüssel, Verbindungstest, Budget und Verbrauch,
// gesammeltes Kategorisieren. Der Schlüssel wird nur hingeschickt und nie zurückgegeben.
import { useState } from 'react';
import { aufrufen } from '../api';
import { datenGeaendert } from '../ansicht';
import type { KiTeil } from '../seiten/Ki';
import { Rechenweg } from '../teile/Rechenweg';
import type { KiMeldung } from '../vertrag/ki';

export function Anbindung({ ansicht, gesperrt, aendern, setzen }: KiTeil) {
  const a = ansicht.anbindung;
  const [adresse, setAdresse] = useState(a.adresse);
  const [modell, setModell] = useState(a.modell);
  const [schluessel, setSchluessel] = useState('');
  const [budget, setBudget] = useState(a.budget_text);
  const [preisEin, setPreisEin] = useState(a.preis_eingabe);
  const [preisAus, setPreisAus] = useState(a.preis_ausgabe);
  const [test, setTest] = useState<KiMeldung | null>(null);
  const [von, setVon] = useState('');
  const [bis, setBis] = useState('');
  const [lauf, setLauf] = useState<KiMeldung | null>(null);

  async function anbindungSpeichern() {
    setTest(null);
    if (adresse !== a.adresse && !(await setzen('ki.adresse', adresse))) return;
    if (modell !== a.modell) await setzen('ki.modell', modell);
  }

  async function schluesselEintragen(wert: string) {
    if (await setzen('ki.schluessel', wert)) setSchluessel('');
  }

  async function kostenSpeichern() {
    if (budget !== a.budget_text && !(await setzen('ki.monatsbudget', budget))) return;
    if (preisEin !== a.preis_eingabe && !(await setzen('ki.preis_eingabe_cent_je_million', preisEin))) return;
    if (preisAus !== a.preis_ausgabe) await setzen('ki.preis_ausgabe_cent_je_million', preisAus);
  }

  const testen = () =>
    aendern(async () => {
      const antwort = await aufrufen('ki_verbindung_testen');
      setTest({ text: antwort.ergebnis.text, ton: antwort.ergebnis.in_ordnung ? 'gut' : 'achtung' });
      return antwort.ansicht;
    });

  const vorschlagen = () =>
    aendern(async () => {
      setLauf(null);
      const antwort = await aufrufen('ki_kategorien_vorschlagen', { von: von || null, bis: bis || null });
      setLauf(antwort.ergebnis);
      datenGeaendert();
      return antwort.ansicht;
    });

  return (
    <div className="spalten">
      <div className="spalten__breit">
        <section className="karte" aria-label="Anbindung">
          <div className="karte__kopf">
            <h2 className="karte__titel">Anbindung</h2>
            <span className={`pille pille--${a.ton}`} data-ki-zustand>
              {a.zustand}
            </span>
          </div>
          <div className="karte__inhalt ki-felder">
            <label className="einstellung">
              KI verwenden
              <select
                className="auswahl"
                value={a.aktiv ? 'ja' : 'nein'}
                disabled={gesperrt}
                onChange={(e) => setzen('ki.aktiv', e.target.value)}
              >
                <option value="nein">aus</option>
                <option value="ja">ein</option>
              </select>
            </label>
            <label className="feld">
              Adresse des Anbieters
              <input className="eingabe" value={adresse} disabled={gesperrt} onChange={(e) => setAdresse(e.target.value)} />
              <small>
                Basis-Adresse einer OpenAI-kompatiblen Schnittstelle. Jeder Anbieter mit dieser Schnittstelle passt, auch
                ein Dienst auf diesem PC.
              </small>
            </label>
            <label className="feld">
              Modell
              <input
                className="eingabe"
                value={modell}
                disabled={gesperrt}
                placeholder="Name des Modells beim Anbieter"
                onChange={(e) => setModell(e.target.value)}
              />
            </label>
            <div className="ki-zeile">
              <button
                type="button"
                className="knopf knopf--dunkel"
                disabled={gesperrt || (adresse === a.adresse && modell === a.modell)}
                onClick={anbindungSpeichern}
              >
                Speichern
              </button>
            </div>
          </div>
          <div className="ki-abschnitt ki-felder">
            <div className="feld">
              <label htmlFor="ki-schluessel">Schlüssel</label>
              <div className="ki-zeile">
                <span className={`pille pille--${a.schluessel_eingetragen ? 'gut' : 'neutral'}`} data-ki-schluessel>
                  {a.schluessel_eingetragen ? 'eingetragen' : 'nicht eingetragen'}
                </span>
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
                <button
                  type="button"
                  className="knopf"
                  disabled={gesperrt || schluessel.trim() === ''}
                  onClick={() => schluesselEintragen(schluessel)}
                >
                  Eintragen
                </button>
                {a.schluessel_eingetragen && (
                  <button type="button" className="knopf" disabled={gesperrt} onClick={() => schluesselEintragen('')}>
                    Entfernen
                  </button>
                )}
              </div>
              <small>
                Der Schlüssel liegt nur verschlüsselt in Ihrer Haushaltsdatei. Er wird nirgends angezeigt und steht in
                keinem Protokoll.
              </small>
            </div>
          </div>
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
        </section>

        <section className="karte" aria-label="Buchungen ohne Kategorie">
          <div className="karte__kopf">
            <h2 className="karte__titel">Buchungen ohne Kategorie</h2>
          </div>
          <div className="karte__inhalt ki-felder">
            <p className="klein">
              {ansicht.ohne_kategorie_text} Alle gehen gesammelt in einem Auftrag an die KI. Sie wählt nur aus Ihren
              Kategorien; was von Hand oder per Regel zugeordnet ist, bleibt unberührt.
            </p>
            <div className="ki-paar">
              <label className="feld">
                Von (leer = alle)
                <input className="eingabe" type="date" value={von} onChange={(e) => setVon(e.target.value)} />
              </label>
              <label className="feld">
                Bis
                <input className="eingabe" type="date" value={bis} onChange={(e) => setBis(e.target.value)} />
              </label>
            </div>
            <div className="ki-zeile">
              <button type="button" className="knopf" disabled={gesperrt || ansicht.ohne_kategorie === 0} onClick={vorschlagen}>
                Jetzt Buchungen ohne Kategorie vorschlagen lassen
              </button>
            </div>
            {lauf && (
              <div className={`hinweis hinweis--${lauf.ton}`} role="status" data-ki-lauf>
                {lauf.text}
              </div>
            )}
          </div>
        </section>
      </div>

      <div className="spalten__schmal">
        <section className="karte" aria-label="Budget und Verbrauch">
          <div className="karte__kopf">
            <h2 className="karte__titel">Budget und Verbrauch</h2>
            {ansicht.budget_erreicht && <span className="pille pille--achtung">Budget erreicht</span>}
          </div>
          <div className="karte__inhalt">
            <div className="kennzahl__titel">{ansicht.kosten.titel}</div>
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
          <div className="ki-abschnitt ki-felder">
            <label className="feld">
              Monatsbudget
              <input
                className="eingabe zahl"
                inputMode="decimal"
                value={budget}
                disabled={gesperrt}
                onChange={(e) => setBudget(e.target.value)}
              />
              <small>Ist es erreicht, geht bis zum Monatsende nichts mehr an die KI.</small>
            </label>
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
            <small className="klein leise">
              Preise in Cent je 1 Million Token, wie in der Preisliste des Anbieters. Daraus schätzt das Programm die
              Kosten je Auftrag.
            </small>
            <div className="ki-zeile">
              <button
                type="button"
                className="knopf knopf--dunkel"
                disabled={
                  gesperrt || (budget === a.budget_text && preisEin === a.preis_eingabe && preisAus === a.preis_ausgabe)
                }
                onClick={kostenSpeichern}
              >
                Speichern
              </button>
            </div>
          </div>
        </section>
      </div>
    </div>
  );
}
