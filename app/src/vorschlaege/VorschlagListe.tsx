// Vorschläge aus Buchungen als Liste (R3), auf der Seite Verträge. Gleiche Vorgänge, gleicher
// Status wie in „Zu erledigen“: Eine Antwort hier erledigt sie auch dort.
// Schritt 7 · V: gruppiert (Wohnen, Versicherungen, Kredite, Abos, Sonstiges, Umbuchungen) und
// nach Bedeutung sortiert – beides macht der Kern. Je Eintrag ein Hauptweg, der Rest im Menü „…“.
// Mehrfachauswahl „Ausgewählte anlegen“ (ohne Dialog, mit Meldung und „Rückgängig“), „Mit KI
// einordnen“ als Arbeit im Hintergrund, Ausgeblendetes („wohl kein Vertrag“) mit „Doch anzeigen“.
// Hier wird nichts gerechnet und nichts sortiert.
import { useState } from 'react';
import { datenGeaendert } from '../ansicht';
import { aufrufen, fehlertext } from '../api';
import { Abschnitt } from '../teile/Abschnitt';
import { Hilfe } from '../teile/Hilfe';
import { melden } from '../teile/Meldungen';
import type { VorschlaegeAnsicht, VorschlagEintrag } from '../vertrag/vorschlaege';
import { useKiArbeit } from './kiArbeit';
import { Menue } from './Menue';
import { formularDerAntwort, vorschlagOeffnen } from './oeffnen';
import './vorschlaege.css';

export function VorschlagListe({ ansicht }: { ansicht: VorschlaegeAnsicht }) {
  const [gewaehlt, setGewaehlt] = useState<ReadonlySet<number>>(new Set());
  const [beschaeftigt, setBeschaeftigt] = useState(false);
  const [fehler, setFehler] = useState<string | null>(null);
  const kiStand = useKiArbeit();

  const eintraege = ansicht.gruppen.flatMap((g) => g.eintraege);
  const waehlbar = eintraege.filter((e) => e.sammel);
  const auswahl = waehlbar.filter((e) => gewaehlt.has(e.aufgabe_id)).map((e) => e.aufgabe_id);
  const alleGewaehlt = waehlbar.length > 0 && auswahl.length === waehlbar.length;

  const umschalten = (id: number) =>
    setGewaehlt((alt) => {
      const neu = new Set(alt);
      if (neu.has(id)) neu.delete(id);
      else neu.add(id);
      return neu;
    });

  const antworten = (eintrag: VorschlagEintrag, kennung: string) => {
    const formular = formularDerAntwort(kennung);
    if (formular) {
      vorschlagOeffnen(eintrag.aufgabe_id, formular);
      return;
    }
    setBeschaeftigt(true);
    setFehler(null);
    aufrufen('aufgabe_beantworten', { id: eintrag.aufgabe_id, antwort: kennung })
      .then(() => {
        melden(`Erledigt: ${eintrag.uebersicht.titel} – die Frage kommt für diese Gegenpartei nicht wieder.`);
        datenGeaendert();
      })
      .catch((grund: unknown) => setFehler(fehlertext(grund)))
      .finally(() => setBeschaeftigt(false));
  };

  const anlegen = () => {
    if (auswahl.length === 0) return;
    setBeschaeftigt(true);
    setFehler(null);
    aufrufen('vorschlaege_anlegen', { aufgaben: auswahl })
      .then((ergebnis) => {
        setGewaehlt(new Set());
        datenGeaendert();
        const angelegt = ergebnis.angelegt;
        melden(
          ergebnis.satz,
          ergebnis.fehler.length > 0 ? 'hinweis' : 'gut',
          angelegt.length > 0
            ? {
                text: 'Rückgängig',
                tun: () =>
                  aufrufen('vorschlaege_anlegen_rueckgaengig', { angelegt })
                    .then((satz) => {
                      datenGeaendert();
                      melden(satz);
                    })
                    .catch((grund: unknown) => melden(fehlertext(grund), 'fehler')),
              }
            : undefined,
        );
      })
      .catch((grund: unknown) => setFehler(fehlertext(grund)))
      .finally(() => setBeschaeftigt(false));
  };

  const kiStarten = () => {
    setFehler(null);
    aufrufen('vorschlaege_ki_einordnen', { aufgaben: null }).catch((grund: unknown) => setFehler(fehlertext(grund)));
  };

  const zeigen = (herkunft: string) => {
    setFehler(null);
    aufrufen('vorschlag_zeigen', { herkunft })
      .then((satz) => {
        melden(satz);
        datenGeaendert();
      })
      .catch((grund: unknown) => setFehler(fehlertext(grund)));
  };

  return (
    <div className="vs-liste" data-vorschlag-liste>
      <div className="vs-leiste">
        <p className="vs-leiste__ki" data-vorschlag-ki-stand>
          {ansicht.ki.text}
          <Hilfe titel="Wie ist die Liste geordnet?">{ansicht.sortierung}</Hilfe>
        </p>
        {ansicht.ki.knopf && (
          <button
            type="button"
            className="knopf knopf--klein vs-leiste__ki-knopf"
            disabled={kiStand !== null}
            onClick={kiStarten}
            data-vorschlag-ki-knopf
          >
            {kiStand ? 'Die KI arbeitet …' : ansicht.ki.knopf}
          </button>
        )}
      </div>

      {waehlbar.length > 0 && (
        <div className="vs-auswahl" role="group" aria-label="Mehrere Vorschläge auf einmal anlegen">
          <label className="vs-auswahl__alle">
            <input
              type="checkbox"
              checked={alleGewaehlt}
              ref={(feld) => {
                if (feld) feld.indeterminate = auswahl.length > 0 && !alleGewaehlt;
              }}
              onChange={() => setGewaehlt(alleGewaehlt ? new Set() : new Set(waehlbar.map((e) => e.aufgabe_id)))}
            />
            Alle wählen
          </label>
          <button
            type="button"
            className="knopf knopf--dunkel knopf--klein"
            disabled={auswahl.length === 0 || beschaeftigt}
            onClick={anlegen}
            data-vorschlag-sammel
          >
            {auswahl.length > 0 ? `Ausgewählte anlegen (${auswahl.length})` : 'Ausgewählte anlegen'}
          </button>
          <Hilfe titel="Ausgewählte anlegen">
            Jeder gewählte Vorschlag wird einzeln angelegt – vorausgefüllt wie im Formular (Name, Art, Betrag, Rhythmus,
            Konto, erste Fälligkeit), ohne weiteren Dialog. Laufzeit und Kündigungsfrist ergänzen Sie später im Vertrag.
            Mit „Rückgängig“ in der Meldung ist alles wieder weg.
          </Hilfe>
        </div>
      )}

      {fehler && (
        <div className="hinweis hinweis--fehler" role="alert">
          {fehler}
        </div>
      )}

      {ansicht.gruppen.map((gruppe) => (
        <section key={gruppe.kennung} className="vs-gruppe" aria-label={gruppe.titel} data-vorschlag-gruppe={gruppe.kennung}>
          <h3 className="vs-gruppe__titel">{gruppe.titel}</h3>
          <ul className="vs-gruppe__liste">
            {gruppe.eintraege.map((e) => (
              <Zeile
                key={e.aufgabe_id}
                eintrag={e}
                gewaehlt={gewaehlt.has(e.aufgabe_id)}
                gesperrt={beschaeftigt}
                onWahl={() => umschalten(e.aufgabe_id)}
                onAntwort={(kennung) => antworten(e, kennung)}
              />
            ))}
          </ul>
        </section>
      ))}

      {ansicht.ausgeblendet.length > 0 && (
        <Abschnitt flach titel={ansicht.ausgeblendet_titel} merkmale={{ 'data-vorschlag-ausgeblendet': '' }}>
          <ul className="vs-aus">
            {ansicht.ausgeblendet.map((a) => (
              <li key={a.herkunft} className="vs-aus__zeile">
                <div className="vs-aus__text">
                  <strong>{a.titel}</strong>
                  <span className="vs-aus__zeile-unter">{a.zeile}</span>
                  <span className="vs-aus__grund">{a.grund}</span>
                </div>
                <button type="button" className="knopf knopf--klein" onClick={() => zeigen(a.herkunft)}>
                  Doch anzeigen
                </button>
              </li>
            ))}
          </ul>
        </Abschnitt>
      )}
    </div>
  );
}

interface ZeileEigenschaften {
  eintrag: VorschlagEintrag;
  gewaehlt: boolean;
  gesperrt: boolean;
  onWahl: () => void;
  onAntwort: (kennung: string) => void;
}

function Zeile({ eintrag: e, gewaehlt, gesperrt, onWahl, onAntwort }: ZeileEigenschaften) {
  const u = e.uebersicht;
  const ton = u.sicherheit_ton === 'leise' ? 'neutral' : u.sicherheit_ton;
  const neben = e.weitere.length === 1 ? e.weitere[0] : undefined;
  return (
    <li className={`vs-zeile${gewaehlt ? ' vs-zeile--gewaehlt' : ''}`} data-vorschlag={e.aufgabe_id} title={e.text}>
      <input
        type="checkbox"
        className="vs-zeile__wahl"
        aria-label={`${u.titel} auswählen`}
        checked={gewaehlt}
        disabled={!e.sammel || gesperrt}
        onChange={onWahl}
      />
      <div className="vs-zeile__haupt">
        <div className="vs-zeile__kopf">
          <strong className="vs-zeile__titel">{u.titel}</strong>
          {u.anbieter && <span className="vs-zeile__anbieter">{u.anbieter}</span>}
        </div>
        <div className="vs-zeile__unter">
          <span>{u.konto}</span>
          <span>{u.zahlungen}</span>
          <span>nächste {u.naechste}</span>
          <span className={`pille pille--${ton}`} title={u.sicherheit_quelle}>
            {u.sicherheit}
          </span>
          {u.von_ki && <span className="pille pille--info">von der KI eingeordnet</span>}
        </div>
        {u.aenderung && (
          <p data-hinweis-stufe="achtung" className="hw hw--achtung hw--kasten vs-hinweis--achtung" data-vorschlag-aenderung>
            <span aria-hidden="true">▴</span> {u.aenderung}
          </p>
        )}
        {u.doppelt && <p className="vs-hinweis">{u.doppelt}</p>}
        {u.hinweis && <p className="vs-hinweis">{u.hinweis}</p>}
        {u.ki_hinweis && <p className="vs-hinweis vs-hinweis--ki">{u.ki_hinweis}</p>}
      </div>
      <div className="vs-zeile__betrag">
        <span className="zahl">{u.betrag.text}</span>
        <span className="vs-zeile__rhythmus">{u.rhythmus}</span>
      </div>
      <div className="vs-zeile__wege">
        <button type="button" className="knopf knopf--klein" disabled={gesperrt} onClick={() => onAntwort(e.hauptweg.kennung)}>
          {e.hauptweg.text}
        </button>
        {/* Bei nur einer weiteren Antwort kein Menü, sondern ein kleiner umrandeter Knopf. */}
        {neben ? (
          <button
            type="button"
            className="knopf knopf--klein"
            disabled={gesperrt}
            onClick={() => onAntwort(neben.kennung)}
            aria-label={`${u.titel}: ${neben.text}`}
            data-vorschlag-neben
          >
            {neben.text}
          </button>
        ) : (
          <Menue titel={u.titel} punkte={e.weitere} gesperrt={gesperrt} onWahl={onAntwort} />
        )}
      </div>
    </li>
  );
}
