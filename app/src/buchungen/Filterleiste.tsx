import { KopfKontext, MonatWahl } from '../plan/MonatImKopf';
import { MehrMenue } from '../teile/MehrMenue';
import type { BuchungenAnsicht, BuchungsAnfrage } from '../vertrag/buchungen';

interface KopfEigenschaften {
  ansicht: BuchungenAnsicht;
  anfrage: BuchungsAnfrage;
  onFilter: (teil: Partial<BuchungsAnfrage>) => void;
}

/** Monat und Person als Kontext oben in der Kopfleiste (gleicher Monat wie im Monatsblatt). */
export function BuchungenKopf({ ansicht, anfrage, onFilter }: KopfEigenschaften) {
  return (
    <KopfKontext>
      <MonatWahl
        onVorher={ansicht.vorheriger ? () => onFilter({ monat: ansicht.vorheriger }) : null}
        onNachher={ansicht.naechster ? () => onFilter({ monat: ansicht.naechster }) : null}
      >
        <select
          className="auswahl"
          aria-label="Zeitraum"
          value={ansicht.monat}
          onChange={(e) => onFilter({ monat: e.target.value })}
        >
          {ansicht.monate.map((m) => (
            <option key={m.wert} value={m.wert}>
              {m.text}
            </option>
          ))}
        </select>
      </MonatWahl>
      {/* Schritt 10 · A: Person wird selten gewechselt – sie steht im „Filter“-Menü der Kopfleiste.
          Gibt es nichts zu wählen (nur „Alle“ und höchstens eine Person), fehlt das Menü ganz. */}
      {ansicht.personen.length > 2 && (
        <MehrMenue
          titel="Filter: Person"
          rechts={false}
          klasse={`knopf kopf-filter${anfrage.person !== '' ? ' kopf-filter--aktiv' : ''}`}
          merkmale={{ 'data-kopf-filter': '' }}
          knopf={
            <>
              {anfrage.person !== '' ? (ansicht.personen.find((p) => p.wert === anfrage.person)?.text ?? 'Person') : 'Person'}{' '}
              <span aria-hidden="true">▾</span>
            </>
          }
          inhalt={
            <label>
              Person
              <select className="auswahl bu-person" value={anfrage.person} onChange={(e) => onFilter({ person: e.target.value })}>
                {ansicht.personen.map((p) => (
                  <option key={p.wert} value={p.wert}>
                    {p.text}
                  </option>
                ))}
              </select>
            </label>
          }
        />
      )}
    </KopfKontext>
  );
}

interface Eigenschaften {
  ansicht: BuchungenAnsicht;
  anfrage: BuchungsAnfrage;
  /** Was gerade im Suchfeld steht (wirkt kurz verzögert). */
  text: string;
  onText: (text: string) => void;
  onFilter: (teil: Partial<BuchungsAnfrage>) => void;
}

/** Weitere Filter hinter „Filter ▾“: Konto, Kategorie, Herkunft, Schlagwort und Plan (Schritt 8 · S), Erstattung (Schritt 9 · G), Text. */
export function Filterleiste({ ansicht, anfrage, text, onText, onFilter }: Eigenschaften) {
  return (
    <div className="bu-filter" role="search" aria-label="Buchungen filtern" id="bu-filter">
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
        Kategorie
        <select className="auswahl" value={anfrage.kategorie} onChange={(e) => onFilter({ kategorie: e.target.value })}>
          {ansicht.kategorien.map((k) => (
            <option key={k.wert} value={k.wert}>
              {k.text}
            </option>
          ))}
        </select>
      </label>
      {ansicht.herkuenfte && (
        <label className="bu-filter__feld">
          Herkunft
          <select
            className="auswahl"
            aria-label="Herkunft"
            data-filter-herkunft
            value={anfrage.herkunft ?? ''}
            onChange={(e) => onFilter({ herkunft: e.target.value })}
          >
            {ansicht.herkuenfte.map((k) => (
              <option key={k.wert} value={k.wert}>
                {k.text}
              </option>
            ))}
          </select>
        </label>
      )}
      {ansicht.schlagwoerter && (
        <label className="bu-filter__feld">
          Schlagwort
          <select
            className="auswahl"
            aria-label="Schlagwort"
            data-filter-schlagwort
            value={anfrage.schlagwort ?? ''}
            onChange={(e) => onFilter({ schlagwort: e.target.value })}
          >
            {ansicht.schlagwoerter.map((k) => (
              <option key={k.wert} value={k.wert}>
                {k.text}
              </option>
            ))}
          </select>
        </label>
      )}
      {ansicht.plaene && (
        <label className="bu-filter__feld">
          Plan
          <select className="auswahl" aria-label="Plan" data-filter-plan value={anfrage.plan ?? ''} onChange={(e) => onFilter({ plan: e.target.value })}>
            {ansicht.plaene.map((k) => (
              <option key={k.wert} value={k.wert}>
                {k.text}
              </option>
            ))}
          </select>
        </label>
      )}
      {ansicht.erstattungen && (
        <label className="bu-filter__feld">
          Erstattung
          <select
            className="auswahl"
            aria-label="Erstattung"
            data-filter-erstattung
            value={anfrage.erstattung ?? ''}
            onChange={(e) => onFilter({ erstattung: e.target.value })}
          >
            {ansicht.erstattungen.map((k) => (
              <option key={k.wert} value={k.wert}>
                {k.text}
              </option>
            ))}
          </select>
        </label>
      )}
      <label className="bu-filter__feld bu-filter__text">
        Text
        <input
          type="search"
          className="auswahl"
          placeholder="Gegenpartei, Zweck, Notiz …"
          value={text}
          onChange={(e) => onText(e.target.value)}
          autoFocus
        />
      </label>
      {(anfrage.konto !== null ||
        anfrage.kategorie !== '' ||
        (anfrage.herkunft ?? '') !== '' ||
        (anfrage.schlagwort ?? '') !== '' ||
        (anfrage.plan ?? '') !== '' ||
        (anfrage.erstattung ?? '') !== '' ||
        text !== '') && (
        <button
          type="button"
          className="knopf knopf--klein"
          onClick={() => {
            onText('');
            onFilter({ konto: null, kategorie: '', herkunft: '', schlagwort: '', plan: '', erstattung: '' });
          }}
        >
          Filter zurücksetzen
        </button>
      )}
    </div>
  );
}
