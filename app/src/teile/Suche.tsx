// P4 · Suche über alles (Strg K) (docs/PLAN-SCHRITT-2.md).
// Mittiger Dialog (teile/Dialog: dunkle Titelleiste, roter Strich); App.tsx öffnet ihn über
// „Suchen oder fragen · Strg K“ und schließt ihn über onSchliessen.
// Treffer kommen gruppiert und fertig formuliert aus kern::suche. Tastatur: ↑ ↓ wählen, Enter öffnet, Esc schließt.
//
// Schritt 8 · A: Suchen oder fragen. Die Suche bleibt die Suche; dazu kommt eine Zeile „Fragen:
// „…““. Sieht die Eingabe nach einer Bitte aus (Fragewort, „Lege … an“, „?“ – Wörter vom Kern),
// steht sie oben und ist gewählt, sonst steht sie unter den Treffern. Enter auf dieser Zeile stellt
// die Frage an den Assistenten (`assistent/`): mit KI oder nach Stichworten, ohne Sperre. Die
// Antwort erscheint hier im Dialog – nichts wird ohne einen weiteren Klick geändert.
//
// Review 4: Bei leerer Eingabe sind „Zuletzt gefragt“ und die Beispiele Optionen derselben Liste:
// ↓ wählt das erste, Enter fragt. Anfangs ist keines gewählt (Enter auf leerem Feld tut nichts).
import { useEffect, useId, useMemo, useRef, useState, type KeyboardEvent } from 'react';
import { aufrufen, fehlertext } from '../api';
import '../aufgaben/aufgaben.css';
import { Antwortkarte, Hauptknopf } from '../assistent/Antwort';
import '../assistent/assistent.css';
import { antwortZeigenAbholen, dialogAbmelden, dialogAnmelden, fragen, istBitte, standLaden, useAssistent } from '../assistent/zustand';
import { springen } from '../springen';
import type { AssistentStand } from '../vertrag/assistent';
import type { SuchErgebnis, SuchTreffer } from '../vertrag/besitz';
import { Dialog } from './Dialog';

export function Suche({ onSchliessen }: { onSchliessen: () => void }) {
  const feld = useRef<HTMLInputElement>(null);
  const assistent = useAssistent();
  // Kommt man über „Ansehen →“ aus einer Meldung, zeigt der Dialog gleich die Antwort.
  const [modus, setModus] = useState<'suche' | 'antwort'>(() => (antwortZeigenAbholen() || assistent.laeuft ? 'antwort' : 'suche'));
  const [text, setText] = useState(() => (modus === 'antwort' ? (assistent.laeuft ?? assistent.antwort?.frage ?? '') : ''));
  const [ergebnis, setErgebnis] = useState<SuchErgebnis | null>(null);
  const [fehler, setFehler] = useState<string | null>(null);
  const [aktiv, setAktiv] = useState(0);
  /** Gewählte Frage bei leerer Eingabe (Zuletzt gefragt, dann Beispiele); -1 = keine. */
  const [leerAktiv, setLeerAktiv] = useState(-1);
  const [stand, setStand] = useState<AssistentStand | null>(null);
  const listeId = useId();

  useEffect(() => {
    dialogAnmelden();
    return dialogAbmelden;
  }, []);

  // Der Dialog setzt den Fokus beim Öffnen auf sich selbst; danach (Eltern-Effekt) ins Suchfeld.
  useEffect(() => {
    feld.current?.focus();
  }, []);

  // KI an oder aus, Beispiele, Signalwörter – bei jedem Öffnen neu (die KI kann inzwischen an sein).
  useEffect(() => {
    let aktuell = true;
    standLaden(true)
      .then((s) => aktuell && setStand(s))
      .catch(() => {
        // ohne Stand: Fragen geht trotzdem (die Zeile steht dann unter den Treffern)
      });
    return () => {
      aktuell = false;
    };
  }, []);

  // Kurz warten, bis nicht mehr getippt wird; veraltete Antworten verwerfen.
  useEffect(() => {
    let aktuell = true;
    const uhr = window.setTimeout(() => {
      aufrufen('suchen', { text })
        .then((antwort) => {
          if (!aktuell) return;
          setErgebnis(antwort);
          setFehler(null);
          setAktiv(0);
        })
        .catch((grund: unknown) => aktuell && setFehler(fehlertext(grund)));
    }, 120);
    return () => {
      aktuell = false;
      window.clearTimeout(uhr);
    };
  }, [text]);

  const treffer = useMemo<SuchTreffer[]>(() => ergebnis?.gruppen.flatMap((g) => g.treffer) ?? [], [ergebnis]);
  const mitFrage = text.trim() !== '';
  const bitte = mitFrage && istBitte(text, stand?.signalwoerter ?? []);
  // Reihenfolge der Auswahl: Bei einer Bitte steht „Fragen“ vorn, sonst hinten.
  const frageNummer = !mitFrage ? -1 : bitte ? 0 : treffer.length;
  const anzahl = treffer.length + (mitFrage ? 1 : 0);
  const trefferNummer = (i: number) => (bitte ? i + 1 : i);
  const aktivId = aktiv === frageNummer ? `${listeId}-frage` : `${listeId}-${bitte ? aktiv - 1 : aktiv}`;
  // Bei leerer Eingabe: zuletzt Gefragtes und Beispiele als Optionen.
  const leerFragen = useMemo(
    () => (mitFrage || !stand ? [] : [...assistent.verlauf, ...stand.beispiele.filter((b) => !assistent.verlauf.includes(b))]),
    [mitFrage, stand, assistent.verlauf],
  );
  const leerId = (i: number) => `${listeId}-leer-${i}`;

  const oeffnen = (t: SuchTreffer) => {
    onSchliessen();
    springen({ seite: t.seite, reiter: t.reiter, id: t.id });
  };

  const frageStellen = (frage: string) => {
    if (frage.trim() === '') return;
    setText(frage);
    fragen(frage);
    setModus('antwort');
  };

  // Gewählten Treffer sichtbar halten.
  useEffect(() => {
    document.getElementById(aktivId)?.scrollIntoView({ block: 'nearest' });
  }, [aktivId]);
  useEffect(() => {
    if (leerAktiv >= 0) document.getElementById(leerId(leerAktiv))?.scrollIntoView({ block: 'nearest' });
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [leerAktiv]);

  // Antwortet der Assistent „suchen“, zeigt der Dialog die Suche mit dem Text.
  const nurSuchen = assistent.antwort?.aktion.art === 'suchen' ? assistent.antwort : null;
  useEffect(() => {
    if (modus === 'antwort' && nurSuchen && nurSuchen.aktion.art === 'suchen' && !assistent.laeuft) {
      setText(nurSuchen.aktion.text);
      setModus('suche');
    }
  }, [modus, nurSuchen, assistent.laeuft]);

  const beiTaste = (e: KeyboardEvent<HTMLInputElement>) => {
    if (modus === 'antwort') {
      if (e.key === 'Enter') {
        e.preventDefault();
        frageStellen(text);
      }
      return;
    }
    if (!mitFrage) {
      const n = leerFragen.length;
      if (e.key === 'ArrowDown' && n > 0) {
        e.preventDefault();
        setLeerAktiv((a) => (a + 1) % n);
      } else if (e.key === 'ArrowUp' && n > 0) {
        e.preventDefault();
        setLeerAktiv((a) => (a <= 0 ? n - 1 : a - 1));
      } else if (e.key === 'Enter') {
        e.preventDefault();
        const f = leerFragen[leerAktiv];
        if (f) frageStellen(f);
      }
      return;
    }
    if (e.key === 'ArrowDown' && anzahl > 0) {
      e.preventDefault();
      setAktiv((a) => (a + 1) % anzahl);
    } else if (e.key === 'ArrowUp' && anzahl > 0) {
      e.preventDefault();
      setAktiv((a) => (a - 1 + anzahl) % anzahl);
    } else if (e.key === 'Enter') {
      e.preventDefault();
      if (aktiv === frageNummer) {
        frageStellen(text);
        return;
      }
      const t = treffer[bitte ? aktiv - 1 : aktiv];
      if (t) oeffnen(t);
      else if (mitFrage && treffer.length === 0) frageStellen(text);
    }
  };

  const frageZeile = mitFrage && (
    <button
      id={`${listeId}-frage`}
      type="button"
      role="option"
      tabIndex={-1}
      aria-selected={aktiv === frageNummer}
      className={`as-frage${bitte ? ' as-frage--oben' : ''}`}
      data-assistent-frage={bitte ? 'oben' : 'unten'}
      onMouseMove={() => setAktiv(frageNummer)}
      onClick={() => frageStellen(text)}
    >
      <span className="as-frage__zeichen" aria-hidden="true">
        {stand?.ki_bereit ? 'KI' : '?'}
      </span>
      <span className="as-frage__titel">
        Fragen: „{text.trim()}“
      </span>
      <span className="as-frage__unter">
        {stand?.ki_bereit
          ? 'Die KI übersetzt die Bitte in einen Vorschlag – geändert wird nichts ohne Ihren Klick'
          : 'Ohne KI: das Programm erkennt Stichworte – geändert wird nichts ohne Ihren Klick'}
      </span>
      <kbd className="as-frage__taste" aria-hidden="true">
        Enter
      </kbd>
    </button>
  );

  const antwortSichtbar = modus === 'antwort' && (assistent.laeuft || assistent.antwort || assistent.fehler);

  let nummer = -1;
  return (
    <Dialog
      titel="Suchen oder fragen"
      untertitel="Buchungen, Belege, Gegenstände, Konten und Seiten – oder eine Bitte an den Assistenten"
      onSchliessen={onSchliessen}
      merkmale={{ 'data-suche': '', 'data-suche-modus': modus }}
      fuss={
        antwortSichtbar ? (
          <>
            <button
              type="button"
              className="knopf knopf--klein"
              onClick={() => {
                setModus('suche');
                feld.current?.focus();
              }}
            >
              ← Zur Suche
            </button>
            <span className="as-fuss-rechts">
              <button type="button" className="knopf" onClick={onSchliessen}>
                Schließen
              </button>
              {assistent.antwort && !assistent.laeuft && <Hauptknopf antwort={assistent.antwort} onSchliessen={onSchliessen} />}
            </span>
          </>
        ) : (
          <span className="suche__fuss" aria-hidden="true">
            ↑ ↓ wählen · Enter öffnen oder fragen · Esc schließen
          </span>
        )
      }
    >
      <div className="suche__feld">
        <svg width="18" height="18" viewBox="0 0 24 24" aria-hidden="true" fill="none" stroke="currentColor" strokeWidth="2">
          <circle cx="11" cy="11" r="7" />
          <path d="M20 20l-4-4" />
        </svg>
        <input
          ref={feld}
          className="eingabe"
          type="text"
          role="combobox"
          aria-label="Suchbegriff"
          aria-expanded={modus === 'suche' && (mitFrage ? anzahl > 0 : leerFragen.length > 0)}
          aria-controls={mitFrage ? listeId : `${listeId}-leer`}
          aria-activedescendant={
            modus !== 'suche' ? undefined : mitFrage ? (anzahl > 0 ? aktivId : undefined) : leerAktiv >= 0 ? leerId(leerAktiv) : undefined
          }
          aria-autocomplete="list"
          placeholder="Suchen oder fragen … z. B. „Wann ist die Kfz-Versicherung fällig?“"
          value={text}
          onChange={(e) => {
            setText(e.target.value);
            setModus('suche');
            setLeerAktiv(-1);
          }}
          onKeyDown={beiTaste}
        />
      </div>
      {stand && (
        <p className="as-hinweis" data-assistent-hinweis>
          {stand.hinweis}
        </p>
      )}
      {antwortSichtbar ? (
        <div className="suche__ergebnis as-bereich">
          <Antwortkarte zustand={assistent} onSchliessen={onSchliessen} />
        </div>
      ) : (
        <div className="suche__ergebnis">
          <div id={listeId} role="listbox" aria-label="Treffer">
          {nurSuchen && nurSuchen.frage === text && (
            <div className="hinweis hinweis--info as-suche-hinweis" role="status">
              {nurSuchen.text}
            </div>
          )}
          {bitte && frageZeile}
          {fehler && (
            <div className="suche__leer" role="alert">
              {fehler}
            </div>
          )}
          {ergebnis?.leer && <div className="suche__leer">{ergebnis.leer}</div>}
          {ergebnis?.gruppen.map((g) => (
            <div key={g.titel} role="group" aria-label={g.titel}>
              <div className="suche__gruppe" aria-hidden="true">
                {g.titel}
              </div>
              {g.treffer.map((t) => {
                nummer += 1;
                const meine = nummer;
                return (
                  <button
                    key={`${g.titel}-${meine}`}
                    id={`${listeId}-${meine}`}
                    type="button"
                    role="option"
                    tabIndex={-1}
                    aria-selected={trefferNummer(meine) === aktiv}
                    className="suche__treffer"
                    onMouseMove={() => setAktiv(trefferNummer(meine))}
                    onClick={() => oeffnen(t)}
                  >
                    <span className="suche__titel">{t.titel}</span>
                    {t.betrag && <span className="suche__betrag zahl">{t.betrag.text}</span>}
                    <span className="suche__unter">{t.unter}</span>
                  </button>
                );
              })}
              {g.weitere && <div className="suche__weitere">{g.weitere}</div>}
            </div>
          ))}
          {!bitte && frageZeile}
          </div>
          {!mitFrage && stand && (
            <div id={`${listeId}-leer`} className="as-vorschlaege" role="listbox" aria-label="Fragen">
              {leerFragen.map((f, i) => {
                const ausVerlauf = i < assistent.verlauf.length;
                const kopf =
                  i === 0 && ausVerlauf ? 'Zuletzt gefragt' : i === assistent.verlauf.length ? 'Zum Beispiel fragen' : null;
                return (
                  <div key={`${ausVerlauf ? 'v' : 'b'}-${f}`} className="as-vorschlag" role="presentation">
                    {kopf && (
                      <div className="suche__gruppe" aria-hidden="true">
                        {kopf}
                      </div>
                    )}
                    <button
                      id={leerId(i)}
                      type="button"
                      role="option"
                      tabIndex={-1}
                      aria-selected={i === leerAktiv}
                      className="as-beispiel"
                      onMouseMove={() => setLeerAktiv(i)}
                      onClick={() => frageStellen(f)}
                    >
                      {f}
                    </button>
                  </div>
                );
              })}
            </div>
          )}
        </div>
      )}
    </Dialog>
  );
}
