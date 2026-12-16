import { useState, type FormEvent } from 'react';
import { aufrufen, fehlertext } from '../api';
import { Hilfe } from '../teile/Hilfe';
import { Seitenpanel } from '../teile/Seitenpanel';
import type { Aenderung, Auswahlpunkt, HauptZeile, KategorienAnsicht } from '../vertrag/buchungen';

interface Eigenschaften {
  /** null = neue Hauptkategorie anlegen. */
  kategorie: HauptZeile | null;
  onSchliessen: () => void;
  onGeaendert: (antwort: Aenderung<KategorienAnsicht>, schliessen?: boolean) => void;
  /** Schritt 10 · V: Auswahl für „Bereich für den Vergleich“. Fehlt sie, gibt es das Feld nicht. */
  bereiche?: Auswahlpunkt[];
}

type Richtung = 'einnahme' | 'ausgabe' | 'neutral';

/**
 * Kategorie umbenennen, Unterkategorien anlegen/umbenennen, aus- und einblenden.
 * Schritt 6 (R1): „Name speichern“, „Anlegen“ und „Kategorie ausblenden“ schließen den Dialog mit Meldung.
 * Änderungen an Unterkategorien lassen ihn offen (man ordnet oft mehrere nacheinander); gemeldet wird jede.
 */
export function KategoriePanel({ kategorie, onSchliessen, onGeaendert, bereiche = [] }: Eigenschaften) {
  const [name, setName] = useState(kategorie?.name ?? '');
  const [richtung, setRichtung] = useState<Richtung>('ausgabe');
  const [neueUnter, setNeueUnter] = useState('');
  const [unterNamen, setUnterNamen] = useState<Record<number, string>>({});
  const [fehler, setFehler] = useState<string | null>(null);
  const [beschaeftigt, setBeschaeftigt] = useState(false);

  async function ausfuehren(arbeit: () => Promise<Aenderung<KategorienAnsicht>>, schliessen = false) {
    setBeschaeftigt(true);
    setFehler(null);
    try {
      onGeaendert(await arbeit(), schliessen);
    } catch (grund) {
      setFehler(fehlertext(grund));
    } finally {
      setBeschaeftigt(false);
    }
  }

  const hauptSpeichern = (e: FormEvent) => {
    e.preventDefault();
    if (kategorie) {
      void ausfuehren(() => aufrufen('kategorie_umbenennen', { id: kategorie.id, name }), true);
    } else {
      void ausfuehren(() => aufrufen('kategorie_anlegen', { elternId: null, name, richtung }), true);
    }
  };

  const unterAnlegen = (e: FormEvent) => {
    e.preventDefault();
    if (!kategorie) return;
    void ausfuehren(async () => {
      const antwort = await aufrufen('kategorie_anlegen', { elternId: kategorie.id, name: neueUnter, richtung: null });
      setNeueUnter('');
      return antwort;
    });
  };

  return (
    <Seitenpanel titel={kategorie ? kategorie.name : 'Neue Kategorie'} onSchliessen={onSchliessen} schwebend>
      <form className="bu-formular" onSubmit={hauptSpeichern} aria-label="Name">
        <label className="bu-filter__feld">
          Name
          <input className="eingabe" value={name} onChange={(e) => setName(e.target.value)} autoFocus />
        </label>
        {kategorie ? (
          <p className="klein leise">
            {kategorie.richtung_text} · {kategorie.buchungen_text}
            {kategorie.fest ? ' · Standardkategorie: umbenennen geht, das Programm findet sie weiter.' : ''}
          </p>
        ) : (
          <label className="bu-filter__feld">
            Zählt als
            <select className="auswahl" value={richtung} onChange={(e) => setRichtung(e.target.value as Richtung)}>
              <option value="ausgabe">Ausgabe</option>
              <option value="einnahme">Einnahme</option>
              <option value="neutral">zählt nicht mit</option>
            </select>
          </label>
        )}
        <div className="reihe">
          <button type="submit" className="knopf knopf--dunkel" disabled={beschaeftigt}>
            {kategorie ? 'Name speichern' : 'Anlegen'}
          </button>
        </div>
      </form>

      {kategorie && (
        <>
          <h3 className="abschnitt-titel">Unterkategorien</h3>
          <div className="bu-formular">
            <div className="bu-unter-liste">
              {kategorie.unter.length === 0 && <p className="klein leise">Noch keine.</p>}
              {kategorie.unter.map((u) => (
                <div className="bu-unter" key={u.id}>
                  <input
                    className={`eingabe${u.aktiv ? '' : ' bu-ausgeblendet'}`}
                    aria-label={`Name von ${u.name}`}
                    value={unterNamen[u.id] ?? u.name}
                    onChange={(e) => setUnterNamen((alt) => ({ ...alt, [u.id]: e.target.value }))}
                  />
                  <button
                    type="button"
                    className="knopf knopf--klein"
                    disabled={beschaeftigt || (unterNamen[u.id] ?? u.name) === u.name}
                    onClick={() =>
                      void ausfuehren(() =>
                        aufrufen('kategorie_umbenennen', { id: u.id, name: unterNamen[u.id] ?? u.name }),
                      )
                    }
                  >
                    Speichern
                  </button>
                  <button
                    type="button"
                    className="knopf knopf--klein"
                    disabled={beschaeftigt}
                    title={u.buchungen_text}
                    onClick={() =>
                      void ausfuehren(() => aufrufen('kategorie_ausblenden', { id: u.id, ausblenden: u.aktiv }))
                    }
                  >
                    {u.aktiv ? 'Ausblenden' : 'Einblenden'}
                  </button>
                </div>
              ))}
            </div>
            <form className="bu-unter" onSubmit={unterAnlegen} aria-label="Unterkategorie anlegen">
              <input
                className="eingabe"
                placeholder="Neue Unterkategorie"
                aria-label="Neue Unterkategorie"
                value={neueUnter}
                onChange={(e) => setNeueUnter(e.target.value)}
              />
              <button type="submit" className="knopf knopf--klein" disabled={beschaeftigt}>
                Anlegen
              </button>
            </form>
          </div>
          {kategorie.vergleich_moeglich && bereiche.length > 0 && (
            <>
              {/* Schritt 10 · V: Zuordnung für Überblick › Auswertungen › „Vergleich mit Durchschnitt“. */}
              <h3 className="abschnitt-titel">
                Bereich für den Vergleich{' '}
                <Hilfe titel="Bereich für den Vergleich">
                  Unter Überblick › Auswertungen vergleicht „Vergleich mit Durchschnitt“ die eigenen Ausgaben mit Haushalten gleicher Größe. Hier
                  steht, in welchem Bereich der Statistik diese Kategorie zählt. „nicht vergleichen“ ist für alles, was kein Konsum ist: Sparen,
                  Tilgung, Steuern, Versicherungsbeiträge. Unterkategorien gelten wie die Kategorie, solange sie nichts Eigenes haben.
                </Hilfe>
              </h3>
              <div className="bu-formular" data-vergleich-bereiche>
                {[{ id: kategorie.id, name: kategorie.name, vergleich: kategorie.vergleich, vergleich_standard: kategorie.vergleich_standard }, ...kategorie.unter].map(
                  (z) => (
                    <label className="bu-filter__feld" key={z.id}>
                      {z.id === kategorie.id ? `${z.name} (ohne Unterkategorie)` : z.name}
                      <select
                        className="auswahl"
                        value={z.vergleich}
                        disabled={beschaeftigt}
                        data-vergleich-bereich={z.id}
                        onChange={(e) => void ausfuehren(() => aufrufen('kategorie_vergleich_setzen', { id: z.id, bereich: e.target.value }))}
                      >
                        <option value="">{z.vergleich_standard}</option>
                        {bereiche.map((b) => (
                          <option key={b.wert} value={b.wert}>
                            {b.text}
                          </option>
                        ))}
                      </select>
                    </label>
                  ),
                )}
              </div>
            </>
          )}
          {kategorie.ausblendbar && (
            <div className="knopfreihe">
              <button
                type="button"
                className="knopf"
                disabled={beschaeftigt}
                onClick={() =>
                  void ausfuehren(
                    () => aufrufen('kategorie_ausblenden', { id: kategorie.id, ausblenden: kategorie.aktiv }),
                    true,
                  )
                }
              >
                {kategorie.aktiv ? 'Kategorie ausblenden' : 'Wieder einblenden'}
              </button>
              <span className="klein leise">
                Ausgeblendete bleiben an alten Buchungen, werden aber nicht mehr angeboten.
              </span>
            </div>
          )}
        </>
      )}
      {fehler && (
        <div className="hinweis hinweis--fehler bu-meldung" role="alert">
          {fehler}
        </div>
      )}
    </Seitenpanel>
  );
}
