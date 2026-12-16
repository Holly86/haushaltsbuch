// System › Berechnung (T1, V6): alle Einstellungen ohne eigenen Bereich, gruppiert (aus dem Kern).
// Jede Gruppe ist ein aufklappbarer Abschnitt (zu: Zahl der Einstellungen und „n von m geändert“).
// Ganze Zeile öffnet den Dialog mit Erklärung, Eingabe, „Speichern“ und „Standard wiederherstellen“.
// Was woanders eingestellt wird, steht zuletzt mit Sprung „→“.
import { useCallback, useEffect, useState } from 'react';
import { aufrufen, fehlertext } from '../api';
import { datenGeaendert, useAnsicht } from '../ansicht';
import '../aufgaben/aufgaben.css';
import { springen } from '../springen';
import { Abschnitt } from '../teile/Abschnitt';
import { Dialog } from '../teile/Dialog';
import type { EinstellungOrt, EinstellungZeile } from '../vertrag/einstellungen';
import { EinstellungEingabe } from './EinstellungEingabe';
import './einstellungen.css';

const NUR_ANSEHEN = 'Nur zum Ansehen geöffnet – hier lässt sich nichts ändern.';

export function Berechnung() {
  const { daten, fehler } = useAnsicht('einstellungen_berechnung');
  const [gewaehlt, setGewaehlt] = useState<string | null>(null);

  const alle = daten?.gruppen.flatMap((g) => g.eintraege) ?? [];
  const zeile = alle.find((e) => e.schluessel === gewaehlt) ?? null;

  const schliessen = useCallback(() => {
    setGewaehlt((bisher) => {
      requestAnimationFrame(() => document.querySelector<HTMLElement>(`[data-einstellung="${bisher ?? ''}"]`)?.focus());
      return null;
    });
  }, []);

  const zeileKnopf = (e: EinstellungZeile) => (
    <button
      key={e.schluessel}
      type="button"
      className="es-zeile"
      data-einstellung={e.schluessel}
      aria-expanded={e.schluessel === gewaehlt}
      aria-haspopup="dialog"
      onClick={() => setGewaehlt(e.schluessel)}
    >
      <span className="es-zeile__titel">{e.titel}</span>
      <span className="es-zeile__wert">
        {e.geaendert && <span className="pille pille--info">geändert</span>}
        <span className="es-zeile__text">{e.wert_text}</span>
      </span>
    </button>
  );

  return (
    <>
      {fehler && (
        <div className="hinweis hinweis--fehler" role="alert">
          {fehler}
        </div>
      )}
      {daten && (
        <div className="sy-stapel">
          {daten.gruppen.map((g, i) => (
            <Abschnitt
              key={g.kennung}
              titel={g.titel}
              merken={`berechnung.${g.kennung}`}
              offen={i === 0}
              status={g.geaendert_text && <span className="pille pille--info">{g.geaendert_text}</span>}
              kurz={kurzzeile(g.eintraege.filter((e) => e.ueblich).map((e) => e.titel))}
              merkmale={{ 'data-es-gruppe': g.kennung, 'aria-label': g.titel }}
            >
              {/* Schritt 10 · A: die üblichen zuerst, der Rest hinter „Weitere Einstellungen (n)“. */}
              <div className="es-liste">{g.eintraege.filter((e) => e.ueblich).map(zeileKnopf)}</div>
              {g.weitere_text && (
                <Abschnitt titel={g.weitere_text} merken={`berechnung.${g.kennung}.weitere`} flach merkmale={{ 'data-es-weitere': g.kennung }}>
                  <div className="es-liste">{g.eintraege.filter((e) => !e.ueblich).map(zeileKnopf)}</div>
                </Abschnitt>
              )}
            </Abschnitt>
          ))}

          {daten.anderswo.length > 0 && (
            <Abschnitt
              titel="An ihrem eigenen Ort eingestellt"
              merken="berechnung.anderswo"
              kurz={kurzzeile(daten.anderswo.map((o) => o.titel.split(' › ').slice(-1)[0] ?? o.titel))}
              merkmale={{ 'aria-label': 'An ihrem eigenen Ort eingestellt' }}
            >
              <div className="es-liste">
                {daten.anderswo.map((o) => (
                  <button
                    key={o.titel}
                    type="button"
                    className="es-zeile es-zeile--ort"
                    data-ort={o.titel}
                    onClick={() => springen({ seite: o.seite, reiter: o.reiter, id: null })}
                  >
                    <span>
                      <span className="es-zeile__titel">{o.titel} →</span>
                      <span className="es-zeile__unter">{o.inhalt}</span>
                    </span>
                    <span className="es-zeile__wert klein leise">{o.anzahl_text}</span>
                  </button>
                ))}
              </div>
            </Abschnitt>
          )}

          {zeile && (
            <EinstellungDialog
              key={zeile.schluessel}
              zeile={zeile}
              nurLesen={daten.nur_lesen}
              onSchliessen={schliessen}
            />
          )}
        </div>
      )}
    </>
  );
}

/** Kurzzeile eines zugeklappten Abschnitts: die ersten Titel, dann „…“. */
function kurzzeile(titel: string[]): string {
  return titel.slice(0, 3).join(' · ') + (titel.length > 3 ? ' …' : '');
}

interface Bearbeiten {
  zeile: EinstellungZeile;
  nurLesen: boolean;
  /** U4: Ort der aufrufenden Seite – dann gelten dessen Befehle und Prüfungen. */
  ort?: EinstellungOrt;
  /** U4: nach erfolgreichem Speichern (z. B. die Zeile am Ort neu laden). */
  nachher?: () => void;
}

/** Zustand und Befehle beim Ändern einer Einstellung (Dialog und eingebettete Fassung). */
function useBearbeiten({ zeile, ort, nachher }: Bearbeiten) {
  const [wert, setWert] = useState(zeile.eingabe.wert);
  const [meldung, setMeldung] = useState<{ art: 'gut' | 'fehler'; text: string } | null>(null);
  const [beschaeftigt, setBeschaeftigt] = useState(false);

  const ausfuehren = (aufruf: () => Promise<string>) => {
    setBeschaeftigt(true);
    setMeldung(null);
    aufruf()
      .then((text) => {
        setMeldung({ art: 'gut', text });
        datenGeaendert();
        nachher?.();
      })
      .catch((grund: unknown) => setMeldung({ art: 'fehler', text: fehlertext(grund) }))
      .finally(() => setBeschaeftigt(false));
  };

  const speichern = () =>
    ausfuehren(() =>
      ort
        ? aufrufen('einstellung_am_ort_eingeben', { ort, schluessel: zeile.schluessel, eingabe: wert })
        : aufrufen('einstellung_eingeben', { schluessel: zeile.schluessel, eingabe: wert }),
    );

  const standard = () =>
    ausfuehren(() =>
      ort
        ? aufrufen('einstellung_am_ort_standard', { ort, schluessel: zeile.schluessel })
        : aufrufen('einstellung_standard', { schluessel: zeile.schluessel }),
    );

  // Nach dem Speichern lädt die Liste neu; das Feld zeigt dann den Wert, wie der Kern ihn schreibt.
  useEffect(() => setWert(zeile.eingabe.wert), [zeile.eingabe.wert]);

  return { wert, setWert, meldung, beschaeftigt, speichern, standard };
}

type Zustand = ReturnType<typeof useBearbeiten>;

/** Erklärung, Jetzt/Standard, Eingabe und Meldung – gleich im Dialog und eingebettet. */
function Inhalt({ zeile, nurLesen, z }: { zeile: EinstellungZeile; nurLesen: boolean; z: Zustand }) {
  return (
    <>
      <p className="es-panel__hinweis">{zeile.hinweis}</p>
      <dl className="es-werte">
        <div>
          <dt>Jetzt</dt>
          <dd>
            <strong data-jetzt>{zeile.wert_text}</strong>
            {zeile.geaendert && <span className="pille pille--info">geändert</span>}
          </dd>
        </div>
        <div>
          <dt>Standard</dt>
          <dd data-standard>{zeile.standard_text}</dd>
        </div>
      </dl>

      <EinstellungEingabe
        id={`es-feld-${zeile.schluessel}`}
        zeile={zeile}
        wert={z.wert}
        onWert={z.setWert}
        gesperrt={nurLesen || z.beschaeftigt}
      />

      <div role="status" aria-live="polite">
        {z.meldung && (
          <div
            className={`hinweis hinweis--${z.meldung.art}`}
            role={z.meldung.art === 'fehler' ? 'alert' : undefined}
            data-meldung={z.meldung.art}
          >
            {z.meldung.text}
          </div>
        )}
      </div>
      {nurLesen && <p className="klein leise">{NUR_ANSEHEN}</p>}
    </>
  );
}

interface DialogEigenschaften extends Bearbeiten {
  onSchliessen: () => void;
}

/** V6: Einstellung ändern im Dialog; „Speichern“ (rot), „Standard wiederherstellen“ und „Schließen“ unten. */
export function EinstellungDialog({ zeile, nurLesen, ort, nachher, onSchliessen }: DialogEigenschaften) {
  const z = useBearbeiten({ zeile, nurLesen, ort, nachher });
  const formId = `es-form-${zeile.schluessel.replaceAll('.', '-')}`;
  return (
    <Dialog
      titel={zeile.titel}
      breite="mittel"
      onSchliessen={onSchliessen}
      merkmale={{ 'data-seitenpanel': '' }}
      fuss={
        <>
          <span className="sy-fuss-links">
            <button
              type="button"
              className="knopf"
              disabled={nurLesen || z.beschaeftigt || !zeile.geaendert}
              onClick={z.standard}
            >
              Standard wiederherstellen ({zeile.standard_text})
            </button>
          </span>
          <button type="button" className="knopf" onClick={onSchliessen}>
            Schließen
          </button>
          <button type="submit" form={formId} className="knopf knopf--haupt" disabled={nurLesen || z.beschaeftigt}>
            Speichern
          </button>
        </>
      }
    >
      <form
        id={formId}
        className="karte__inhalt es-panel"
        noValidate
        onSubmit={(ereignis) => {
          ereignis.preventDefault();
          z.speichern();
        }}
      >
        <Inhalt zeile={zeile} nurLesen={nurLesen} z={z} />
      </form>
    </Dialog>
  );
}

/**
 * Eingebettete Fassung (z. B. in einem Dialog mit eigenem Hauptknopf): klappt unter der Zeile auf, „Speichern“
 * ist dort umrandet, weil der Dialog darum seinen eigenen Hauptknopf hat.
 */
export function EinstellungPanel({ zeile, nurLesen, ort, nachher }: Bearbeiten) {
  const z = useBearbeiten({ zeile, nurLesen, ort, nachher });
  return (
    <form
      className="karte__inhalt es-panel"
      noValidate
      onSubmit={(ereignis) => {
        ereignis.preventDefault();
        z.speichern();
      }}
    >
      <Inhalt zeile={zeile} nurLesen={nurLesen} z={z} />
      <div className="formular__knoepfe formular__knoepfe--links">
        <button type="submit" className="knopf knopf--dunkel" disabled={nurLesen || z.beschaeftigt}>
          Speichern
        </button>
        <button
          type="button"
          className="knopf"
          disabled={nurLesen || z.beschaeftigt || !zeile.geaendert}
          onClick={z.standard}
        >
          Standard wiederherstellen ({zeile.standard_text})
        </button>
      </div>
    </form>
  );
}
