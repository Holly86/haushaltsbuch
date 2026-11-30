import { springen } from '../springen';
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

/** Offene Punkte des Monats, je Art getrennt. Gruppen ohne offene Punkte stehen kurz darunter. */
export function OffenePunkte({ gruppen, aendern, onKeinBeleg }: Eigenschaften) {
  const offen = gruppen.filter((g) => g.anzahl > 0);
  const erledigt = gruppen.filter((g) => g.anzahl === 0);
  return (
    <section className="karte" aria-labelledby="abschluss-punkte">
      <div className="karte__kopf">
        <h2 className="karte__titel" id="abschluss-punkte">
          Offene Punkte
        </h2>
      </div>
      {offen.length === 0 && <p className="karte__leer">In diesem Monat ist nichts mehr offen.</p>}
      {offen.map((g) => (
        <div key={g.kennung} className="abschluss-gruppe" data-abschluss-gruppe={g.kennung}>
          <div className="abschluss-gruppe__kopf">
            <h3 className="abschluss-gruppe__titel">
              {g.titel} <span className="pille pille--neutral">{g.anzahl}</span>
            </h3>
            <span className="abschluss-gruppe__erklaerung">{g.erklaerung}</span>
            {g.sprung && <SprungKnopf sprung={g.sprung} klein />}
          </div>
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
                      className="knopf knopf--klein"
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
        </div>
      ))}
      {erledigt.length > 0 && (
        <p className="abschluss-gruppe__erledigt">
          <span aria-hidden="true">✓ </span>
          Nichts offen bei: {erledigt.map((g) => g.titel).join(' · ')}
        </p>
      )}
    </section>
  );
}
