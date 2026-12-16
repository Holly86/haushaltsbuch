import { springen } from '../springen';
import { Abschnitt } from '../teile/Abschnitt';
import type { Sprung } from '../vertrag/aufgaben';
import type { PunktGruppe } from '../vertrag/abschluss';

export function SprungKnopf({ sprung, klein = false }: { sprung: Sprung; klein?: boolean }) {
  return (
    <button
      type="button"
      className={klein ? 'knopf knopf--klein' : 'knopf'}
      onClick={() => springen({ seite: sprung.seite, reiter: sprung.reiter, id: sprung.id })}
    >
      {sprung.text} →
    </button>
  );
}

interface Eigenschaften {
  gruppen: PunktGruppe[];
  /** Darf geändert werden (z. B. „Kein Beleg nötig“)? Nicht im abgeschlossenen Monat. */
  aendern: boolean;
  onKeinBeleg: (umsatzId: number) => void;
}

/**
 * Offene Punkte des Monats als aufklappbarer Abschnitt; darin je Art eine Gruppe, die zu eine Kurzzeile
 * mit Anzahl und Sprung zeigt. Gruppen ohne offene Punkte stehen kurz darunter.
 */
export function OffenePunkte({ gruppen, aendern, onKeinBeleg }: Eigenschaften) {
  const offen = gruppen.filter((g) => g.anzahl > 0);
  const erledigt = gruppen.filter((g) => g.anzahl === 0);
  return (
    <Abschnitt
      titel="Offene Punkte"
      offen
      merken="abschluss.offene-punkte"
      status={offen.length === 0 ? <span className="pille pille--gut">nichts offen</span> : undefined}
      merkmale={{ 'aria-label': 'Offene Punkte' }}
    >
      {offen.length === 0 && <p className="karte__leer">In diesem Monat ist nichts mehr offen.</p>}
      {offen.map((g) => (
        <Abschnitt
          key={g.kennung}
          flach
          titel={g.titel}
          merken={`abschluss.gruppe.${g.kennung}`}
          status={<span className="pille pille--neutral">{g.anzahl}</span>}
          kurz={g.erklaerung}
          aktionen={g.sprung ? <SprungKnopf sprung={g.sprung} klein /> : undefined}
          merkmale={{ 'data-abschluss-gruppe': g.kennung }}
        >
          <p className="abschluss-gruppe__erklaerung abschluss-gruppe__erklaerung--auf">{g.erklaerung}</p>
          <ul className="abschluss-gruppe__liste">
            {g.punkte.map((p, i) => (
              <li key={p.umsatz_id ?? `${g.kennung}-${i}`} className="abschluss-punkt">
                <span className="abschluss-punkt__text">{p.text}</span>
                <span className="abschluss-punkt__zusatz">{p.zusatz}</span>
                <span className="zahl rechts abschluss-punkt__betrag">{p.betrag?.text ?? ''}</span>
                <span className="abschluss-punkt__knoepfe">
                  {aendern && g.kennung === 'belege' && p.umsatz_id !== null && (
                    <button type="button" className="knopf knopf--klein" onClick={() => onKeinBeleg(p.umsatz_id as number)}>
                      Kein Beleg nötig
                    </button>
                  )}
                  {p.sprung && (
                    <button
                      type="button"
                      className="knopf knopf--klein knopf--text knopf--weiter"
                      aria-label={`${p.sprung.text}: ${p.text}`}
                      title={p.sprung.text}
                      onClick={() => p.sprung && springen({ seite: p.sprung.seite, reiter: p.sprung.reiter, id: p.sprung.id })}
                    >
                      →
                    </button>
                  )}
                </span>
              </li>
            ))}
          </ul>
          {g.weitere && <p className="abschluss-gruppe__weitere">{g.weitere}</p>}
        </Abschnitt>
      ))}
      {erledigt.length > 0 && (
        <p className="abschluss-gruppe__erledigt">
          <span aria-hidden="true">✓ </span>
          Nichts offen bei: {erledigt.map((g) => g.titel).join(' · ')}
        </p>
      )}
    </Abschnitt>
  );
}
