// Aufklappbarer Abschnitt: zu zeigt er eine Kurzzeile „▸ Titel · Status · Kennzahl“,
// auf den Inhalt. Der Zustand wird je Abschnitt auf diesem PC gemerkt (nicht in der Haushaltsdatei).
import { useEffect, useId, useRef, useState, type ReactNode } from 'react';
import { abschnittAusAdresse } from '../springen';
import { wenigerBewegung } from './bewegung';

interface Eigenschaften {
  titel: string;
  /** Kennung zum Merken (z. B. „vertrag.tilgungsplan“). Ohne Angabe wird nichts gemerkt. */
  merken?: string;
  /** Offen beim ersten Anzeigen. */
  offen?: boolean;
  /** Kurzer Zustand neben dem Titel, meist eine Pille. */
  status?: ReactNode;
  /**
   * Schritt 10 · A: Den Status nur zeigen, solange der Abschnitt zu ist – wenn der offene
   * Abschnitt dieselben Angaben selbst zeigt (sonst stünden z. B. Zähler doppelt da).
   */
  statusNurZu?: boolean;
  /** Rechts in der Kopfzeile, meist eine Kennzahl (fertiger Text aus dem Kern). */
  rechts?: ReactNode;
  /** Ein Satz unter dem Titel, nur sichtbar, wenn zu. */
  kurz?: ReactNode;
  /** Knöpfe in der Kopfzeile, die auch zugeklappt erreichbar bleiben. */
  aktionen?: ReactNode;
  /** Ohne Karte darum (z. B. innerhalb eines Dialogs). */
  flach?: boolean;
  children: ReactNode;
  merkmale?: Record<string, string>;
  /**
   * Kennung für Sprünge. Steht `&abschnitt=<kennung>` in der Adresse (Sprung mit Abschnitt),
   * ist der Abschnitt beim Aufbau offen und rückt ins Bild. Ohne Angabe wie bisher.
   */
  sprungKennung?: string;
}

const SCHLUESSEL = 'hhb-abschnitt:';
/** Dauer des weichen Zuklappens – wie `--dauer` in stil/farben-und-masse.css. */
const ZUKLAPPEN_MS = 250;

function gemerkt(merken: string | undefined): boolean | null {
  if (!merken) return null;
  try {
    const wert = window.localStorage.getItem(SCHLUESSEL + merken);
    return wert === null ? null : wert === '1';
  } catch {
    return null;
  }
}

export function Abschnitt({
  titel,
  merken,
  offen = false,
  status,
  statusNurZu = false,
  rechts,
  kurz,
  aktionen,
  flach = false,
  children,
  merkmale,
  sprungKennung,
}: Eigenschaften) {
  const [angesprungen] = useState(() => sprungKennung !== undefined && abschnittAusAdresse() === sprungKennung);
  const [auf, setAuf] = useState(() => angesprungen || (gemerkt(merken) ?? offen));
  // Schritt 10 · B2b: weich zuklappen – der Inhalt bleibt kurz stehen und verschwindet danach.
  // Für Vorleser und Tastatur ist der Abschnitt sofort zu (`aria-expanded`, `inert`).
  const [schliesst, setSchliesst] = useState(false);
  const uhr = useRef<number | null>(null);
  const inhaltId = useId();
  const ref = useRef<HTMLElement>(null);

  useEffect(
    () => () => {
      if (uhr.current !== null) window.clearTimeout(uhr.current);
    },
    [],
  );

  useEffect(() => {
    if (!angesprungen) return;
    ref.current?.scrollIntoView({ block: 'start' });
    ref.current?.querySelector<HTMLElement>('.abschnitt__knopf')?.focus({ preventScroll: true });
  }, [angesprungen]);

  const umschalten = () => {
    const neu = !auf;
    if (uhr.current !== null) window.clearTimeout(uhr.current);
    if (!neu && !wenigerBewegung()) {
      // So lange wie `--dauer` (stil/bewegung.css › zuklappen).
      setSchliesst(true);
      uhr.current = window.setTimeout(() => setSchliesst(false), ZUKLAPPEN_MS);
    } else {
      setSchliesst(false);
    }
    setAuf(neu);
    if (merken) {
      try {
        window.localStorage.setItem(SCHLUESSEL + merken, neu ? '1' : '0');
      } catch {
        // Ohne Speicher bleibt der Zustand nur bis zum nächsten Öffnen.
      }
    }
  };

  return (
    <section
      ref={ref}
      className={`${flach ? '' : 'karte '}abschnitt${auf ? ' abschnitt--auf' : ''}${schliesst ? ' abschnitt--schliesst' : ''}`}
      data-abschnitt-kennung={sprungKennung}
      {...merkmale}
    >
      <div className="abschnitt__kopf">
        <button type="button" className="abschnitt__knopf" aria-expanded={auf} aria-controls={inhaltId} onClick={umschalten}>
          <span className="abschnitt__pfeil" aria-hidden="true">
            ▸
          </span>
          <span className="abschnitt__titel">{titel}</span>
          {status && !(statusNurZu && auf) && <span className="abschnitt__status">{status}</span>}
          {!auf && kurz && <span className="abschnitt__kurz">{kurz}</span>}
          {rechts && <span className="abschnitt__rechts">{rechts}</span>}
        </button>
        {aktionen && <div className="abschnitt__aktionen">{aktionen}</div>}
      </div>
      <div id={inhaltId} className="abschnitt__inhalt" hidden={!auf && !schliesst} inert={schliesst}>
        {(auf || schliesst) && children}
      </div>
    </section>
  );
}
