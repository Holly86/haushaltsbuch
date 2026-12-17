// Schritt 10 · B2b: Befehle in der Leiste „Suchen oder fragen“ (Strg K, „/“).
// Drei Bausteine: das Formular für die Angaben eines Befehls, die Vorschau (alt → neu, Wirkung)
// mit „Übernehmen“, und das Öffnen eines Befehls, der nichts ändert. Hier wird nichts gerechnet
// und nichts geprüft: Titel, Auswahl, Vorschau und Meldungen kommen fertig aus dem Kern
// (crates/kern/src/befehlsleiste.rs). Geändert wird erst nach „Übernehmen“ – mit „Rückgängig“.
import { useId } from 'react';
import { aufrufen, fehlertext } from '../api';
import { datenGeaendert } from '../ansicht';
import { springen, springenMitFilter } from '../springen';
import { DatumFeld } from '../teile/DatumFeld';
import { melden } from '../teile/Meldungen';
import { neuOeffnen } from '../teile/NeuDialog';
import type {
  BefehlAktion,
  BefehlAnzeige,
  BefehlAusgefuehrt,
  BefehlSprung,
  BefehlVorschau,
} from '../vertrag/befehlsleiste';
import './befehle.css';

/** Öffnet, was ein Befehl ohne Änderung öffnet. `fragen` gibt den Text an den Assistenten weiter. */
export function aktionOeffnen(aktion: BefehlAktion, onSchliessen: () => void, fragen: (text: string) => void): void {
  if (aktion.art === 'assistent') {
    fragen(aktion.text);
    return;
  }
  onSchliessen();
  if (aktion.art === 'seite') springen({ seite: aktion.sprung.seite, reiter: aktion.sprung.reiter, id: aktion.sprung.id });
  else if (aktion.art === 'neu') neuOeffnen(aktion.kennung);
  else springenMitFilter({ seite: 'auswertungen', reiter: 'abfrage', id: null }, { abfrage: JSON.stringify(aktion.abfrage) });
}

function sprungTun(s: BefehlSprung): () => void {
  return () => springen({ seite: s.seite, reiter: s.reiter, id: s.id });
}

/** „Rückgängig“ für einen Lauf: Der Kern stellt den Stand von vorher her. */
function zuruecknehmen(lauf: number): void {
  aufrufen('befehl_zuruecknehmen', { lauf })
    .then((satz) => {
      datenGeaendert();
      melden(satz);
    })
    .catch((g: unknown) => melden(fehlertext(g), 'fehler'));
}

/** Nach „Übernehmen“: Meldung mit „Rückgängig“ (und dem Sprung zum Ergebnis, wenn es einen gibt). */
export function ausgefuehrtMelden(a: BefehlAusgefuehrt): void {
  datenGeaendert();
  melden(a.text, 'gut', [
    { text: 'Rückgängig', tun: () => zuruecknehmen(a.lauf_id) },
    ...(a.sprung ? [{ text: a.sprung.text, tun: sprungTun(a.sprung) }] : []),
  ]);
}

/** Schritte des Ablaufs („Eingabe gelesen“, „Befehl gewählt“ …) als ruhige Liste. */
export function Schritte({ schritte }: { schritte: { text: string }[] }) {
  if (schritte.length === 0) return null;
  return (
    <ol className="bl-schritte" aria-label="Ablauf" data-befehl-schritte>
      {schritte.map((s, i) => (
        <li key={i}>{s.text}</li>
      ))}
    </ol>
  );
}

/** Was die Prüfung verworfen hat – bleibt immer sichtbar. */
export function Verworfen({ saetze }: { saetze: string[] }) {
  if (saetze.length === 0) return null;
  return (
    <div className="hw hw--achtung bl-verworfen" data-hinweis-stufe="achtung" data-befehl-verworfen role="status">
      <strong>Nicht übernommen</strong>
      <ul>
        {saetze.map((s) => (
          <li key={s}>{s}</li>
        ))}
      </ul>
    </div>
  );
}

interface FormularEigenschaften {
  befehl: BefehlAnzeige;
  werte: Record<string, string>;
  onWerte: (werte: Record<string, string>) => void;
  /** Kennung des Formulars – der Knopf in der Fußleiste schickt es ab. */
  formId: string;
  onAbsenden: () => void;
  fehler: string | null;
}

/** Die Angaben eines Befehls: je Parameter ein Feld nach seinem Typ. Enter schickt ab. */
export function BefehlFormular({ befehl, werte, onWerte, formId, onAbsenden, fehler }: FormularEigenschaften) {
  const id = useId();
  const setzen = (name: string, wert: string) => onWerte({ ...werte, [name]: wert });
  return (
    <form
      id={formId}
      className="bl-formular"
      data-befehl-formular={befehl.kennung}
      onSubmit={(e) => {
        e.preventDefault();
        onAbsenden();
      }}
      onKeyDown={(e) => {
        // In einer Auswahl schickt Enter von sich aus nichts ab – hier schon (Tastaturbedienung).
        if (e.key === 'Enter' && e.target instanceof HTMLSelectElement && e.currentTarget.reportValidity()) {
          e.preventDefault();
          onAbsenden();
        }
      }}
    >
      <p className="bl-formular__text">{befehl.beschreibung}</p>
      {befehl.parameter.map((p, i) => {
        const feldId = `${id}-${p.name}`;
        const wert = werte[p.name] ?? '';
        return (
          <div className="feld" key={p.name}>
            <label htmlFor={feldId}>
              {p.titel}
              {!p.pflicht && p.typ !== 'tag' && <span className="bl-formular__kann"> (kann leer bleiben)</span>}
            </label>
            {p.auswahl.length > 0 ? (
              <select
                id={feldId}
                className="eingabe"
                value={wert}
                required={p.pflicht}
                autoFocus={i === 0}
                data-befehl-feld={p.name}
                onChange={(e) => setzen(p.name, e.target.value)}
              >
                <option value="">Bitte wählen …</option>
                {p.auswahl.map((a) => (
                  <option key={a.wert} value={a.wert}>
                    {a.text}
                  </option>
                ))}
              </select>
            ) : p.typ === 'tag' ? (
              <DatumFeld id={feldId} wert={wert} onWert={(w) => setzen(p.name, w)} data-befehl-feld={p.name} />
            ) : (
              <input
                id={feldId}
                className={`eingabe${p.typ === 'betrag' ? ' zahl' : ''}`}
                type="text"
                inputMode={p.typ === 'betrag' ? 'decimal' : undefined}
                placeholder={p.typ === 'betrag' ? 'z. B. 1.250,00' : undefined}
                value={wert}
                required={p.pflicht}
                autoFocus={i === 0}
                autoComplete="off"
                data-befehl-feld={p.name}
                onChange={(e) => setzen(p.name, e.target.value)}
              />
            )}
          </div>
        );
      })}
      {fehler && (
        <div className="hinweis hinweis--fehler" role="alert">
          {fehler}
        </div>
      )}
    </form>
  );
}

/** Die Vorschau eines Befehls: alt → neu, Wirkung, was dagegen spricht. Noch ist nichts geändert. */
export function VorschauKarte({ vorschau, fehler }: { vorschau: BefehlVorschau; fehler: string | null }) {
  return (
    <section className="bl-vorschau" aria-label="Vorschau" data-befehl-vorschau={vorschau.befehl}>
      <span className="etikett">Vorschau · noch nichts geändert</span>
      <h3 className="bl-vorschau__titel">{vorschau.titel}</h3>
      <dl className="bl-vorschau__zeilen">
        {vorschau.zeilen.map((z) => (
          <div key={z.titel} className="bl-vorschau__zeile">
            <dt>{z.titel}</dt>
            <dd>
              {z.alt !== null && (
                <>
                  <span className="bl-vorschau__alt">
                    <span className="nur-vorlesen">bisher: </span>
                    {z.alt}
                  </span>
                  <Pfeil />
                </>
              )}
              <span className="bl-vorschau__neu">
                <span className="nur-vorlesen">{z.alt !== null ? 'neu: ' : 'entsteht: '}</span>
                {z.neu}
              </span>
            </dd>
          </div>
        ))}
      </dl>
      {vorschau.wirkung.length > 0 && (
        <ul className="bl-vorschau__wirkung" data-befehl-wirkung>
          {vorschau.wirkung.map((w) => (
            <li key={w}>{w}</li>
          ))}
        </ul>
      )}
      {vorschau.achtung && (
        <div className="hw hw--achtung" data-hinweis-stufe="achtung" data-befehl-achtung role="status">
          {vorschau.achtung}
        </div>
      )}
      {fehler && (
        <div className="hinweis hinweis--fehler" role="alert">
          {fehler}
        </div>
      )}
    </section>
  );
}

/** Zeichen vor einer Befehlszeile: ein Winkel „hier geht es weiter“ (eigenes Zeichen, keine Systemschrift). */
export function BefehlZeichen() {
  return (
    <span className="bl-zeile__zeichen" aria-hidden="true">
      <svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" strokeWidth="3">
        <path d="M8 5l8 7-8 7" />
      </svg>
    </span>
  );
}

/** Pfeil „wird zu“ als eigenes Zeichen (kein Zeichen aus der Systemschrift). */
function Pfeil() {
  return (
    <svg className="bl-pfeil" viewBox="0 0 24 24" width="16" height="16" aria-hidden="true" fill="none" stroke="currentColor" strokeWidth="2">
      <path d="M4 12h15M13 6l6 6-6 6" />
    </svg>
  );
}

/** Zustand der Leiste, solange ein Befehl offen ist. */
export type BefehlOffen =
  | { art: 'formular'; befehl: BefehlAnzeige; werte: Record<string, string>; verworfen: string[]; schritte: { text: string }[] }
  | { art: 'vorschau'; vorschau: BefehlVorschau; verworfen: string[]; schritte: { text: string }[] };
