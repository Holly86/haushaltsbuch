// Tabelle: jede Zahl des Ergebnisses als Text aus dem Kern. Zeile = Spalte des Ergebnisses,
// je Reihe eine Zelle; ein Klick auf einen Betrag öffnet die Buchungen dazu.
import { Fragment } from 'react';
import type { Kennzahl } from '../vertrag';
import type { AuswertungGruppe, Wert } from '../vertrag/auswertung';
import { type DiagrammEigenschaften, differenzZu, einzelnVorlaeufig } from './gemeinsam';

const KOPF: Record<AuswertungGruppe, string> = {
  gesamt: '',
  kategorie: 'Kategorie',
  unterkategorie: 'Unterkategorie',
  monat: 'Monat',
  woche: 'Woche',
  gegenpartei: 'Gegenpartei',
  konto: 'Konto',
  person: 'Person',
  schlagwort: 'Schlagwort',
};

/** Schritt 8 · S: Differenz zum Vorjahr; ein Klick zeigt den Rechenweg. */
function Differenz({ k, onRechenweg }: { k: Kennzahl | null; onRechenweg?: (k: Kennzahl) => void }) {
  if (!k) return <td className="rechts leise">–</td>;
  const zahl = (
    <span className="zahl" data-kennzahl={k.schluessel}>
      {k.betrag.text}
    </span>
  );
  return (
    <td className="rechts aw-tabelle__differenz">
      {onRechenweg ? (
        <button type="button" className="aw-tabelle__wert" title="Wie gerechnet?" aria-label={`${k.titel}: ${k.betrag.text} – Wie gerechnet?`} onClick={() => onRechenweg(k)}>
          {zahl}
        </button>
      ) : (
        zahl
      )}
    </td>
  );
}

function Zelle({ w, onKlick, pille }: { w: Wert | null; onKlick: () => void; pille: boolean }) {
  if (!w) return <td className="rechts leise">–</td>;
  return (
    <td className="rechts">
      <button type="button" className="aw-tabelle__wert" onClick={onKlick} title={w.anzahl_text || undefined}>
        <span className="zahl" data-kennzahl={w.kennzahl.schluessel}>
          {w.kennzahl.betrag.text}
        </span>
        {pille && w.vorlaeufig && <span className="pille pille--achtung aw-liste__pille">vorläufig</span>}
      </button>
    </td>
  );
}

export function Tabelle({ ergebnis, onWert, offen, onUmschalten, onRechenweg }: DiagrammEigenschaften) {
  const { spalten, reihen } = ergebnis;
  const mehrere = reihen.length > 1;
  const mitAnteil = !ergebnis.zeitachse && !mehrere;
  const pille = einzelnVorlaeufig(ergebnis);
  return (
    <div className="schiebekasten">
      <table className="aw-tabelle">
        <thead>
          <tr>
            <th scope="col">{KOPF[ergebnis.abfrage.gruppe] || 'Zeitraum'}</th>
            {reihen.map((r) => (
              <Fragment key={r.schluessel}>
                <th scope="col" className="rechts">
                  {r.name}
                </th>
                {r.art === 'vorjahr' && ergebnis.vorjahr && (
                  <th scope="col" className="rechts">
                    {reihen.length > 2 ? `Differenz ${r.name.replace(/ · Vorjahr$/, '')}` : 'Differenz'}
                  </th>
                )}
              </Fragment>
            ))}
            {mitAnteil && (
              <th scope="col" className="rechts">
                Anteil
              </th>
            )}
          </tr>
        </thead>
        <tbody>
          {spalten.map((s, i) => {
            const auf = offen?.has(s.schluessel) ?? false;
            return (
              <Fragment key={s.schluessel}>
                <tr>
                  <th scope="row">
                    {s.unter.length > 0 && onUmschalten ? (
                      <button type="button" className="aw-tabelle__auf" aria-expanded={auf} onClick={() => onUmschalten(s.schluessel)}>
                        <span aria-hidden="true">{auf ? '▾' : '▸'} </span>
                        {s.text}
                      </button>
                    ) : (
                      s.text
                    )}
                  </th>
                  {reihen.map((r) => {
                    const w = r.werte[i] ?? null;
                    return (
                      <Fragment key={r.schluessel}>
                        <Zelle
                          pille={pille}
                          w={w}
                          onKlick={() => w && onWert({ spalte: s.schluessel, reihe: mehrere ? r.schluessel : '', wert: w, text: mehrere ? `${s.text} · ${r.name}` : s.text })}
                        />
                        {r.art === 'vorjahr' && ergebnis.vorjahr && <Differenz k={differenzZu(ergebnis, r.schluessel, i)} onRechenweg={onRechenweg} />}
                      </Fragment>
                    );
                  })}
                  {mitAnteil && <td className="rechts leise">{reihen[0]?.werte[i]?.anteil ?? ''}</td>}
                </tr>
                {auf &&
                  s.unter.map((u) => (
                    <tr key={u.schluessel} className="aw-tabelle__unter">
                      <th scope="row">{u.text}</th>
                      <Zelle pille={pille} w={u.wert} onKlick={() => onWert({ spalte: u.schluessel, reihe: '', wert: u.wert, text: `${s.text} › ${u.text}` })} />
                      {mitAnteil && <td className="rechts leise">{u.wert.anteil ?? ''}</td>}
                    </tr>
                  ))}
              </Fragment>
            );
          })}
        </tbody>
        {/* Schritt 10 · A: Bei nur einer Zeile (z. B. „Gesamt“) wäre die Summe dieselbe Zahl noch einmal. */}
        {(ergebnis.summe || ergebnis.weitere.length > 0) && ergebnis.abfrage.kennzahl !== 'kontostand' && spalten.length > 1 && (
          <tfoot>
            <tr>
              <th scope="row">Summe</th>
              {ergebnis.abfrage.kennzahl === 'einnahmen_ausgaben'
                ? ergebnis.weitere.slice(0, 2).map((k) => (
                    <td key={k.schluessel} className="rechts">
                      <span className="zahl" data-kennzahl={k.schluessel}>
                        {k.betrag.text}
                      </span>
                    </td>
                  ))
                : ergebnis.summe && (
                    <td className="rechts" colSpan={reihen.length + (ergebnis.vorjahr ? reihen.filter((r) => r.art === 'vorjahr').length : 0)}>
                      <span className="zahl" data-kennzahl={ergebnis.summe.schluessel}>
                        {ergebnis.summe.betrag.text}
                      </span>
                    </td>
                  )}
              {mitAnteil && <td />}
            </tr>
          </tfoot>
        )}
      </table>
    </div>
  );
}
