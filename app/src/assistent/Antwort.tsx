// Schritt 8 · A: Was der Assistent zeigt – während er arbeitet (Status mit Wartezeit und
// „Abbrechen“) und danach (Antwortkarte). Alle Texte, Zahlen und Rechenwege kommen fertig aus dem
// Kern; hier wird nichts gerechnet. „Ausführen“ gibt es nicht: Der Hauptknopf öffnet höchstens ein
// vorausgefülltes Formular oder springt an einen Ort – gespeichert wird erst dort, auf Klick.
import { useState } from 'react';
import { fehlertext } from '../api';
import { Diagramm } from '../auswertung/Diagramm';
import type { WertZiel } from '../auswertung/gemeinsam';
import { WertDialog } from '../auswertung/WertDialog';
import '../auswertung/auswertung.css';
import { springen } from '../springen';
import { Dialog } from '../teile/Dialog';
import { Kennzahl } from '../teile/Kennzahl';
import { Rechenweg } from '../teile/Rechenweg';
import type { Kennzahl as KennzahlTyp } from '../vertrag';
import type { AssistentAntwort, AssistentSprung } from '../vertrag/assistent';
import { useKiArbeit } from '../vorschlaege/kiArbeit';
import { formularOeffnen, hatFormular } from './FormularHost';
import { abbrechen, type AssistentZustand } from './zustand';

const QUELLE: Record<string, string> = { ki: 'KI', stichworte: 'Stichworte', vorschau: 'Vorschau · KI' };

/**
 * Während der Assistent arbeitet: Frage, Schritt, Wartezeit, „Abbrechen“. Texte aus dem Kern.
 * „Abbrechen“ steht immer da und trifft genau diese Frage – auch wenn gerade eine andere
 * Arbeit der KI (z. B. „Nach dem Einlesen“) die Statusanzeige unten rechts hat.
 */
export function Arbeitet({ frage, abbrechenGewaehlt }: { frage: string; abbrechenGewaehlt: boolean }) {
  const anzeige = useKiArbeit();
  const [fehler, setFehler] = useState<string | null>(null);
  const eigene = anzeige && anzeige.titel === 'Frage an den Assistenten' ? anzeige : null;
  const wirdAbgebrochen = abbrechenGewaehlt || (eigene?.abbrechen_angefragt ?? false);
  return (
    <section className="as-status" role="status" aria-live="polite" data-assistent-status>
      <div className="as-status__kopf">
        <span className="as-kreisel" aria-hidden="true" />
        <strong>Der Assistent arbeitet an „{frage}“</strong>
      </div>
      <p className="as-status__schritt" data-assistent-schritt>
        {eigene ? [eigene.schritt, eigene.wartezeit].filter((t) => t !== '').join(' · ') : 'Wird vorbereitet …'}
      </p>
      {anzeige && !eigene && (
        <p className="as-status__schritt">Die KI arbeitet daneben noch an „{anzeige.titel}“; die Statusanzeige unten rechts gehört dieser Arbeit.</p>
      )}
      <p className="as-status__hinweis">Sie können dieses Fenster schließen und weiterarbeiten – die Antwort kommt als Meldung.</p>
      {fehler && (
        <p className="hinweis hinweis--fehler" role="alert">
          {fehler}
        </p>
      )}
      <button
        type="button"
        className="knopf knopf--klein"
        disabled={wirdAbgebrochen}
        data-assistent-abbrechen
        onClick={() => {
          abbrechen().catch((g: unknown) => setFehler(fehlertext(g)));
        }}
      >
        {wirdAbgebrochen ? 'Wird abgebrochen …' : 'Abbrechen'}
      </button>
    </section>
  );
}

function sprungAusfuehren(s: AssistentSprung, onSchliessen: () => void) {
  onSchliessen();
  springen({ seite: s.seite, reiter: s.reiter, id: s.id });
}

/** Der eine Hauptknopf der Antwort (rot) – in der Fußleiste des Dialogs. */
export function Hauptknopf({ antwort, onSchliessen }: { antwort: AssistentAntwort; onSchliessen: () => void }) {
  const a = antwort.aktion;
  if (!antwort.knopf) return null;
  const tun = () => {
    if (hatFormular(a)) {
      onSchliessen();
      formularOeffnen(a);
    } else if (a.art === 'seite') {
      sprungAusfuehren(a.sprung, onSchliessen);
    }
  };
  // Bewirkt der Knopf nichts sofort (Regel, deren Buchungen die Kategorie schon haben), ist er umrandet.
  return (
    <button type="button" className={antwort.knopf_haupt ? 'knopf knopf--haupt' : 'knopf'} onClick={tun} data-assistent-knopf>
      {antwort.knopf}
    </button>
  );
}

export function Antwortkarte({ zustand, onSchliessen }: { zustand: AssistentZustand; onSchliessen: () => void }) {
  const [rechenweg, setRechenweg] = useState<KennzahlTyp | null>(null);
  const [wert, setWert] = useState<WertZiel | null>(null);
  if (zustand.laeuft) return <Arbeitet frage={zustand.laeuft} abbrechenGewaehlt={zustand.abbrechen} />;
  if (zustand.fehler) {
    return (
      <div className="hinweis hinweis--fehler" role="alert" data-assistent-fehler>
        {zustand.fehler}
      </div>
    );
  }
  const antwort = zustand.antwort;
  if (!antwort) return null;
  const a = antwort.aktion;
  const kennzahl = (k: KennzahlTyp) => (
    <Kennzahl
      key={k.schluessel}
      titel={k.titel}
      wert={k.betrag}
      schluessel={k.schluessel}
      marke={k.untertitel?.startsWith('vorläufig') ? <span className="pille pille--achtung">vorläufig</span> : undefined}
      untertitel={k.untertitel && !k.untertitel.startsWith('vorläufig') ? k.untertitel : undefined}
      onRechenweg={() => setRechenweg(k)}
    />
  );

  return (
    <article className={`as-karte as-karte--${antwort.ton}`} data-assistent-antwort={a.art} aria-label={`Antwort: ${antwort.titel}`}>
      <header className="as-karte__kopf">
        <h3>{antwort.titel}</h3>
        <span className={`pille${antwort.quelle === 'stichworte' ? '' : ' pille--info'}`} title={antwort.quelle_text}>
          {QUELLE[antwort.quelle] ?? antwort.quelle}
        </span>
      </header>
      <p className={antwort.ton === 'achtung' ? 'hw hw--achtung hw--kasten' : 'as-karte__text'}>{antwort.text}</p>

      {antwort.verworfen.length > 0 && (
        <ul className="hinweis hinweis--info as-verworfen" aria-label="Nicht übernommen" data-assistent-verworfen>
          {antwort.verworfen.map((v) => (
            <li key={v}>{v}</li>
          ))}
        </ul>
      )}

      {antwort.verstanden.length > 0 && a.art !== 'auswertung' && (
        <ul className="as-verstanden" aria-label="Erkannt">
          {antwort.verstanden.map((v) => (
            <li key={v} className="as-chip">
              {v}
            </li>
          ))}
        </ul>
      )}

      {a.art === 'antwort' && (
        <>
          {a.saetze.map((s) => (
            <p key={s} className="as-satz">
              {s}
            </p>
          ))}
          {a.kennzahlen.length > 0 && <div className="kennzahlen as-kennzahlen">{a.kennzahlen.map(kennzahl)}</div>}
        </>
      )}

      {a.art === 'regel' && <p className="as-satz">{a.regel.treffer_text}</p>}

      {a.art === 'auswertung' && (
        <>
          {/* Warnungen („vorläufig“) bleiben sichtbar; weitere Hinweise stehen aufklappbar darunter. */}
          {a.ergebnis.hinweise
            .filter((h) => h.ton === 'achtung')
            .map((h) => (
              <p key={h.text} data-hinweis-stufe="achtung" className="hw hw--achtung hw--kasten as-hinweis-achtung">
                {h.text}
              </p>
            ))}
          {a.ergebnis.hinweise.some((h) => h.ton !== 'achtung') && (
            <details className="as-weitere">
              <summary>Hinweise zur Auswertung ({a.ergebnis.hinweise.filter((h) => h.ton !== 'achtung').length})</summary>
              <ul className="aw-hinweise">
                {a.ergebnis.hinweise
                  .filter((h) => h.ton !== 'achtung')
                  .map((h) => (
                    <li key={h.text} className="hinweis hinweis--info">
                      {h.text}
                    </li>
                  ))}
              </ul>
            </details>
          )}
          <ul className="as-verstanden" aria-label="Filter">
            {a.ergebnis.chips.map((c) => (
              <li key={`${c.feld}${c.wert}`} className="as-chip">
                {c.text}
              </li>
            ))}
          </ul>
          {(a.ergebnis.weitere.length > 0 || a.ergebnis.summe) && (
            <div className="kennzahlen as-kennzahlen">
              {(a.ergebnis.weitere.length > 0 ? a.ergebnis.weitere : a.ergebnis.summe ? [a.ergebnis.summe] : []).map(kennzahl)}
            </div>
          )}
          <div className="as-diagramm">
            <Diagramm ergebnis={a.ergebnis} onWert={setWert} />
          </div>
        </>
      )}

      {a.art === 'buchungen' && (
        <>
          <div className="kennzahlen as-kennzahlen">{kennzahl(a.liste.wert.kennzahl)}</div>
          <p className="karte__hinweis">
            {a.liste.untertitel} · Zeile anklicken öffnet die Buchung.
          </p>
          <div className="as-buchungen" role="list" aria-label="Buchungen">
            {a.liste.zeilen.map((z) => (
              <button
                key={z.id}
                type="button"
                role="listitem"
                className="as-buchung"
                onClick={() => sprungAusfuehren({ text: '', seite: 'geld', reiter: 'buchungen', id: z.id }, onSchliessen)}
              >
                <span className="as-buchung__datum">{z.datum}</span>
                <span className="as-buchung__name">
                  {z.name}
                  <small>{z.kategorie.text}</small>
                </span>
                <span className={`as-buchung__betrag zahl${z.eingang ? ' as-buchung__betrag--ein' : ''}`}>{z.betrag.text}</span>
              </button>
            ))}
          </div>
          {a.liste.hinweis && <p className="karte__hinweis">{a.liste.hinweis}</p>}
        </>
      )}

      {(a.art === 'antwort' || a.art === 'ablehnen') && a.sprung && (
        <div className="as-spruenge">
          <button type="button" className="knopf" onClick={() => sprungAusfuehren(a.sprung!, onSchliessen)}>
            {a.sprung.text}
          </button>
        </div>
      )}

      <p className="as-quelle">{antwort.quelle_text}</p>

      {rechenweg && (
        <Dialog titel={`${rechenweg.titel} – wie gerechnet?`} untertitel="Rechenweg" breite="schmal" onSchliessen={() => setRechenweg(null)}>
          <Rechenweg zeilen={rechenweg.rechenweg} ergebnisTitel={rechenweg.titel} ergebnis={rechenweg.betrag} schluessel={rechenweg.schluessel} />
        </Dialog>
      )}
      {wert && a.art === 'auswertung' && (
        <WertDialog abfrage={a.ergebnis.abfrage} ziel={wert} buchungenMoeglich={a.ergebnis.buchungen_moeglich} onSchliessen={() => setWert(null)} />
      )}
    </article>
  );
}
