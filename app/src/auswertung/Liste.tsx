// Liste der Segmente (zum Ring und für Balken ohne Zeitachse): Farbe, Name, Anteil, Betrag aus dem
// Kern. Eine Zeile öffnet die Buchungen; „▸“ klappt eine Kategorie in Unterkategorien auf.
import type { CSSProperties } from 'react';
import type { Wert } from '../vertrag/auswertung';
import { type DiagrammEigenschaften, differenzZu, einzelnVorlaeufig, spaltenFarbe, reihenFarbe } from './gemeinsam';

function Betrag({ w, pille }: { w: Wert; pille: boolean }) {
  return (
    <span className="aw-liste__betrag">
      <span className="zahl" data-kennzahl={w.kennzahl.schluessel}>
        {w.kennzahl.betrag.text}
      </span>
      {pille && w.vorlaeufig && <span className="pille pille--achtung aw-liste__pille">vorläufig</span>}
    </span>
  );
}

/** Balken in der Zeile (nur Breite in Prozent der größten Höhe; der Text daneben kommt aus dem Kern). */
function Strecke({ w, max, min, farbe, pille }: { w: Wert; max: number; min: number; farbe: string; pille: boolean }) {
  const spanne = Math.max(1, max - Math.min(0, min));
  const null_ = (-Math.min(0, min) / spanne) * 100;
  const breite = (Math.abs(w.hoehe) / spanne) * 100;
  const links = w.hoehe < 0 ? null_ - breite : null_;
  return (
    <span className="aw-liste__strecke dg" aria-hidden="true">
      {min < 0 && <span className="aw-liste__null" style={{ left: `${null_}%` }} />}
      <span
        className={`dg-balken aw-liste__balken${pille && w.vorlaeufig ? ' aw-liste__balken--vorlaeufig' : ''}`}
        style={{ left: `${links}%`, width: `${breite}%`, '--dg-balken': farbe } as CSSProperties}
      />
    </span>
  );
}

export function Liste({ ergebnis, onWert, offen, onUmschalten, mitBalken }: DiagrammEigenschaften & { mitBalken?: boolean }) {
  const { spalten, reihen, skala } = ergebnis;
  const mehrere = reihen.length > 1;
  const pille = einzelnVorlaeufig(ergebnis);
  return (
    <ul className={`aw-liste${mitBalken ? ' aw-liste--balken' : ''}`} aria-label={`${ergebnis.titel} – Werte`}>
      {spalten.map((s, i) => {
        const auf = offen?.has(s.schluessel) ?? false;
        return (
          <li key={s.schluessel}>
            <div className="aw-liste__zeile">
              {s.unter.length > 0 && onUmschalten ? (
                <button
                  type="button"
                  className="aw-liste__auf"
                  aria-expanded={auf}
                  aria-label={`${s.text}: ${s.schluessel.startsWith('uebrige') ? 'einzeln' : 'Unterkategorien'} ${auf ? 'zuklappen' : 'aufklappen'}`}
                  onClick={() => onUmschalten(s.schluessel)}
                >
                  {auf ? '▾' : '▸'}
                </button>
              ) : (
                <span className="aw-liste__auf aw-liste__auf--leer" aria-hidden="true" />
              )}
              {reihen.map((r) => {
                const w = r.werte[i];
                if (!w) return null;
                const farbe = mehrere ? reihenFarbe(r, reihen.length) : spaltenFarbe(s);
                const text = mehrere ? `${s.text} · ${r.name}` : s.text;
                return (
                  <button
                    key={r.schluessel}
                    type="button"
                    className="aw-liste__wert"
                    data-spalte={s.schluessel}
                    onClick={() => onWert({ spalte: s.schluessel, reihe: mehrere ? r.schluessel : '', wert: w, text })}
                  >
                    <span className="aw-liste__farbe" style={{ background: farbe }} aria-hidden="true" />
                    <span className="aw-liste__name">
                      {s.text}
                      {mehrere && <span className="aw-liste__reihe"> · {r.name}</span>}
                    </span>
                    {mitBalken && <Strecke pille={pille} w={w} max={skala.max} min={skala.min} farbe={farbe} />}
                    {w.anteil && <span className="aw-liste__anteil">{w.anteil}</span>}
                    <Betrag w={w} pille={pille} />
                    {(() => {
                      // Schritt 8 · S: Differenz zum Vorjahr an der Vorjahreszeile.
                      const d = differenzZu(ergebnis, r.schluessel, i);
                      return d ? (
                        <span className="aw-liste__differenz">
                          Differenz{' '}
                          <span className="zahl" data-kennzahl={d.schluessel}>
                            {d.betrag.text}
                          </span>
                        </span>
                      ) : null;
                    })()}
                  </button>
                );
              })}
            </div>
            {auf && (
              <ul className="aw-liste__unter">
                {s.unter.map((u) => (
                  <li key={u.schluessel}>
                    <button
                      type="button"
                      className="aw-liste__wert"
                      data-spalte={u.schluessel}
                      onClick={() => onWert({ spalte: u.schluessel, reihe: '', wert: u.wert, text: `${s.text} › ${u.text}` })}
                    >
                      <span className="aw-liste__farbe aw-liste__farbe--unter" style={{ background: spaltenFarbe(s) }} aria-hidden="true" />
                      <span className="aw-liste__name">{u.text}</span>
                      {u.wert.anteil && <span className="aw-liste__anteil">{u.wert.anteil}</span>}
                      <Betrag w={u.wert} pille={pille} />
                    </button>
                  </li>
                ))}
              </ul>
            )}
          </li>
        );
      })}
    </ul>
  );
}
