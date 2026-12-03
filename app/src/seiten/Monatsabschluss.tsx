// P2 · Geld › Monatsabschluss (docs/PLAN-SCHRITT-2.md). Nur dieses Arbeitspaket ändert diese Datei.
// Je Konto Anfang + Eingänge − Ausgänge = Ende, verglichen mit dem Nachweis; offene Punkte getrennt;
// geführter Abschluss mit Rückfragen in der Mitte. Alle Zahlen und Texte kommen fertig aus dem Kern.
import { useCallback, useState } from 'react';
import { Frage } from '../abschluss/Frage';
import { KontoPanel } from '../abschluss/KontoPanel';
import { useAbschluss } from '../abschluss/laden';
import { MonatInZahlen } from '../abschluss/MonatInZahlen';
import { NachtragPanel } from '../abschluss/NachtragPanel';
import { OffenePunkte, SprungKnopf } from '../abschluss/OffenePunkte';
import { Saldentabelle } from '../abschluss/Saldentabelle';
import '../abschluss/abschluss.css';
import { datenGeaendert } from '../ansicht';
import { KopfKontext, MonatWahl } from '../plan/MonatImKopf';
import { kontextLesen, kontextSetzen } from '../teile/ImKopf';
import '../plan/plan.css';
import { Abschnitt } from '../teile/Abschnitt';
import { aufrufen, fehlertext } from '../api';
import { reiterAusAdresse } from '../bereiche';
import { idAusAdresse } from '../springen';
import { Rechenweg } from '../teile/Rechenweg';
import { Seitenpanel } from '../teile/Seitenpanel';
import type { Kennzahl } from '../vertrag';
import type { AbschlussAnsicht, DifferenzKarte } from '../vertrag/abschluss';

/** Hat dieser Teil schon Inhalt? Erst auf true setzen, wenn er fertig ist. */
export const VERFUEGBAR = true;

type Panel = { art: 'konto'; id: number } | { art: 'kennzahl'; kennzahl: Kennzahl } | { art: 'nachtrag' } | null;
type Rueckfrage =
  | { art: 'abschliessen' }
  | { art: 'kontrollbuchung'; karte: DifferenzKarte }
  | { art: 'oeffnen' }
  | { art: 'begruenden'; kontoId: number; name: string }
  | null;

/** Sprung „→“ aus „Zu erledigen“ (Bezug Monat, Id 202611) wählt gleich den Monat. */
function monatAusAdresse(): string | null {
  const id = idAusAdresse();
  if (id === null || reiterAusAdresse() !== 'monatsabschluss') return null;
  const monat = id % 100;
  return `${Math.floor(id / 100)}-${monat < 10 ? '0' : ''}${monat}`;
}

export function Monatsabschluss() {
  // Ohne Sprung gilt der Monat, der in dieser Sitzung zuletzt gewählt war (Buchungen, Monatsblatt);
  // sonst wählt der Kern den ältesten offenen Monat. Ist ein älterer offen, zeigt die Seite das an.
  const [monat, setMonat] = useState<string | null>(() => monatAusAdresse() ?? kontextLesen('zeitraum'));
  const { ansicht, fehler: ladefehler, setzen } = useAbschluss(monat);
  const [panel, setPanel] = useState<Panel>(null);
  const [frage, setFrage] = useState<Rueckfrage>(null);
  const [fehler, setFehler] = useState<string | null>(null);

  const panelSchliessen = useCallback(() => {
    setPanel((bisher) => {
      if (bisher?.art === 'konto') {
        requestAnimationFrame(() => document.querySelector<HTMLElement>(`[data-abschluss-zeile="${bisher.id}"]`)?.focus());
      }
      return null;
    });
    setFehler(null);
  }, []);

  const wechseln = (ziel: string | null) => {
    if (ziel === null) return;
    setPanel(null);
    setFrage(null);
    setFehler(null);
    setMonat(ziel);
    kontextSetzen('zeitraum', ziel);
  };

  /** Änderung ausführen: Antwort ist schon die neue Ansicht. */
  const ausfuehren = (aufruf: Promise<AbschlussAnsicht>, danach?: () => void) => {
    setFehler(null);
    aufruf
      .then((neu) => {
        setzen(neu);
        setFrage(null);
        danach?.();
        datenGeaendert();
      })
      .catch((grund: unknown) => setFehler(fehlertext(grund)));
  };

  if (!ansicht) {
    return ladefehler ? (
      <div className="hinweis hinweis--fehler" role="alert">
        {ladefehler}
      </div>
    ) : null;
  }

  const a = ansicht;
  const knopf = a.abschliessen;
  const gewaehlt = panel?.art === 'konto' ? (a.zeilen.find((z) => z.konto_id === panel.id) ?? null) : null;

  return (
    <div className="abschluss">
      <KopfKontext>
        <MonatWahl
          onVorher={a.vorher === null ? null : () => wechseln(a.vorher)}
          onNachher={a.nachher === null ? null : () => wechseln(a.nachher)}
        >
          <span className="monat-wahl__name" aria-live="polite" data-monat-titel>
            {a.titel}
          </span>
        </MonatWahl>
      </KopfKontext>
      <div className="abschluss-leiste">
        <span className={`pille pille--${a.status_ton}`}>{a.status}</span>
        {a.status_text && <span className="abschluss-leiste__text">{a.status_text}</span>}
        <span className="abschluss-leiste__offen">{a.noch_offen}</span>
        {a.abgeschlossen && (
          <button type="button" className="knopf" onClick={() => setPanel({ art: 'nachtrag' })}>
            Nachtrag erfassen
          </button>
        )}
        {a.wieder_oeffnen && (
          <button type="button" className="knopf" onClick={() => setFrage({ art: 'oeffnen' })}>
            {a.wieder_oeffnen}
          </button>
        )}
        {knopf && (
          <button
            type="button"
            className="knopf knopf--haupt"
            disabled={!knopf.moeglich}
            aria-describedby={knopf.grund ? 'abschluss-grund' : undefined}
            onClick={() => setFrage({ art: 'abschliessen' })}
          >
            {knopf.text}
          </button>
        )}
      </div>
      {a.aelter_offen && (
        <div className="hinweis hinweis--achtung abschluss-aelter" role="status" data-aelter-offen>
          <span>{a.aelter_offen.text}</span>
          <button type="button" className="knopf" onClick={() => wechseln(a.aelter_offen?.monat ?? null)}>
            {a.aelter_offen.knopf}
          </button>
        </div>
      )}
      {knopf?.grund && (
        <p className="abschluss-grund" id="abschluss-grund">
          {knopf.grund}
        </p>
      )}

      {a.meldung && (
        <div className="hinweis hinweis--gut" role="status">
          {a.meldung}
        </div>
      )}
      {fehler && frage === null && panel?.art !== 'nachtrag' && !gewaehlt && (
        <div className="hinweis hinweis--fehler" role="alert">
          {fehler}
        </div>
      )}

      <div className="abschluss-schritte" aria-label="Schritte zum Abschluss">
        {a.schritte.map((s, i) => (
          <div key={s.titel} className="karte abschluss-schritt" data-erledigt={s.erledigt}>
            <span className={`abschluss-schritt__zeichen abschluss-schritt__zeichen--${s.erledigt ? 'gut' : 'offen'}`}>
              {s.erledigt ? '✓' : '!'}
            </span>
            <span>
              <span className="abschluss-schritt__titel">
                <span className="nur-vorlesen">{`Schritt ${i + 1}, ${s.erledigt ? 'erledigt' : 'offen'}: `}</span>
                {s.titel}
              </span>
              <span className="abschluss-schritt__text">{s.text}</span>
            </span>
          </div>
        ))}
      </div>

      <Saldentabelle ansicht={a} gewaehlt={gewaehlt?.konto_id ?? null} onWahl={(id) => setPanel({ art: 'konto', id })} />

      {a.differenzen.map((d) => (
        <section key={d.konto_id} className="karte abschluss-differenz" aria-label={d.titel}>
          <div className="abschluss-differenz__text">
            <h2 className="abschluss-differenz__titel">{d.titel}</h2>
            <p>{d.text}</p>
          </div>
          <div className="abschluss-differenz__knoepfe">
            <button
              type="button"
              className="knopf knopf--dunkel"
              onClick={() => setFrage({ art: 'kontrollbuchung', karte: d })}
            >
              Kontrollbuchung anlegen
            </button>
            <SprungKnopf sprung={d.sprung} />
          </div>
        </section>
      ))}

      {a.abgeschlossen && (
        <Abschnitt
          titel="Nachträge seit dem Abschluss"
          merken="abschluss.nachtraege"
          status={<span className="pille pille--neutral">{a.nachtraege.length}</span>}
          merkmale={{ 'aria-label': 'Nachträge seit dem Abschluss' }}
        >
          {a.nachtraege.length === 0 ? (
            <p className="karte__leer">Keine Nachträge. Der Monat steht so, wie er abgeschlossen wurde.</p>
          ) : (
            <ul className="abschluss-gruppe__liste">
              {a.nachtraege.map((n) => (
                <li key={n.id} className="abschluss-punkt">
                  <span className="abschluss-punkt__text">
                    {n.datum} · {n.konto} · {n.text}
                  </span>
                  <span className="abschluss-punkt__zusatz">
                    {n.grund} ({n.herkunft})
                  </span>
                  <span className="zahl rechts abschluss-punkt__betrag">{n.betrag.text}</span>
                  <span className="abschluss-punkt__knoepfe" />
                </li>
              ))}
            </ul>
          )}
        </Abschnitt>
      )}

      <OffenePunkte
        gruppen={a.gruppen}
        aendern={!a.abgeschlossen}
        onKeinBeleg={(umsatzId) => ausfuehren(aufrufen('abschluss_beleg_nicht_noetig', { monat: a.monat, umsatzId }))}
      />

      <MonatInZahlen zahlen={a.kennzahlen} onRechenweg={(kennzahl) => setPanel({ art: 'kennzahl', kennzahl })} />

      {gewaehlt && (
        <KontoPanel
          key={`${a.monat}-${gewaehlt.konto_id}`}
          zeile={gewaehlt}
          endeTitel={a.ende_titel}
          onSchliessen={panelSchliessen}
          onZaehlen={(betrag) =>
            ausfuehren(
              aufrufen('abschluss_bestand_zaehlen', { monat: a.monat, kontoId: gewaehlt.konto_id, betrag }),
              panelSchliessen,
            )
          }
          fehler={frage === null ? fehler : null}
          onBegruenden={() => setFrage({ art: 'begruenden', kontoId: gewaehlt.konto_id, name: gewaehlt.name })}
        />
      )}
      {panel?.art === 'kennzahl' && (
        <Seitenpanel titel={panel.kennzahl.titel} untertitel={a.titel} onSchliessen={panelSchliessen}>
          <div className="seitenpanel__gross">
            <span className="kennzahl__titel">{a.titel}</span>
            <span className="kennzahl__wert zahl" data-kennzahl={panel.kennzahl.schluessel}>
              {panel.kennzahl.betrag.text}
            </span>
          </div>
          <h3 className="abschnitt-titel">Wie gerechnet?</h3>
          <Rechenweg
            zeilen={panel.kennzahl.rechenweg}
            ergebnisTitel={panel.kennzahl.titel}
            ergebnis={panel.kennzahl.betrag}
            schluessel={panel.kennzahl.schluessel}
          />
        </Seitenpanel>
      )}
      {panel?.art === 'nachtrag' && (
        <NachtragPanel
          ansicht={a}
          fehler={fehler}
          onSchliessen={panelSchliessen}
          onBuchen={(nachtrag) =>
            ausfuehren(aufrufen('abschluss_nachtrag', { monat: a.monat, nachtrag }), () => setPanel(null))
          }
        />
      )}

      {frage?.art === 'abschliessen' && knopf && (
        <Frage
          titel={knopf.frage_titel}
          text={knopf.frage_text}
          ja={knopf.text}
          fehler={fehler}
          onNein={() => {
            setFrage(null);
            setFehler(null);
          }}
          onJa={() =>
            ausfuehren(aufrufen('abschluss_abschliessen', { monat: a.monat, ohneNachweis: knopf.ohne_nachweis }))
          }
        />
      )}
      {frage?.art === 'kontrollbuchung' && (
        <Frage
          titel="Kontrollbuchung anlegen?"
          text={frage.karte.frage}
          ja="Kontrollbuchung anlegen"
          fehler={fehler}
          onNein={() => {
            setFrage(null);
            setFehler(null);
          }}
          onJa={() =>
            ausfuehren(aufrufen('abschluss_kontrollbuchung', { monat: a.monat, kontoId: frage.karte.konto_id }))
          }
        />
      )}
      {frage?.art === 'oeffnen' && a.wieder_oeffnen && (
        <Frage
          titel={`${a.titel} wieder öffnen?`}
          text="Danach lässt sich im Monat wieder normal buchen. Der Grund steht im Protokoll; zum Schluss bitte erneut abschließen."
          ja={a.wieder_oeffnen}
          feld="Grund"
          fehler={fehler}
          onNein={() => {
            setFrage(null);
            setFehler(null);
          }}
          onJa={(grund) => ausfuehren(aufrufen('abschluss_wieder_oeffnen', { monat: a.monat, grund }))}
        />
      )}
      {frage?.art === 'begruenden' && (
        <Frage
          titel={`Differenz bei ${frage.name} begründen`}
          text="Die Änderung seit dem Abschluss wird mit diesem Grund als Nachtrag festgehalten."
          ja="Begründen"
          feld="Grund"
          fehler={fehler}
          onNein={() => {
            setFrage(null);
            setFehler(null);
          }}
          onJa={(grund) =>
            ausfuehren(aufrufen('abschluss_begruenden', { monat: a.monat, kontoId: frage.kontoId, grund }))
          }
        />
      )}
    </div>
  );
}
