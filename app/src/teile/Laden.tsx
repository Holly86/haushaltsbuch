// Schritt 7 · B: Laden und Fehler – für alle Seiten gleich, ohne dass eine Seite selbst etwas tun muss.
//
// - `Ladebalken`: schmaler Balken unter der Kopfleiste, sobald ein Aufruf des Kerns länger als 300 ms läuft.
// - `SeitenBereich`: umschließt die Seite. Bleibt ihr Inhalt länger als 1 s aus (die Seite ist leer oder
//   eine ihrer Ansichten wartet noch), steht dort „Lädt …“ mit Kreisel; dauert es sehr lange, ein Satz,
//   warum, und „Erneut laden“. Scheitert das Laden, eine Fehlermeldung mit „Erneut laden“.
//   Grundlage: `api.ts` (welche Aufrufe laufen, welcher zuletzt scheiterte) und `useAnsicht` (welche
//   Ansicht der Seite noch wartet oder gescheitert ist).
// - `LadeFehler`: dieselbe Fehlermeldung zum direkten Einsetzen (z. B. Start).
import { useCallback, useEffect, useMemo, useRef, useState, type ReactNode } from 'react';
import { aufrufeBeobachten, laufendeAufrufe, letzterFehlschlag } from '../api';
import { AnsichtRegisterKontext, type AnsichtRegister, type AnsichtStand } from '../ansicht';
import './laden.css';

/** Ab so lange läuft ein Aufruf, bevor der Balken erscheint. */
export const BALKEN_AB_MS = 300;
/** Ab so lange ohne Inhalt zeigt der Seitenbereich „Lädt …“. */
export const LAEDT_AB_MS = 1000;
/** Ab so lange sagt „Lädt …“, dass es länger dauert, und bietet „Erneut laden“. */
export const LANGE_AB_MS = 10_000;

/** Ältester laufender Aufruf: seit wann (performance.now()) – oder null, wenn nichts läuft. */
function aeltesterAufruf(): number | null {
  const alle = laufendeAufrufe();
  return alle.length === 0 ? null : Math.min(...alle.map((a) => a.seit));
}

/** Löst nach `ms` einmal `f` aus (oder nie, bei null). */
function useWecker(ms: number | null, f: () => void): void {
  useEffect(() => {
    if (ms === null) return;
    const uhr = window.setTimeout(f, Math.max(0, ms));
    return () => window.clearTimeout(uhr);
  }, [ms, f]);
}

/** Schmaler, laufender Balken unter der Kopfleiste, solange der Kern an etwas arbeitet. */
export function Ladebalken() {
  const [, neu] = useState(0);
  const anstossen = useCallback(() => neu((n) => n + 1), []);
  useEffect(() => aufrufeBeobachten(anstossen), [anstossen]);
  const seit = aeltesterAufruf();
  const alter = seit === null ? null : performance.now() - seit;
  const sichtbar = alter !== null && alter >= BALKEN_AB_MS;
  useWecker(alter !== null && !sichtbar ? BALKEN_AB_MS - alter : null, anstossen);
  if (!sichtbar) return null;
  return (
    <div className="ladebalken" role="progressbar" aria-label="Das Programm arbeitet" data-ladebalken>
      <span className="ladebalken__lauf" />
    </div>
  );
}

/**
 * Schritt 10 · B: Schimmer – Platzhalter in Form des Inhalts, solange ein Abschnitt lädt
 * (`zeilen` Zeilen unterschiedlicher Breite; `zahl` = Platz einer großen Zahl).
 */
export function Schimmer({ zeilen = 3, zahl = false, text = 'Lädt …' }: { zeilen?: number; zahl?: boolean; text?: string }) {
  const breiten = ['92%', '78%', '85%', '64%', '88%', '71%'];
  return (
    <div className="schimmer-stapel" role="status" aria-live="polite" data-schimmer>
      <span className="nur-vorlesen">{text}</span>
      {zahl && <span className="schimmer schimmer--zahl" aria-hidden="true" />}
      {Array.from({ length: zeilen }, (_, i) => (
        <span key={i} className="schimmer" style={{ width: breiten[i % breiten.length] }} aria-hidden="true" />
      ))}
    </div>
  );
}

/** Zeichen und „Lädt …“ (auch für Dialoge und Abschnitte, die selbst warten). */
export function Laedt({ text = 'Lädt …', lang = false, onErneut }: { text?: string; lang?: boolean; onErneut?: () => void }) {
  return (
    <div className="seite-laedt" role="status" aria-live="polite" data-laden-seite>
      <span className="kreisel" aria-hidden="true" />
      <span className="seite-laedt__text">
        <strong>{text}</strong>
        {lang && (
          <span className="seite-laedt__unter">
            Das dauert länger als sonst. Vermutlich arbeitet das Programm gerade an etwas anderem (zum Beispiel die
            KI); die Seite erscheint, sobald es fertig ist.
          </span>
        )}
      </span>
      {lang && onErneut && (
        <button type="button" className="knopf knopf--klein" onClick={onErneut}>
          Erneut laden
        </button>
      )}
    </div>
  );
}

/** Fehlermeldung beim Laden mit „Erneut laden“. */
export function LadeFehler({ text, onErneut }: { text: string | null; onErneut: () => void }) {
  return (
    <div className="hinweis hinweis--fehler lade-fehler" role="alert" data-lade-fehler>
      <span>
        <strong>Diese Seite konnte nicht geladen werden.</strong>
        {text && <span className="lade-fehler__text"> {text}</span>}
      </span>
      <button type="button" className="knopf knopf--klein" onClick={onErneut} data-erneut-laden>
        Erneut laden
      </button>
    </div>
  );
}

type Anzeige =
  | { art: 'nichts' }
  | { art: 'laedt'; lang: boolean }
  | { art: 'fehler'; text: string | null }
  | { art: 'leer' };

function gleich(a: Anzeige, b: Anzeige): boolean {
  return JSON.stringify(a) === JSON.stringify(b);
}

/** Hat der Bereich sichtbaren Inhalt? Text, Bilder, Felder oder Knöpfe zählen. */
function hatInhalt(el: HTMLElement): boolean {
  if ((el.textContent ?? '').trim() !== '') return true;
  return el.querySelector('img, svg, input, select, textarea, button, canvas') !== null;
}

interface Eigenschaften {
  /** Wechselt mit der Seite (und nach „Erneut laden“): Die Zeitmessung beginnt dann neu. */
  schluessel: string;
  onErneut: () => void;
  children: ReactNode;
}

/** Umschließt die Seite und sorgt dafür, dass sie nie leer ohne Anzeige bleibt. */
export function SeitenBereich({ schluessel, onErneut, children }: Eigenschaften) {
  const behaelter = useRef<HTMLDivElement>(null);
  const ansichten = useRef(new Map<symbol, AnsichtStand>());
  const beginn = useRef(performance.now());
  const [anzeige, setAnzeige] = useState<Anzeige>({ art: 'nichts' });
  const [wecker, setWecker] = useState<number | null>(null);

  const auswerten = useCallback(() => {
    const el = behaelter.current;
    if (!el) return;
    const jetzt = performance.now();
    const staende = [...ansichten.current.values()];
    const wartet = staende.some((s) => s.wartet);
    const ansichtFehler = staende.find((s) => s.fehler !== null)?.fehler ?? null;
    const leer = !hatInhalt(el);
    const seit = aeltesterAufruf();
    let naechste: number | null = null;
    let neu: Anzeige = { art: 'nichts' };

    if (seit !== null && (leer || wartet)) {
      // Erst nach 1 s ohne Inhalt „Lädt …“ – vorher nur der Balken oben.
      const start = Math.max(seit, beginn.current);
      const alter = jetzt - start;
      if (alter >= LAEDT_AB_MS) neu = { art: 'laedt', lang: alter >= LANGE_AB_MS };
      naechste = alter < LAEDT_AB_MS ? LAEDT_AB_MS - alter : alter < LANGE_AB_MS ? LANGE_AB_MS - alter : null;
    } else if (ansichtFehler !== null) {
      // Zeigt die Seite denselben Satz schon selbst, steht er nicht zweimal da.
      const schonDa = [...el.querySelectorAll('[role="alert"]')].some((a) => (a.textContent ?? '').includes(ansichtFehler));
      neu = { art: 'fehler', text: schonDa ? null : ansichtFehler };
    } else if (leer && seit === null) {
      const fehlschlag = letzterFehlschlag();
      if (fehlschlag && fehlschlag.zeit >= beginn.current) {
        neu = { art: 'fehler', text: fehlschlag.text };
      } else {
        // Nichts läuft, nichts scheiterte, und doch ist die Seite leer: nicht still so lassen.
        const alter = jetzt - beginn.current;
        if (alter >= LAEDT_AB_MS) neu = { art: 'leer' };
        else naechste = LAEDT_AB_MS - alter;
      }
    }
    setAnzeige((alt) => (gleich(alt, neu) ? alt : neu));
    setWecker(naechste === null ? null : jetzt + naechste);
  }, []);

  // Neue Seite oder „Erneut laden“: Zeit neu messen.
  useEffect(() => {
    beginn.current = performance.now();
    auswerten();
  }, [schluessel, auswerten]);

  // Aufrufe beginnen und enden, Inhalt ändert sich: neu auswerten (gebündelt je Bild).
  useEffect(() => {
    let bild = 0;
    const bald = () => {
      if (bild) return;
      bild = window.requestAnimationFrame(() => {
        bild = 0;
        auswerten();
      });
    };
    const abmelden = aufrufeBeobachten(bald);
    const beobachter = new MutationObserver(bald);
    if (behaelter.current) {
      beobachter.observe(behaelter.current, { childList: true, subtree: true, characterData: true });
    }
    return () => {
      abmelden();
      beobachter.disconnect();
      if (bild) window.cancelAnimationFrame(bild);
    };
  }, [auswerten]);

  useWecker(wecker === null ? null : wecker - performance.now(), auswerten);

  const register = useMemo<AnsichtRegister>(
    () => ({
      melden: (kennung, stand) => {
        if (stand) ansichten.current.set(kennung, stand);
        else ansichten.current.delete(kennung);
        auswerten();
      },
    }),
    [auswerten],
  );

  return (
    <>
      {anzeige.art === 'laedt' && <Laedt lang={anzeige.lang} onErneut={onErneut} />}
      {anzeige.art === 'fehler' && <LadeFehler text={anzeige.text} onErneut={onErneut} />}
      {anzeige.art === 'leer' && (
        <div className="hinweis hinweis--info lade-fehler" role="status" data-lade-leer>
          <span>Diese Seite zeigt gerade nichts an.</span>
          <button type="button" className="knopf knopf--klein" onClick={onErneut} data-erneut-laden>
            Erneut laden
          </button>
        </div>
      )}
      <AnsichtRegisterKontext.Provider value={register}>
        <div className="seitenbereich" ref={behaelter} data-seitenbereich aria-busy={anzeige.art === 'laedt'}>
          {children}
        </div>
      </AnsichtRegisterKontext.Provider>
    </>
  );
}
