// Tabelle: jede Zahl des Ergebnisses als Text aus dem Kern. Zeile = Spalte des Ergebnisses,
// je Reihe eine Zelle; ein Klick auf einen Betrag öffnet die Buchungen dazu.
import { Fragment } from 'react';
import type { AuswertungGruppe, Wert } from '../vertrag/auswertung';
import { type DiagrammEigenschaften, einzelnVorlaeufig } from './gemeinsam';

const KOPF: Record<AuswertungGruppe, string> = {
  gesamt: '',
  kategorie: 'Kategorie',
  unterkategorie: 'Unterkategorie',
  monat: 'Monat',
  woche: 'Woche',
  gegenpartei: 'Gegenpartei',
  konto: 'Konto',
  person: 'Person',
};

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

export function Tabelle({ ergebnis, onWert, offen, onUmschalten }: DiagrammEigenschaften) {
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
              <th key={r.schluessel} scope="col" className="rechts">
                {r.name}
              </th>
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
                      <Zelle
                        key={r.schluessel}
                        pille={pille}
                        w={w}
                        onKlick={() => w && onWert({ spalte: s.schluessel, reihe: mehrere ? r.schluessel : '', wert: w, text: mehrere ? `${s.text} · ${r.name}` : s.text })}
                      />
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
        {(ergebnis.summe || ergebnis.weitere.length > 0) && ergebnis.abfrage.kennzahl !== 'kontostand' && (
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
                    <td className="rechts" colSpan={reihen.length}>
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
