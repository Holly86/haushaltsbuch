// Aufklappbarer Abschnitt (Vorlage KITTEN): zu zeigt er eine Kurzzeile „▸ Titel · Status · Kennzahl“,
// auf den Inhalt. Der Zustand wird je Abschnitt auf diesem PC gemerkt (nicht in der Haushaltsdatei).
import { useId, useState, type ReactNode } from 'react';

interface Eigenschaften {
  titel: string;
  /** Kennung zum Merken (z. B. „vertrag.tilgungsplan“). Ohne Angabe wird nichts gemerkt. */
  merken?: string;
  /** Offen beim ersten Anzeigen. */
  offen?: boolean;
  /** Kurzer Zustand neben dem Titel, meist eine Pille. */
  status?: ReactNode;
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
}

const SCHLUESSEL = 'hhb-abschnitt:';

function gemerkt(merken: string | undefined): boolean | null {
  if (!merken) return null;
  try {
    const wert = window.localStorage.getItem(SCHLUESSEL + merken);
    return wert === null ? null : wert === '1';
  } catch {
    return null;
  }
}

export function Abschnitt({ titel, merken, offen = false, status, rechts, kurz, aktionen, flach = false, children, merkmale }: Eigenschaften) {
  const [auf, setAuf] = useState(() => gemerkt(merken) ?? offen);
  const inhaltId = useId();

  const umschalten = () => {
    const neu = !auf;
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
    <section className={`${flach ? '' : 'karte '}abschnitt${auf ? ' abschnitt--auf' : ''}`} {...merkmale}>
      <div className="abschnitt__kopf">
        <button type="button" className="abschnitt__knopf" aria-expanded={auf} aria-controls={inhaltId} onClick={umschalten}>
          <span className="abschnitt__pfeil" aria-hidden="true">
            ▸
          </span>
          <span className="abschnitt__titel">{titel}</span>
          {status && <span className="abschnitt__status">{status}</span>}
          {!auf && kurz && <span className="abschnitt__kurz">{kurz}</span>}
          {rechts && <span className="abschnitt__rechts">{rechts}</span>}
        </button>
        {aktionen && <div className="abschnitt__aktionen">{aktionen}</div>}
      </div>
      <div id={inhaltId} className="abschnitt__inhalt" hidden={!auf}>
        {auf && children}
      </div>
    </section>
  );
}
