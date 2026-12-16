import { useState, type FormEvent } from 'react';
import { alsFehlermeldung, aufrufen, fehlertext, imProgramm } from '../api';
import { Pfad } from '../teile/Pfad';
import { AlteDateiFrage, OrtHinweis } from '../teile/Speicherort';
import type { SperrAnzeige, Zustand } from '../vertrag';

interface Eigenschaften {
  zustand: Zustand;
  /** Wird mit dem neuen Zustand gerufen, sobald ein Haushalt offen ist. */
  onZustand: (zustand: Zustand) => void;
  /** Hinweis, warum der Haushalt geschlossen wurde (z. B. an einem anderen PC übernommen). */
  schliessgrund?: string | null;
}

/** Bildschirm vor dem Öffnen: Passphrase eingeben, Beispiel ansehen oder neuen Haushalt anlegen. */
export function Entsperren({ zustand, onZustand, schliessgrund = null }: Eigenschaften) {
  const [anlegen, setAnlegen] = useState(!zustand.datei_vorhanden);
  const [sperre, setSperre] = useState<SperrAnzeige | null>(zustand.sperre);
  const [passphrase, setPassphrase] = useState('');
  const [name, setName] = useState('');
  const [neuePassphrase, setNeuePassphrase] = useState('');
  const [wiederholung, setWiederholung] = useState('');
  const [fehler, setFehler] = useState<string | null>(null);
  const [beschaeftigt, setBeschaeftigt] = useState(false);
  // R2: Meldung und Fehler der Handlungen am Speicherort (Ordner wählen, umziehen, andere Datei).
  const [ortMeldung, setOrtMeldung] = useState<string | null>(null);
  const [ortFehler, setOrtFehler] = useState<string | null>(null);

  /** R2: Handlung am Speicherort. Die Dialoge von Windows öffnet der Kern; abgebrochen = nichts. */
  async function amOrt(arbeit: () => Promise<{ zustand: Zustand; text: string | null } | null>) {
    setBeschaeftigt(true);
    setFehler(null);
    setOrtFehler(null);
    setOrtMeldung(null);
    try {
      const ergebnis = await arbeit();
      if (ergebnis) {
        setOrtMeldung(ergebnis.text);
        onZustand(ergebnis.zustand);
      }
    } catch (grund) {
      setOrtFehler(fehlertext(grund));
    } finally {
      setBeschaeftigt(false);
    }
  }

  const ordnerWaehlen = () =>
    amOrt(async () => {
      const neu = await aufrufen('speicherort_ordner_waehlen');
      return neu && { zustand: neu, text: null };
    });
  const andereDatei = () =>
    amOrt(async () => {
      const neu = await aufrufen('haushaltsdatei_waehlen');
      return neu && { zustand: neu, text: null };
    });
  const umziehen = () => amOrt(() => aufrufen('speicherort_aendern', { passphrase }));

  async function versuchen(arbeit: () => Promise<Zustand>) {
    setBeschaeftigt(true);
    setFehler(null);
    try {
      onZustand(await arbeit());
    } catch (grund) {
      const meldung = alsFehlermeldung(grund);
      // Ist die Datei woanders geöffnet, zeigt der Bildschirm das mit den passenden Knöpfen.
      if (meldung.art === 'gesperrt' && meldung.sperre) {
        setSperre(meldung.sperre);
      } else {
        setFehler(meldung.text);
      }
    } finally {
      setBeschaeftigt(false);
    }
  }

  const oeffnen = (nurLesen: boolean) => versuchen(() => aufrufen('entsperren', { passphrase, nurLesen }));
  const uebernehmen = () => versuchen(() => aufrufen('sperre_uebernehmen', { passphrase }));
  const beispiel = () => versuchen(() => aufrufen('beispiel_oeffnen'));

  function beimAbsenden(ereignis: FormEvent) {
    ereignis.preventDefault();
    void oeffnen(sperre !== null);
  }

  function beimAnlegen(ereignis: FormEvent) {
    ereignis.preventDefault();
    if (name.trim() === '') {
      setFehler('Bitte einen Namen für den Haushalt eingeben.');
      return;
    }
    if (neuePassphrase.length < 8) {
      setFehler('Die Passphrase braucht mindestens 8 Zeichen.');
      return;
    }
    if (neuePassphrase !== wiederholung) {
      setFehler('Die beiden Passphrasen sind nicht gleich.');
      return;
    }
    void versuchen(() => aufrufen('haushalt_anlegen', { name: name.trim(), passphrase: neuePassphrase }));
  }

  const meldung = fehler && (
    <div className="hinweis hinweis--fehler" role="alert">
      {fehler}
    </div>
  );

  return (
    <main className="buehne">
      <section className="karte tuer" aria-label={anlegen ? 'Neuen Haushalt anlegen' : 'Haushalt öffnen'}>
        <div className="tuer__kopf">
          <div className="marke-zeichen marke-zeichen--gross" aria-hidden="true">
            H
          </div>
          <div>
            <h1>Haushaltsbuch</h1>
            <p>{anlegen ? 'Neuen Haushalt anlegen' : (zustand.haushalt ?? 'Gesperrt')}</p>
          </div>
        </div>

        {schliessgrund && (
          <div data-hinweis-stufe="achtung" className="hw hw--achtung hw--kasten" role="status">
            {schliessgrund}
          </div>
        )}

        <OrtHinweis zustand={zustand} />
        {ortMeldung && (
          <div className="hinweis hinweis--gut" role="status" data-ort-meldung>
            {ortMeldung}
          </div>
        )}
        <AlteDateiFrage
          key={zustand.alte_datei ?? ''}
          zustand={zustand}
          onErledigt={(neu, text) => {
            setOrtMeldung(text);
            onZustand(neu);
          }}
        />

        {anlegen ? (
          <form onSubmit={beimAnlegen} noValidate>
            <label className="feld">
              Name des Haushalts
              <input
                className="eingabe"
                type="text"
                value={name}
                autoFocus
                autoComplete="off"
                onChange={(e) => setName(e.target.value)}
              />
            </label>
            <label className="feld">
              Haushalts-Passphrase
              <input
                className="eingabe"
                type="password"
                value={neuePassphrase}
                autoComplete="new-password"
                aria-describedby="passphrase-hinweis"
                onChange={(e) => setNeuePassphrase(e.target.value)}
              />
            </label>
            <label className="feld">
              Passphrase wiederholen
              <input
                className="eingabe"
                type="password"
                value={wiederholung}
                autoComplete="new-password"
                onChange={(e) => setWiederholung(e.target.value)}
              />
            </label>
            <div data-hinweis-stufe="achtung" className="hw hw--achtung hw--kasten" id="passphrase-hinweis">
              <div className="hinweis__titel">Mindestens 8 Zeichen – und gut merken</div>
              <div>
                Die Passphrase lässt sich nicht wiederherstellen. Ohne sie kann niemand die Daten öffnen, auch
                dieses Programm nicht.
              </div>
            </div>
            <div className="tuer__speicherort" data-speicherort>
              <span className="tuer__speicherort-titel">Speicherort</span>
              <span className="tuer__speicherort-pfad">
                <Pfad pfad={zustand.ordner} />
              </span>
              {zustand.ort_vorschlag && (
                <span className="tuer__erklaerung tuer__speicherort-grund" data-ort-vorschlag>
                  {zustand.ort_vorschlag}
                </span>
              )}
              <button type="button" className="knopf knopf--klein" disabled={beschaeftigt} onClick={ordnerWaehlen}>
                Anderen Ordner wählen …
              </button>
            </div>
            {meldung}
            <button type="submit" className="knopf knopf--haupt knopf--gross" disabled={beschaeftigt}>
              Haushalt anlegen
            </button>
          </form>
        ) : (
          <form onSubmit={beimAbsenden} noValidate>
            {sperre && (
              <div data-hinweis-stufe="achtung" className="hw hw--achtung hw--kasten" role="status">
                <div className="hinweis__titel">
                  {sperre.vermutlich_veraltet
                    ? 'Die Datei wurde woanders vermutlich nicht richtig geschlossen'
                    : 'Die Datei ist gerade woanders geöffnet'}
                </div>
                <div>
                  {sperre.benutzer} · {sperre.pc} · seit {sperre.seit}.{' '}
                  {sperre.vermutlich_veraltet
                    ? 'Dort scheint das Programm nicht mehr zu laufen. Sie können die Sperre übernehmen oder die Daten nur ansehen.'
                    : 'Sie können die Daten ansehen, aber nichts ändern.'}
                </div>
              </div>
            )}
            <label className="feld">
              Haushalts-Passphrase
              <input
                className="eingabe"
                type="password"
                value={passphrase}
                autoFocus
                autoComplete="current-password"
                onChange={(e) => setPassphrase(e.target.value)}
              />
            </label>
            {meldung}
            {sperre ? (
              <>
                <button type="submit" className="knopf knopf--dunkel knopf--gross" disabled={beschaeftigt}>
                  Nur ansehen
                </button>
                <button type="button" className="knopf knopf--gross" disabled={beschaeftigt} onClick={uebernehmen}>
                  Sperre übernehmen
                </button>
                <p className="tuer__erklaerung">
                  {sperre.vermutlich_veraltet
                    ? 'Übernehmen ist richtig, wenn das Programm dort abgestürzt ist oder der PC aus ist. Läuft es dort doch noch, gehen ungespeicherte Eingaben am anderen PC verloren.'
                    : 'Nur nötig, wenn das Programm dort abgestürzt ist. Ungespeicherte Eingaben am anderen PC gehen dann verloren.'}
                </p>
              </>
            ) : (
              <button type="submit" className="knopf knopf--haupt knopf--gross" disabled={beschaeftigt}>
                Öffnen
              </button>
            )}
          </form>
        )}

        {ortFehler && (
          <div
            className={`hinweis ${imProgramm ? 'hinweis--fehler' : 'hinweis--info'}`}
            role={imProgramm ? 'alert' : 'status'}
            data-ort-fehler
          >
            {ortFehler}
          </div>
        )}

        <div className="tuer__weitere">
          <button type="button" className="knopf knopf--klein" disabled={beschaeftigt} onClick={beispiel}>
            Beispielhaushalt ansehen
          </button>
          {anlegen
            ? zustand.datei_vorhanden && (
                <button
                  type="button"
                  className="knopf knopf--klein"
                  onClick={() => {
                    setAnlegen(false);
                    setFehler(null);
                  }}
                >
                  ← Zurück zum Öffnen
                </button>
              )
            : (
                <button
                  type="button"
                  className="knopf knopf--klein"
                  onClick={() => {
                    setAnlegen(true);
                    setFehler(null);
                  }}
                >
                  Neuen Haushalt anlegen
                </button>
              )}
          {!anlegen && (
            <button
              type="button"
              className="knopf knopf--klein"
              disabled={beschaeftigt}
              onClick={umziehen}
              title="Braucht die Passphrase oben: Die Kopie am neuen Ort wird damit geprüft."
            >
              Speicherort ändern …
            </button>
          )}
          <button type="button" className="knopf knopf--klein" disabled={beschaeftigt} onClick={andereDatei}>
            Andere Haushaltsdatei öffnen …
          </button>
        </div>
        {!anlegen && (
          <div className="tuer__ort">
            Daten: <Pfad pfad={zustand.speicherort} />
          </div>
        )}
      </section>
    </main>
  );
}
