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
// Schritt 10 · B2b: Dieselbe Leiste kennt die festen Befehle des Kerns (`befehle/`): Bei leerer
// Eingabe steht die Liste der Befehle unter den Fragen; beim Tippen stehen passende Befehle über
// den Treffern (vom Kern an Stichworten erkannt). Ein Befehl, der nichts ändert, öffnet sofort;
// einer, der ändert, zeigt erst die Vorschau des Kerns – „Übernehmen“ führt aus, die Meldung
// danach bietet „Rückgängig“. Fehlen Angaben, fragt ein kleines Formular danach. „Fragen“ geht
// zuerst an den Kern (Befehl mit KI oder nach Stichworten) und nur sonst an den Assistenten.
// Öffnen: Strg K oder „/“ (App.tsx); Esc schließt; der Fokus bleibt im Fenster und kehrt zurück.
//
// Bei leerer Eingabe sind „Zuletzt gefragt“ und die Beispiele Optionen derselben Liste:
// ↓ wählt das erste, Enter fragt. Anfangs ist keines gewählt (Enter auf leerem Feld tut nichts).
import { useEffect, useId, useMemo, useRef, useState, type KeyboardEvent } from 'react';
import { aufrufen, fehlertext } from '../api';
import '../aufgaben/aufgaben.css';
import { Antwortkarte, Hauptknopf } from '../assistent/Antwort';
import '../assistent/assistent.css';
import {
  antwortZeigenAbholen,
  befehlVergessen,
  dialogAbmelden,
  dialogAnmelden,
  fragen,
  istBitte,
  standLaden,
  useAssistent,
} from '../assistent/zustand';
import {
  aktionOeffnen,
  ausgefuehrtMelden,
  BefehlFormular,
  BefehlZeichen,
  type BefehlOffen,
  Schritte,
  Verworfen,
  VorschauKarte,
} from '../befehle/Befehle';
import type { BefehlAnzeige, BefehlsListe, BefehlVorschlag } from '../vertrag/befehlsleiste';
import { springen } from '../springen';
import type { AssistentStand } from '../vertrag/assistent';
import type { SuchErgebnis, SuchTreffer } from '../vertrag/besitz';
import { Dialog } from './Dialog';
import { Knopf } from './Knopf';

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
  // Schritt 10 · B2b: feste Befehle (Liste beim Öffnen), passende Befehle zur Eingabe, offener Befehl.
  const [liste, setListe] = useState<BefehlsListe | null>(null);
  const [vorschlaege, setVorschlaege] = useState<BefehlVorschlag[]>([]);
  const [befehl, setBefehl] = useState<BefehlOffen | null>(null);
  const [befehlFehler, setBefehlFehler] = useState<string | null>(null);
  const [befehlLaeuft, setBefehlLaeuft] = useState(false);
  const formId = useId();
  const uebernehmen = useRef<HTMLButtonElement>(null);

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

  // Die feste Befehlsliste – bei jedem Öffnen neu (Module können inzwischen ausgeblendet sein).
  useEffect(() => {
    let aktuell = true;
    aufrufen('befehl_liste')
      .then((l) => aktuell && setListe(l))
      .catch(() => {
        // ohne Liste bleibt die Leiste Suche und Assistent
      });
    return () => {
      aktuell = false;
    };
  }, []);

  // Befehle, die zur Eingabe passen (der Kern erkennt sie an Stichworten, ohne KI).
  useEffect(() => {
    let aktuell = true;
    if (text.trim() === '') {
      setVorschlaege([]);
      return;
    }
    const uhr = window.setTimeout(() => {
      aufrufen('befehl_vorschlagen', { text })
        .then((v) => {
          if (!aktuell) return;
          setVorschlaege(v);
          setAktiv(0);
        })
        .catch(() => aktuell && setVorschlaege([]));
    }, 120);
    return () => {
      aktuell = false;
      window.clearTimeout(uhr);
    };
  }, [text]);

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
  const befehle = mitFrage ? vorschlaege : [];
  // Eine Bitte: „Fragen“ steht vorn – außer der Kern hat schon einen Befehl erkannt, dann der.
  const bitte = mitFrage && befehle.length === 0 && istBitte(text, stand?.signalwoerter ?? []);
  // Reihenfolge der Auswahl: [Fragen bei einer Bitte] · Befehle · Treffer · [Fragen sonst].
  const vorn = bitte ? 1 : 0;
  const frageNummer = !mitFrage ? -1 : bitte ? 0 : befehle.length + treffer.length;
  const anzahl = befehle.length + treffer.length + (mitFrage ? 1 : 0);
  const befehlNummer = (i: number) => vorn + i;
  const trefferNummer = (i: number) => vorn + befehle.length + i;
  const aktivBefehl = aktiv - vorn;
  const aktivTreffer = aktiv - vorn - befehle.length;
  const aktivId =
    aktiv === frageNummer
      ? `${listeId}-frage`
      : aktivBefehl >= 0 && aktivBefehl < befehle.length
        ? `${listeId}-b${aktivBefehl}`
        : `${listeId}-${aktivTreffer}`;
  // Bei leerer Eingabe: zuletzt Gefragtes und Beispiele als Optionen, darunter die Befehle.
  const leerFragen = useMemo(
    () => (mitFrage || !stand ? [] : [...assistent.verlauf, ...stand.beispiele.filter((b) => !assistent.verlauf.includes(b))]),
    [mitFrage, stand, assistent.verlauf],
  );
  // „Frage an den Assistenten“ ist die Zeile „Fragen“ selbst und steht nicht noch einmal in der Liste.
  const leerBefehle = useMemo(() => (mitFrage || !liste ? [] : liste.befehle.filter((b) => b.ziel !== 'assistent')), [mitFrage, liste]);
  const leerAnzahl = leerFragen.length + leerBefehle.length;
  const leerId = (i: number) => `${listeId}-leer-${i}`;

  const oeffnen = (t: SuchTreffer) => {
    onSchliessen();
    springen({ seite: t.seite, reiter: t.reiter, id: t.id });
  };

  const frageStellen = (frage: string) => {
    if (frage.trim() === '') return;
    setText(frage);
    setBefehl(null);
    fragen(frage);
    setModus('antwort');
  };

  /** Öffnet das Formular eines Befehls (Angaben fehlen oder der Befehl wurde aus der Liste gewählt). */
  const formularZeigen = (b: BefehlAnzeige, werte: Record<string, string>, verworfen: string[], schritte: { text: string }[]) => {
    setBefehlFehler(null);
    setBefehl({ art: 'formular', befehl: b, werte, verworfen, schritte });
  };

  /** Die Vorschau des Kerns für einen ändernden Befehl. Schlägt sie fehl, bleibt das Formular mit dem Grund. */
  const vorschauHolen = (kennung: string, werte: Record<string, string>, verworfen: string[], schritte: { text: string }[]) => {
    setBefehlLaeuft(true);
    setBefehlFehler(null);
    aufrufen('befehl_vorschau', { befehl: kennung, parameter: werte })
      .then((vorschau) => setBefehl({ art: 'vorschau', vorschau, verworfen, schritte }))
      .catch((g: unknown) => {
        const b = liste?.befehle.find((x) => x.kennung === kennung);
        if (b) setBefehl({ art: 'formular', befehl: b, werte, verworfen, schritte });
        setBefehlFehler(fehlertext(g));
      })
      .finally(() => setBefehlLaeuft(false));
  };

  /** Ein Befehl wurde gewählt (Zeile, Enter oder vom Kern aus der Eingabe erkannt). */
  const befehlWaehlen = (v: BefehlVorschlag, schritte: { text: string }[] = []) => {
    if (v.aktion && v.verworfen.length === 0) {
      aktionOeffnen(v.aktion, onSchliessen, frageStellen);
      return;
    }
    const b = liste?.befehle.find((x) => x.kennung === v.befehl);
    if (v.fehlt.length === 0 && v.ziel === 'aendern') vorschauHolen(v.befehl, v.parameter, v.verworfen, schritte);
    else if (b) formularZeigen(b, v.parameter, v.verworfen, schritte);
  };

  /** Das Formular abschicken: ändernde Befehle zur Vorschau, alle anderen prüfen und öffnen. */
  const formularAbsenden = () => {
    if (befehl?.art !== 'formular' || befehlLaeuft) return;
    const { befehl: b, werte, schritte } = befehl;
    const gefuellt = Object.fromEntries(Object.entries(werte).filter(([, w]) => w.trim() !== ''));
    if (b.ziel === 'aendern') {
      vorschauHolen(b.kennung, gefuellt, [], schritte);
      return;
    }
    setBefehlLaeuft(true);
    setBefehlFehler(null);
    aufrufen('befehl_pruefen', { befehl: b.kennung, parameter: gefuellt })
      .then((v) => {
        if (v.aktion && v.verworfen.length === 0) aktionOeffnen(v.aktion, onSchliessen, frageStellen);
        else setBefehlFehler(v.verworfen[0] ?? v.unter);
      })
      .catch((g: unknown) => setBefehlFehler(fehlertext(g)))
      .finally(() => setBefehlLaeuft(false));
  };

  /** „Übernehmen“: Der Kern führt aus; die Meldung danach bietet „Rückgängig“. */
  const ausfuehren = () => {
    if (befehl?.art !== 'vorschau' || befehlLaeuft || !befehl.vorschau.uebernehmbar) return;
    setBefehlLaeuft(true);
    setBefehlFehler(null);
    aufrufen('befehl_ausfuehren', { befehl: befehl.vorschau.befehl, parameter: befehl.vorschau.parameter })
      .then((a) => {
        onSchliessen();
        ausgefuehrtMelden(a);
      })
      .catch((g: unknown) => {
        setBefehlFehler(fehlertext(g));
        setBefehlLaeuft(false);
      });
  };

  const zurSuche = () => {
    setBefehl(null);
    setBefehlFehler(null);
    setModus('suche');
    feld.current?.focus();
  };

  // Der Kern hat in der Eingabe einen Befehl erkannt (mit KI oder nach Stichworten).
  useEffect(() => {
    const b = assistent.befehl;
    if (!b?.vorschlag || assistent.laeuft) return;
    befehlVergessen();
    if (b.vorschau) {
      setBefehlFehler(null);
      setBefehl({ art: 'vorschau', vorschau: b.vorschau, verworfen: b.vorschlag.verworfen, schritte: b.schritte });
    } else {
      befehlWaehlen(b.vorschlag, b.schritte);
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [assistent.befehl, assistent.laeuft]);

  // In der Vorschau steht der Fokus auf „Übernehmen“ (Enter führt aus), sonst im Formular.
  const vorschauOffen = befehl?.art === 'vorschau' ? befehl.vorschau : null;
  useEffect(() => {
    if (vorschauOffen) uebernehmen.current?.focus();
  }, [vorschauOffen]);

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
    if (modus === 'antwort' && !befehl) {
      if (e.key === 'Enter') {
        e.preventDefault();
        frageStellen(text);
      }
      return;
    }
    if (befehl) return;
    if (!mitFrage) {
      const n = leerAnzahl;
      if (e.key === 'ArrowDown' && n > 0) {
        e.preventDefault();
        setLeerAktiv((a) => (a + 1) % n);
      } else if (e.key === 'ArrowUp' && n > 0) {
        e.preventDefault();
        setLeerAktiv((a) => (a <= 0 ? n - 1 : a - 1));
      } else if (e.key === 'Enter') {
        e.preventDefault();
        const f = leerFragen[leerAktiv];
        const b = leerBefehle[leerAktiv - leerFragen.length];
        if (f) frageStellen(f);
        else if (b) formularZeigen(b, {}, [], []);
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
      const b = befehle[aktivBefehl];
      if (b) {
        befehlWaehlen(b);
        return;
      }
      const t = treffer[aktivTreffer];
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
      untertitel="Suchen, einen Befehl wählen – oder sagen, was Sie brauchen"
      onSchliessen={onSchliessen}
      merkmale={{ 'data-suche': '', 'data-befehlsleiste': '', 'data-suche-modus': befehl ? `befehl-${befehl.art}` : modus }}
      fuss={
        befehl ? (
          <>
            <button type="button" className="knopf knopf--klein" onClick={zurSuche}>
              ← Zur Suche
            </button>
            <span className="as-fuss-rechts">
              {befehl.art === 'vorschau' && befehl.vorschau.sprung && (
                <button
                  type="button"
                  className="knopf knopf--text knopf--weiter"
                  data-befehl-sprung
                  onClick={() => {
                    const s = befehl.vorschau.sprung;
                    if (!s) return;
                    onSchliessen();
                    springen({ seite: s.seite, reiter: s.reiter, id: s.id });
                  }}
                >
                  {befehl.vorschau.sprung.text}
                </button>
              )}
              <Knopf stufe="text" leise kuerzel="Esc" onClick={onSchliessen}>
                Verwerfen
              </Knopf>
              {befehl.art === 'formular' && (
                <button type="submit" form={formId} className="knopf knopf--dunkel" disabled={befehlLaeuft} data-befehl-weiter>
                  {befehl.befehl.ziel === 'aendern' ? 'Vorschau zeigen' : 'Öffnen'}
                </button>
              )}
              {befehl.art === 'vorschau' && befehl.vorschau.uebernehmbar && (
                <button
                  ref={uebernehmen}
                  type="button"
                  className="knopf knopf--haupt"
                  disabled={befehlLaeuft}
                  data-befehl-uebernehmen
                  onClick={ausfuehren}
                >
                  Übernehmen
                  <kbd className="kuerzel" aria-hidden="true">
                    Enter
                  </kbd>
                </button>
              )}
            </span>
          </>
        ) : antwortSichtbar ? (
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
            ↑ ↓ wählen · Enter öffnen, ausführen oder fragen · Tab weiter · Esc schließen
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
          aria-expanded={!befehl && modus === 'suche' && (mitFrage ? anzahl > 0 : leerAnzahl > 0)}
          aria-controls={mitFrage ? listeId : `${listeId}-leer`}
          aria-activedescendant={
            befehl || modus !== 'suche' ? undefined : mitFrage ? (anzahl > 0 ? aktivId : undefined) : leerAktiv >= 0 ? leerId(leerAktiv) : undefined
          }
          aria-autocomplete="list"
          placeholder="Suchen, Befehl oder Frage … z. B. „Wann ist die Kfz-Versicherung fällig?“"
          value={text}
          onChange={(e) => {
            setText(e.target.value);
            setModus('suche');
            setBefehl(null);
            setBefehlFehler(null);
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
      {befehl ? (
        <div className="suche__ergebnis bl-bereich" data-befehl-bereich>
          <Schritte schritte={befehl.schritte} />
          <Verworfen saetze={befehl.verworfen} />
          {befehl.art === 'formular' ? (
            <>
              <h3 className="bl-vorschau__titel">{befehl.befehl.name}</h3>
              <BefehlFormular
                befehl={befehl.befehl}
                werte={befehl.werte}
                onWerte={(werte) => setBefehl({ ...befehl, werte })}
                formId={formId}
                onAbsenden={formularAbsenden}
                fehler={befehlFehler}
              />
            </>
          ) : (
            <VorschauKarte vorschau={befehl.vorschau} fehler={befehlFehler} />
          )}
        </div>
      ) : antwortSichtbar ? (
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
          {befehle.length > 0 && (
            <div role="group" aria-label="Befehle">
              <div className="bl-gruppe" aria-hidden="true">
                Befehle
              </div>
              {befehle.map((v, i) => (
                <button
                  key={`${v.befehl}-${v.titel}`}
                  id={`${listeId}-b${i}`}
                  type="button"
                  role="option"
                  tabIndex={-1}
                  aria-selected={befehlNummer(i) === aktiv}
                  className="bl-zeile"
                  data-befehl={v.befehl}
                  onMouseMove={() => setAktiv(befehlNummer(i))}
                  onClick={() => befehlWaehlen(v)}
                >
                  <BefehlZeichen />
                  <span className="bl-zeile__titel">{v.titel}</span>
                  <span className="bl-zeile__unter">{v.unter}</span>
                  <kbd className="bl-zeile__ziel" aria-hidden="true">
                    {v.ziel === 'aendern' ? 'Vorschau' : 'Enter'}
                  </kbd>
                </button>
              ))}
            </div>
          )}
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
          {!mitFrage && (stand || liste) && (
            <div id={`${listeId}-leer`} className="as-vorschlaege" role="listbox" aria-label="Fragen und Befehle">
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
              {leerBefehle.length > 0 && (
                <div role="group" aria-label="Befehle">
                  <div className="bl-gruppe" aria-hidden="true">
                    Befehle
                  </div>
                  {leerBefehle.map((b, i) => {
                    const nr = leerFragen.length + i;
                    return (
                      <button
                        key={b.kennung}
                        id={leerId(nr)}
                        type="button"
                        role="option"
                        tabIndex={-1}
                        aria-selected={nr === leerAktiv}
                        className="bl-zeile"
                        data-befehl-vorlage={b.kennung}
                        onMouseMove={() => setLeerAktiv(nr)}
                        onClick={() => formularZeigen(b, {}, [], [])}
                      >
                        <BefehlZeichen />
                        <span className="bl-zeile__titel">{b.name}</span>
                        <span className="bl-zeile__unter">{b.beschreibung}</span>
                        <span className="bl-zeile__ziel" aria-hidden="true">
                          {b.ziel === 'aendern' ? 'mit Vorschau' : ''}
                        </span>
                      </button>
                    );
                  })}
                </div>
              )}
            </div>
          )}
        </div>
      )}
    </Dialog>
  );
}
