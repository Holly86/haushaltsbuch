// Schritt 8 · R · System › Daten und Sicherung: Abschnitt „Updates“ – laufende Version, „Nach Updates
// suchen“, Neuigkeiten der neuen Version und „Jetzt aktualisieren …“ (Rückfrage im Dialog, vorher
// Sicherung der Haushaltsdatei). Alle Texte kommen fertig aus dem Programm (app/src-tauri/src/update.rs).
import { useEffect, useState } from 'react';
import { aufrufen, fehlertext, imProgramm } from '../api';
import { useAnsicht } from '../ansicht';
import { EinstellungAmOrt } from '../einstellungen/EinstellungAmOrt';
import { Abschnitt } from '../teile/Abschnitt';
import { Dialog } from '../teile/Dialog';
import { Hilfe } from '../teile/Hilfe';
import { melden } from '../teile/Meldungen';
import type { UpdateAnsicht } from '../vertrag/update';
import { UPDATE_EREIGNIS } from './UpdateBeimStart';
import '../notfall/notfall.css';
import './update.css';

/** Kennung des Abschnitts (gemerkt auf diesem PC; Sprung aus der Meldung beim Start). */
export const UPDATES_ABSCHNITT = 'sicherung.updates';

export function Updates() {
  const { daten, setzen } = useAnsicht('update_ansicht');
  const [suchen, setSuchen] = useState(false);
  const [fehler, setFehler] = useState<string | null>(null);
  const [fragen, setFragen] = useState(false);

  // Hat die Suche beim Start inzwischen etwas gefunden, gleich zeigen.
  useEffect(() => {
    const neu = (e: Event) => setzen((e as CustomEvent<UpdateAnsicht>).detail);
    window.addEventListener(UPDATE_EREIGNIS, neu);
    return () => window.removeEventListener(UPDATE_EREIGNIS, neu);
  }, [setzen]);

  if (!daten) return null;

  const nachUpdatesSuchen = async () => {
    setSuchen(true);
    setFehler(null);
    try {
      setzen(await aufrufen('update_pruefen', { beimStart: false }));
    } catch (grund) {
      setFehler(fehlertext(grund));
    } finally {
      setSuchen(false);
    }
  };

  const neu = daten.stand === 'neu';
  const status = neu ? (
    <span className="pille pille--achtung">Update verfügbar</span>
  ) : daten.stand === 'fehler' ? (
    <span className="pille pille--achtung">Suche fehlgeschlagen</span>
  ) : undefined;

  return (
    <>
      <Abschnitt
        // Mit Update immer offen (nicht gemerkt); sonst wie gemerkt. Der Schlüssel baut neu auf, wenn
        // sich das ändert.
        key={neu ? 'neu' : 'sonst'}
        titel="Updates"
        merken={neu ? undefined : UPDATES_ABSCHNITT}
        offen={neu}
        status={status}
        kurz={daten.kurz}
        merkmale={{ 'aria-label': 'Updates', 'data-updates': daten.stand }}
      >
        <div className="angabe angabe--breit angabe--erste">
          <span className="angabe__name">Installiert</span>
          <span className="angabe__wert">
            <strong data-update-version>{daten.version}</strong>
            {daten.gesucht && <span className="angabe__notiz">{daten.gesucht}</span>}
          </span>
          {daten.eingerichtet && (
            <button
              type="button"
              className="knopf"
              disabled={suchen || daten.laeuft}
              aria-busy={suchen}
              onClick={nachUpdatesSuchen}
              data-update-suchen
            >
              {suchen ? 'Sucht …' : 'Nach Updates suchen'}
            </button>
          )}
        </div>
        {daten.eingerichtet && (
          <EinstellungAmOrt
            ort="daten-und-sicherung"
            schluessel="update.beim_start"
            name="Beim Start suchen"
            darstellung="angabe"
          />
        )}

        {daten.stand !== 'nicht_gesucht' && (
          <div className="karte__inhalt">
            <div
              className={`hinweis ${
                neu
                  ? 'hinweis--info'
                  : daten.stand === 'aktuell'
                    ? 'hinweis--gut'
                    : daten.stand === 'fehler'
                      ? 'hinweis--fehler'
                      : 'hinweis--info'
              }`}
              role={daten.stand === 'fehler' ? 'alert' : 'status'}
              data-update-text
            >
              <strong>{daten.text}</strong>
              {daten.veroeffentlicht && <span className="up-datum"> · {daten.veroeffentlicht}</span>}
            </div>
          </div>
        )}
        {fehler && (
          <div className="karte__inhalt">
            <div className="hinweis hinweis--fehler" role="alert">
              {fehler}
            </div>
          </div>
        )}

        {neu && (
          <>
            <Neuigkeiten ansicht={daten} />
            <div className="karte__inhalt up-knoepfe">
              <button
                type="button"
                className="knopf"
                disabled={daten.laeuft}
                onClick={() => setFragen(true)}
                data-update-jetzt
              >
                Jetzt aktualisieren …
              </button>
              <Hilfe titel="Was beim Aktualisieren passiert">{daten.hinweis}</Hilfe>
            </div>
          </>
        )}
      </Abschnitt>

      {fragen && neu && <AktualisierenDialog ansicht={daten} onSchliessen={() => setFragen(false)} onNeu={setzen} />}
    </>
  );
}

function Neuigkeiten({ ansicht }: { ansicht: UpdateAnsicht }) {
  return (
    <>
      {ansicht.neuigkeiten.map((n) => (
        <div className="nf-schritt" key={n.titel} data-update-neuigkeit>
          <h3>Neu in {n.titel}</h3>
          <ul className="nf-liste">
            {n.punkte.map((p) => (
              <li key={p}>{p}</li>
            ))}
          </ul>
        </div>
      ))}
    </>
  );
}

/** Rückfrage vor dem Aktualisieren; zeigt während des Ladens den Fortschritt aus dem Programm. */
function AktualisierenDialog({
  ansicht,
  onSchliessen,
  onNeu,
}: {
  ansicht: UpdateAnsicht;
  onSchliessen: () => void;
  onNeu: (neu: UpdateAnsicht) => void;
}) {
  const [laeuft, setLaeuft] = useState(false);
  const [fortschritt, setFortschritt] = useState<string | null>(null);
  const [fehler, setFehler] = useState<string | null>(null);

  // Fortschritt („Version 0.8.1 wird geladen … 12 von 40 MB“) kommt als Ereignis aus dem Programm.
  useEffect(() => {
    if (!imProgramm) return;
    let weg: (() => void) | undefined;
    let beendet = false;
    void import('@tauri-apps/api/event').then(({ listen }) =>
      listen<string>('update-fortschritt', (e) => setFortschritt(e.payload)).then((f) => {
        if (beendet) f();
        else weg = f;
      }),
    );
    return () => {
      beendet = true;
      weg?.();
    };
  }, []);

  const aktualisieren = async () => {
    setLaeuft(true);
    setFehler(null);
    try {
      const text = await aufrufen('update_installieren');
      // Unter Windows endet das Programm vorher; hierher kommt nur die Vorschau (und andere Systeme).
      onSchliessen();
      melden(text, 'hinweis');
    } catch (grund) {
      setFehler(fehlertext(grund));
      setFortschritt(null);
      try {
        onNeu(await aufrufen('update_ansicht'));
      } catch {
        // Der Fehler oben genügt.
      }
    } finally {
      setLaeuft(false);
    }
  };

  return (
    <Dialog
      titel={`Auf Version ${ansicht.neue_version ?? ''} aktualisieren`}
      untertitel={`Installiert: ${ansicht.version}`}
      breite="schmal"
      onSchliessen={() => {
        if (!laeuft) onSchliessen();
      }}
      merkmale={{ 'data-update-dialog': '' }}
      fuss={
        <>
          <button type="button" className="knopf" disabled={laeuft} onClick={onSchliessen}>
            Abbrechen
          </button>
          <button
            type="button"
            className="knopf knopf--haupt"
            disabled={laeuft}
            aria-busy={laeuft}
            onClick={aktualisieren}
          >
            {laeuft ? 'Wird aktualisiert …' : 'Sichern und aktualisieren'}
          </button>
        </>
      }
    >
      <div className="karte__inhalt up-dialog">
        <p className="up-satz">{ansicht.hinweis}</p>
        {fortschritt && (
          <div className="hinweis hinweis--info" role="status" data-update-fortschritt>
            {fortschritt}
          </div>
        )}
        {fehler && (
          <div className="hinweis hinweis--fehler" role="alert" data-update-fehler>
            {fehler}
          </div>
        )}
      </div>
    </Dialog>
  );
}
