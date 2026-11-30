import type { BuchungenAnsicht, BuchungsAnfrage } from '../vertrag/buchungen';

interface Eigenschaften {
  ansicht: BuchungenAnsicht;
  anfrage: BuchungsAnfrage;
  /** Was gerade im Suchfeld steht (wirkt kurz verzögert). */
  text: string;
  onText: (text: string) => void;
  onFilter: (teil: Partial<BuchungsAnfrage>) => void;
}

/** Filter über der Liste: Zeitraum (Monat vor/zurück), Konto, Person, Kategorie, Text. */
export function Filterleiste({ ansicht, anfrage, text, onText, onFilter }: Eigenschaften) {
  return (
    <div className="bu-filter" role="search" aria-label="Buchungen filtern">
      <div className="bu-filter__feld">
        <label htmlFor="bu-monat">Zeitraum</label>
        <div className="bu-monat">
          <button
            type="button"
            className="knopf"
            aria-label="Vormonat"
            title="Vormonat"
            disabled={!ansicht.vorheriger}
            onClick={() => onFilter({ monat: ansicht.vorheriger })}
          >
            ‹
          </button>
          <select
            id="bu-monat"
            className="auswahl"
            value={ansicht.monat}
            onChange={(e) => onFilter({ monat: e.target.value })}
          >
            {ansicht.monate.map((m) => (
              <option key={m.wert} value={m.wert}>
                {m.text}
              </option>
            ))}
          </select>
          <button
            type="button"
            className="knopf"
            aria-label="Nächster Monat"
            title="Nächster Monat"
            disabled={!ansicht.naechster}
            onClick={() => onFilter({ monat: ansicht.naechster })}
          >
            ›
          </button>
        </div>
      </div>
      <label className="bu-filter__feld">
        Konto
        <select
          className="auswahl"
          value={anfrage.konto === null ? '' : String(anfrage.konto)}
          onChange={(e) => onFilter({ konto: e.target.value === '' ? null : Number(e.target.value) })}
        >
          {ansicht.konten.map((k) => (
            <option key={k.wert} value={k.wert}>
              {k.text}
            </option>
          ))}
        </select>
      </label>
      <label className="bu-filter__feld">
        Person
        <select className="auswahl" value={anfrage.person} onChange={(e) => onFilter({ person: e.target.value })}>
          {ansicht.personen.map((p) => (
            <option key={p.wert} value={p.wert}>
              {p.text}
            </option>
          ))}
        </select>
      </label>
      <label className="bu-filter__feld">
        Kategorie
        <select className="auswahl" value={anfrage.kategorie} onChange={(e) => onFilter({ kategorie: e.target.value })}>
          {ansicht.kategorien.map((k) => (
            <option key={k.wert} value={k.wert}>
              {k.text}
            </option>
          ))}
        </select>
      </label>
      <label className="bu-filter__feld bu-filter__text">
        Text
        <input
          type="search"
          className="auswahl"
          placeholder="Gegenpartei, Zweck, Notiz …"
          value={text}
          onChange={(e) => onText(e.target.value)}
        />
      </label>
    </div>
  );
}
