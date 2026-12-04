// Die Abfrage als änderbare Filter-Chips über dem Diagramm: Was (Kennzahl), Aufteilung, zweite
// Aufteilung im Verlauf, Kategorien und Text. Zeitraum, Konto und Person stehen in der Kopfleiste.
// Die Texte der Chips kommen aus dem Kern (Ergebnis › chips, Seite › Auswahllisten).
import { useId } from 'react';
import type { Abfrage, AuswertungErgebnis, AuswertungGruppe, AuswertungKennzahl, AuswertungSeite } from '../vertrag/auswertung';

interface Eigenschaften {
  seite: AuswertungSeite;
  ergebnis: AuswertungErgebnis;
  onAendern: (neu: Abfrage) => void;
  /** Konto und Person: im schmalen Fenster hier statt in der Kopfleiste (dort ist kein Platz). */
  onKonto: (konto: number | null) => void;
  onPerson: (person: string) => void;
}

export function Filter({ seite, ergebnis, onAendern, onKonto, onPerson }: Eigenschaften) {
  const id = useId();
  const a = ergebnis.abfrage;
  const kategorien = ergebnis.chips.filter((c) => c.feld === 'kategorie');
  const text = ergebnis.chips.find((c) => c.feld === 'text');
  const schlagwoerter = ergebnis.chips.filter((c) => c.feld === 'schlagwort');
  const vorjahrChip = ergebnis.chips.find((c) => c.feld === 'vorjahr');
  const gewaehlteSw = a.schlagwoerter ?? [];
  const imVerlauf = a.gruppe === 'monat' || a.gruppe === 'woche';
  const neu = (teil: Partial<Abfrage>) => onAendern({ ...a, ...teil });
  return (
    <div className="aw-filter" role="group" aria-label="Filter der Auswertung" data-filter-chips>
      <label className="aw-chip" htmlFor={`${id}-k`}>
        <span className="aw-chip__name">Was</span>
        <select
          id={`${id}-k`}
          className="auswahl aw-chip__wahl"
          value={a.kennzahl}
          onChange={(e) => neu({ kennzahl: e.target.value as AuswertungKennzahl, darstellung: null })}
        >
          {seite.kennzahlen.map((k) => (
            <option key={k.wert} value={k.wert}>
              {k.text}
            </option>
          ))}
        </select>
      </label>
      <label className="aw-chip" htmlFor={`${id}-g`}>
        <span className="aw-chip__name">Aufteilung</span>
        <select
          id={`${id}-g`}
          className="auswahl aw-chip__wahl"
          value={a.gruppe}
          onChange={(e) => {
            const gruppe = e.target.value as AuswertungGruppe;
            neu({ gruppe, aufteilung: gruppe === 'monat' || gruppe === 'woche' ? a.aufteilung : null, darstellung: null });
          }}
        >
          {seite.gruppen.map((g) => (
            <option key={g.wert} value={g.wert}>
              {g.text}
            </option>
          ))}
        </select>
      </label>
      {imVerlauf && (
        <label className="aw-chip" htmlFor={`${id}-a`}>
          <span className="aw-chip__name">Dazu</span>
          <select
            id={`${id}-a`}
            className="auswahl aw-chip__wahl"
            value={a.aufteilung ?? ''}
            onChange={(e) => neu({ aufteilung: (e.target.value || null) as AuswertungGruppe | null, darstellung: null })}
          >
            {seite.aufteilungen.map((g) => (
              <option key={g.wert} value={g.wert}>
                {g.text}
              </option>
            ))}
          </select>
        </label>
      )}
      <label className="aw-chip aw-nur-schmal" htmlFor={`${id}-konto`}>
        <span className="aw-chip__name">Konto</span>
        <select
          id={`${id}-konto`}
          className="auswahl aw-chip__wahl"
          value={a.konto === null ? '' : String(a.konto)}
          onChange={(e) => onKonto(e.target.value ? Number(e.target.value) : null)}
        >
          {seite.konten.map((k) => (
            <option key={k.wert} value={k.wert}>
              {k.text}
            </option>
          ))}
        </select>
      </label>
      {seite.personen.length > 1 && (
        <label className="aw-chip aw-nur-schmal" htmlFor={`${id}-person`}>
          <span className="aw-chip__name">Person</span>
          <select id={`${id}-person`} className="auswahl aw-chip__wahl" value={a.person} onChange={(e) => onPerson(e.target.value)}>
            {seite.personen.map((p) => (
              <option key={p.wert} value={p.wert}>
                {p.text}
              </option>
            ))}
          </select>
        </label>
      )}
      {kategorien.map((c) => (
        <span key={c.wert} className="aw-chip aw-chip--fest">
          {c.text}
          <button
            type="button"
            className="aw-chip__weg"
            aria-label={`${c.text} entfernen`}
            title="Entfernen"
            onClick={() => neu({ kategorien: a.kategorien.filter((k) => k !== c.wert) })}
          >
            ×
          </button>
        </span>
      ))}
      {a.kennzahl !== 'kontostand' && (
        <label className="aw-chip" htmlFor={`${id}-plus`}>
          <span className="aw-chip__name">+ Kategorie</span>
          <select
            id={`${id}-plus`}
            className="auswahl aw-chip__wahl"
            value=""
            onChange={(e) => e.target.value && neu({ kategorien: [...a.kategorien, e.target.value] })}
          >
            <option value="">wählen …</option>
            {ergebnis.kategorie_auswahl
              .filter((k) => !a.kategorien.includes(k.wert))
              .map((k) => (
                <option key={k.wert} value={k.wert}>
                  {k.text}
                </option>
              ))}
          </select>
        </label>
      )}
      {schlagwoerter.map((c) => (
        <span key={`sw-${c.wert}`} className="aw-chip aw-chip--fest" data-chip-schlagwort={c.wert}>
          {c.text}
          <button
            type="button"
            className="aw-chip__weg"
            aria-label={`${c.text} entfernen`}
            title="Entfernen"
            onClick={() => neu({ schlagwoerter: gewaehlteSw.filter((k) => k !== c.wert) })}
          >
            ×
          </button>
        </span>
      ))}
      {a.kennzahl !== 'kontostand' && (seite.schlagwoerter ?? []).length > 1 && (
        <label className="aw-chip" htmlFor={`${id}-sw`}>
          <span className="aw-chip__name">+ Schlagwort</span>
          <select
            id={`${id}-sw`}
            className="auswahl aw-chip__wahl"
            value=""
            data-plus-schlagwort
            onChange={(e) => e.target.value && neu({ schlagwoerter: [...gewaehlteSw, e.target.value] })}
          >
            <option value="">wählen …</option>
            {(seite.schlagwoerter ?? [])
              .filter((k) => !gewaehlteSw.includes(k.wert))
              .map((k) => (
                <option key={k.wert} value={k.wert}>
                  {k.text}
                </option>
              ))}
          </select>
        </label>
      )}
      {/* Schritt 8 · S: Vorjahresvergleich – zweite Reihe mit demselben Zeitraum ein Jahr früher. */}
      <button
        type="button"
        className="aw-chip aw-chip--schalter"
        aria-pressed={Boolean(a.vorjahr)}
        data-vorjahr
        title={a.aufteilung ? 'Mit einer zweiten Aufteilung gibt es keinen Vorjahresvergleich.' : undefined}
        disabled={Boolean(a.aufteilung)}
        onClick={() => neu({ vorjahr: !a.vorjahr, darstellung: null })}
      >
        <span aria-hidden="true">{a.vorjahr ? '☑' : '☐'}</span> {vorjahrChip ? vorjahrChip.text : 'mit Vorjahr'}
      </button>
      {text && (
        <span className="aw-chip aw-chip--fest">
          {text.text}
          <button type="button" className="aw-chip__weg" aria-label={`${text.text} entfernen`} title="Entfernen" onClick={() => neu({ text: '' })}>
            ×
          </button>
        </span>
      )}
    </div>
  );
}
