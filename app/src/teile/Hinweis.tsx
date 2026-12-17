// Schritt 10 · A: Der eine Baustein für Hinweise – drei Stufen, überall gleich.
//
//   <Hinweis stufe="achtung">…</Hinweis>
//     Warnung, „vorläufig“, Abweichung. Bleibt immer sichtbar und lässt sich nie ausblenden.
//   <Hinweis kennung="auswertung.zeitraum_laeuft" mehr={…}>Kurzer Satz.</Hinweis>
//     Hinweis in einer Zeile. „Mehr“ klappt die Einzelheiten auf; „Verstanden“ blendet ihn in
//     diesem Haushalt dauerhaft aus (Schlüssel aus `kern::hinweise::VERZEICHNIS`). Die Einstellung
//     „Erklärungen und Hinweise zeigen“ (System › Haushalt) gilt für alle: immer / nur neue / nie.
//     Ohne `kennung` bleibt der Hinweis stehen (z. B. wenn er einen nächsten Schritt anbietet).
//   Erklärung: steht nur hinter „?“ – dafür gibt es `teile/Hilfe.tsx`.
//
// Mehrere Hinweise an einer Stelle gehören in <Hinweise>: Es zeigt den ersten und „n weitere“.
// Farben und Abstände kommen nur aus Variablen (`stil/bausteine.css`, Abschnitt „Hinweise“).
import { ausblenden } from './bewegung';
import { Children, isValidElement, useId, useState, type ReactElement, type ReactNode } from 'react';
import { useOberflaeche } from './Oberflaeche';

interface Eigenschaften {
  /** „achtung“ bleibt immer; „hinweis“ (Standard) ist die einzeilige Stufe. */
  stufe?: 'achtung' | 'hinweis';
  /** Schlüssel zum Ausblenden mit „Verstanden“. Bei „achtung“ ohne Wirkung. */
  kennung?: string;
  /** Fett vor dem Satz, z. B. „Vorläufig“. */
  titel?: ReactNode;
  /** Einzelheiten hinter „Mehr“. */
  mehr?: ReactNode;
  /** Knöpfe rechts in der Zeile (z. B. ein Sprung „→“). */
  aktion?: ReactNode;
  /** Für Vorleser: „status“ (Standard) oder „alert“ bei Achtung, die sofort gehört werden soll. */
  rolle?: 'status' | 'alert' | 'note';
  merkmale?: Record<string, string>;
  children: ReactNode;
}

export function Hinweis({ stufe = 'hinweis', kennung, titel, mehr, aktion, rolle, merkmale, children }: Eigenschaften) {
  const o = useOberflaeche();
  const [auf, setAuf] = useState(false);
  const mehrId = useId();
  const achtung = stufe === 'achtung';

  if (!achtung && kennung && !o.hinweisSichtbar(kennung)) return null;

  return (
    <div
      className={`hw hw--${stufe}${auf ? ' hw--auf' : ''}`}
      role={rolle ?? (achtung ? 'status' : 'note')}
      data-hinweis={kennung ?? stufe}
      data-hinweis-stufe={stufe}
      {...merkmale}
    >
      <div className="hw__zeile">
        <span className="hw__zeichen" aria-hidden="true">
          {achtung ? '!' : 'i'}
        </span>
        <span className="hw__text">
          {achtung && <span className="nur-vorlesen">Achtung: </span>}
          {titel && <strong className="hw__titel">{titel} </strong>}
          {children}
        </span>
        <span className="hw__knoepfe">
          {aktion}
          {mehr && (
            <button type="button" className="hw__knopf" aria-expanded={auf} aria-controls={mehrId} onClick={() => setAuf((a) => !a)}>
              {auf ? 'Weniger' : 'Mehr'}
            </button>
          )}
          {!achtung && kennung && o.ausblendbar && (
            <button
              type="button"
              className="hw__knopf"
              title="Diesen Hinweis nicht mehr zeigen. Wieder einblenden: System › Haushalt."
              onClick={(ereignis) => ausblenden(ereignis.currentTarget.closest('.hw'), () => o.verstanden(kennung))}
              data-hinweis-verstanden
            >
              Verstanden
            </button>
          )}
        </span>
      </div>
      {mehr && (
        <div id={mehrId} className="hw__mehr" hidden={!auf}>
          {auf && mehr}
        </div>
      )}
    </div>
  );
}

/**
 * Mehrere Hinweise an einer Stelle: Achtung steht immer ganz da; von den übrigen sichtbaren steht
 * der erste da, die anderen hinter „n weitere Hinweise“. So bleibt es bei einer Zeile.
 */
export function Hinweise({ children, merkmale }: { children: ReactNode; merkmale?: Record<string, string> }) {
  const o = useOberflaeche();
  const [alle, setAlle] = useState(false);
  const elemente = Children.toArray(children).filter(isValidElement) as ReactElement<Eigenschaften>[];
  const achtung = elemente.filter((e) => e.props.stufe === 'achtung');
  const uebrige = elemente.filter((e) => e.props.stufe !== 'achtung' && (!e.props.kennung || o.hinweisSichtbar(e.props.kennung)));
  if (achtung.length + uebrige.length === 0) return null;
  const immer = o.stand?.hinweise.modus === 'immer';
  const gezeigt = alle || immer ? uebrige : uebrige.slice(0, 1);
  const rest = uebrige.length - gezeigt.length;
  return (
    <div className="hw-stapel" {...merkmale}>
      {achtung}
      {gezeigt}
      {(rest > 0 || (alle && uebrige.length > 1 && !immer)) && (
        <button type="button" className="hw-stapel__mehr" aria-expanded={alle} onClick={() => setAlle((a) => !a)} data-hinweise-weitere>
          {alle ? 'Weniger Hinweise' : rest === 1 ? '1 weiterer Hinweis' : `${rest} weitere Hinweise`}
        </button>
      )}
    </div>
  );
}
