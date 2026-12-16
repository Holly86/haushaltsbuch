// System › KI und Automatik und System › Anbindungen (V6). Zwei Teile einer Seite:
// - „Automatik und Datenschutz“ (Seitenleiste: KI und Automatik): Schwellen, Schwärzen, Vorbereiten,
//   automatische Schritte, Protokoll – je als aufklappbarer Abschnitt.
// - „Anbindungen“: KI, Paperless, Ordner – je als aufklappbarer Abschnitt, Ändern im Dialog.
// Alte Adressen (…&reiter=protokoll, anbindung-und-kosten, paperless, ordner) führen über
// `WEITERLEITUNGEN` (bereiche.ts) zum Teil und klappen den passenden Abschnitt auf; `bank` (seit
// Schritt 6 ausgebaut) öffnet die Anbindungen wie ohne Ziel.
// Die Seite zeigt nur an: Jede Zahl und jeder Satz kommt fertig aus dem Kern (kern::ki::ansicht).
import { useEffect, useState } from 'react';
import { aufrufen, fehlertext } from '../api';
import { useAnsicht } from '../ansicht';
import { reiterAusAdresse } from '../bereiche';
import '../einstellungen/einstellungen.css';
import { Anbindung } from '../ki/Anbindung';
import { Automatik } from '../ki/Automatik';
import { kiZustandGeaendert } from '../ki/erklaerenZustand';
import '../ki/ki.css';
import { OrdnerEinstellungen } from '../ordner/OrdnerEinstellungen';
import { PaperlessEinstellungen } from '../paperless/PaperlessEinstellungen';
import { Abschnitt } from '../teile/Abschnitt';
import { useUnterseite } from '../unterseite';
import type { KiAnsicht } from '../vertrag/ki';

/** Hat dieser Teil schon Inhalt? Erst auf true setzen, wenn er fertig ist. */
export const VERFUEGBAR = true;

const NAMEN = ['Automatik und Datenschutz', 'Anbindungen'];

/** Was die Teile gemeinsam brauchen: die Ansicht und ein Weg, sie zu ändern. */
export interface KiTeil {
  ansicht: KiAnsicht;
  /** Nichts ändern: nur zum Ansehen geöffnet oder gerade beschäftigt. */
  gesperrt: boolean;
  /** Führt einen Befehl aus, der die neue Ansicht liefert. Gibt bei Erfolg `true` zurück. */
  aendern: (arbeit: () => Promise<KiAnsicht>) => Promise<boolean>;
  /** Setzt eine Einstellung `ki.…`. */
  setzen: (schluessel: string, wert: string) => Promise<boolean>;
  /** Fehler der letzten Änderung (für Dialoge, die ihn selbst zeigen). */
  fehler: string | null;
}

export function Ki() {
  // Die Kennung aus der Adresse beim Öffnen: alte Teile (protokoll, paperless …) wählen den Abschnitt.
  const [ziel] = useState(reiterAusAdresse);
  const [reiter] = useUnterseite(NAMEN);
  return reiter === 'Anbindungen' ? <Anbindungen ziel={ziel} /> : <KiUndAutomatik ziel={ziel} />;
}

/** Ansicht der KI laden und ändern (für beide Teile). */
function useKi() {
  const { daten, fehler, setzen: ansichtSetzen } = useAnsicht('ki_ansicht');
  const [beschaeftigt, setBeschaeftigt] = useState(false);
  const [aenderFehler, setAenderFehler] = useState<string | null>(null);

  async function aendern(arbeit: () => Promise<KiAnsicht>): Promise<boolean> {
    setBeschaeftigt(true);
    setAenderFehler(null);
    try {
      ansichtSetzen(await arbeit());
      // T3: „Erklären“ am Rechenweg zeigt sich nur, wenn die KI bereit ist.
      kiZustandGeaendert();
      return true;
    } catch (grund) {
      setAenderFehler(fehlertext(grund));
      return false;
    } finally {
      setBeschaeftigt(false);
    }
  }

  const setzen = (schluessel: string, wert: string) =>
    aendern(() => aufrufen('ki_einstellung_setzen', { schluessel, wert }));

  const teil: KiTeil | null = daten
    ? { ansicht: daten, gesperrt: beschaeftigt || daten.nur_lesen, aendern, setzen, fehler: aenderFehler }
    : null;
  return { teil, fehler, aenderFehler };
}

function Fehler({ text }: { text: string | null }) {
  return text ? (
    <div className="hinweis hinweis--fehler" role="alert">
      {text}
    </div>
  ) : null;
}

function KiUndAutomatik({ ziel }: { ziel: string | null }) {
  const { teil, fehler, aenderFehler } = useKi();
  return (
    <>
      <Fehler text={fehler} />
      <Fehler text={aenderFehler} />
      {teil && <Automatik {...teil} ziel={ziel} />}
    </>
  );
}

function Anbindungen({ ziel }: { ziel: string | null }) {
  const { teil, fehler } = useKi();
  // Ohne Ziel aus der Adresse ist die KI offen (sonst wie zuletzt gemerkt); mit Ziel genau dieses.
  const mitZiel = ziel === 'paperless' || ziel === 'ordner';
  const kiOffen = !mitZiel;
  // Sprung zu einem Abschnitt weiter unten: dorthin rollen, sobald er gezeichnet ist (einmal).
  const geladen = teil !== null;
  useEffect(() => {
    if (!mitZiel || !geladen) return;
    document.querySelector(`[data-anbindung="${ziel}"]`)?.scrollIntoView({ block: 'start' });
  }, [mitZiel, ziel, geladen]);
  return (
    <div className="sy-stapel">
      <Fehler text={fehler} />
      <Abschnitt
        titel="KI"
        merken={mitZiel ? undefined : 'anbindungen.ki'}
        offen={kiOffen}
        status={
          teil && (
            <span className={`pille pille--${teil.ansicht.anbindung.ton}`} data-ki-zustand>
              {teil.ansicht.anbindung.zustand}
            </span>
          )
        }
        kurz="Anbieter, Schlüssel, Budget und Kosten der KI"
        rechts={
          teil &&
          (teil.ansicht.anbindung.kostenlos ? (
            // Schritt 10 · C: Ein lokales (kostenloses) Modell hat keine Kosten zu zeigen.
            <span className="klein" data-ki-ohne-kosten>
              keine Kosten
            </span>
          ) : (
            <span className="klein">
              {teil.ansicht.kosten.titel}:{' '}
              <span className="zahl" data-kennzahl={teil.ansicht.kosten.schluessel}>
                {teil.ansicht.kosten.betrag.text}
              </span>
            </span>
          ))
        }
        merkmale={{ 'aria-label': 'KI', 'data-anbindung': 'ki' }}
      >
        {teil && <Anbindung {...teil} />}
      </Abschnitt>
      <PaperlessEinstellungen offen={ziel === 'paperless'} />
      <OrdnerEinstellungen offen={ziel === 'ordner'} />
    </div>
  );
}
