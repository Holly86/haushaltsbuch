// Schritt 10 · C · Abschnitt „Stand abgleichen“ im Dialog eines Kontos (Geld › Konten).
// Wer keine Kontoauszüge einliest, trägt hier den Stand laut Banking-App ein: Passt er, ist das Konto bis
// zu diesem Tag belegt; passt er nicht, steht die Differenz als Achtung da – mit Hinweisen, wo es sich zu
// suchen lohnt. Alle Zahlen, Sätze und Rechenwege kommen fertig aus dem Kern (konten/abgleich.rs);
// hier wird nichts gerechnet.
import { useId, useState, type FormEvent, type ReactNode } from 'react';
import { aufrufen, fehlertext } from '../api';
import { datenGeaendert } from '../ansicht';
import { Abschnitt } from '../teile/Abschnitt';
import { DatumFeld } from '../teile/DatumFeld';
import { Hilfe } from '../teile/Hilfe';
import { melden } from '../teile/Meldungen';
import { Rechenweg } from '../teile/Rechenweg';
import type {
  AbgleichAbweichung,
  AbgleichAnsicht,
  AbgleichEingabe,
  AbgleichErgebnis,
  KontoAbgleich,
} from '../vertrag/konten';
import './konten.css';

interface Eigenschaften {
  konto: KontoAbgleich;
  ansicht: AbgleichAnsicht;
  /** Neue Ansicht nach einer Änderung. */
  onGeaendert: (ansicht: AbgleichAnsicht) => void;
}

export function Abgleich({ konto, ansicht, onGeaendert }: Eigenschaften) {
  const k = useId();
  const [eingabe, setEingabe] = useState<AbgleichEingabe>({ datum: ansicht.heute, stand: '' });
  const [fehler, setFehler] = useState<string | null>(null);
  const [sendet, setSendet] = useState(false);
  /** Geprüft, aber noch nicht gespeichert: Der Stand passt nicht – erst entscheiden. */
  const [offen, setOffen] = useState<AbgleichAbweichung | null>(null);
  const gesperrt = ansicht.nur_lesen || sendet;

  const fertig = (antwort: AbgleichErgebnis) => {
    if (!antwort.gespeichert && antwort.abweichung) {
      setOffen(antwort.abweichung);
      return;
    }
    setOffen(null);
    setEingabe({ datum: antwort.ansicht.heute, stand: '' });
    onGeaendert(antwort.ansicht);
    melden(antwort.text);
    datenGeaendert();
  };

  const ausfuehren = (auftrag: Promise<AbgleichErgebnis>) => {
    setSendet(true);
    setFehler(null);
    auftrag
      .then(fertig)
      .catch((grund: unknown) => setFehler(fehlertext(grund)))
      .finally(() => setSendet(false));
  };

  const abgleichen = (entscheidung: 'anpassen' | 'spaeter' | null) =>
    ausfuehren(aufrufen('konto_abgleichen', { konto: konto.konto_id, eingabe, entscheidung }));

  const absenden = (ereignis: FormEvent) => {
    ereignis.preventDefault();
    abgleichen(null);
  };

  return (
    <section className="abgleich" aria-label="Stand abgleichen" data-abgleich={konto.konto_id}>
      <h3 className="abschnitt-titel">
        Stand abgleichen{' '}
        <Hilfe titel="Stand abgleichen">
          Ohne Kontoauszüge belegt der Stand laut Banking-App das Konto: Tragen Sie ein, was die App an einem Tag
          zeigt. Passt es zum gerechneten Stand, gilt das Konto bis dahin als belegt. Ein Kontoauszug bleibt der
          stärkere Nachweis und gewinnt bei Widerspruch.
        </Hilfe>
      </h3>
      <p className="abgleich__belegt" data-abgleich-belegt>
        <strong>{konto.belegt_text}</strong> <span>{konto.anfang_text}</span>
      </p>

      {konto.anfang && (
        <Abschnitt
          titel="Anfangsstand – wie zurückgerechnet?"
          flach
          rechts={
            <span className="zahl" data-kennzahl={konto.anfang.schluessel}>
              {konto.anfang.betrag.text}
            </span>
          }
          merkmale={{ 'data-abgleich-anfang': '' }}
        >
          <Rechenweg
            zeilen={konto.anfang.rechenweg}
            ergebnisTitel={konto.anfang.titel}
            ergebnis={konto.anfang.betrag}
            schluessel={konto.anfang.schluessel}
          />
        </Abschnitt>
      )}

      {/* Gespeicherte Abgleiche, die nicht passen: Achtung, immer sichtbar. */}
      {konto.abweichungen.map((a) => (
        <Abweichung key={a.datum} abweichung={a}>
          {a.anpassen_moeglich && a.abgleich_id !== null && (
            <button
              type="button"
              className="knopf"
              disabled={gesperrt}
              onClick={() => ausfuehren(aufrufen('konto_abgleich_anpassen', { id: a.abgleich_id as number }))}
            >
              Anfangsstand anpassen
            </button>
          )}
          {a.abgleich_id !== null && (
            <button
              type="button"
              className="knopf"
              disabled={gesperrt}
              aria-label={`Abgleich vom ${a.datum} entfernen`}
              onClick={() => ausfuehren(aufrufen('konto_abgleich_loeschen', { id: a.abgleich_id as number }))}
            >
              Abgleich entfernen
            </button>
          )}
        </Abweichung>
      ))}

      {offen ? (
        // Rückfrage vor dem Speichern: Der eingetragene Stand passt nicht.
        <Abweichung abweichung={offen} frage>
          {offen.anpassen_moeglich && (
            <button type="button" className="knopf" disabled={gesperrt} onClick={() => abgleichen('anpassen')}>
              Anfangsstand anpassen
            </button>
          )}
          <button type="button" className="knopf" disabled={gesperrt} onClick={() => abgleichen('spaeter')}>
            Später prüfen
          </button>
          <button type="button" className="knopf" disabled={sendet} onClick={() => setOffen(null)}>
            Eingabe ändern
          </button>
        </Abweichung>
      ) : (
        <form className="abgleich__formular" onSubmit={absenden} noValidate data-abgleich-formular>
          <label className="feld" htmlFor={`${k}-stand`}>
            Stand laut Banking-App
            <span className="betragsfeld">
              <input
                id={`${k}-stand`}
                className="eingabe"
                inputMode="decimal"
                autoComplete="off"
                placeholder="z. B. 1.250,00"
                value={eingabe.stand}
                disabled={ansicht.nur_lesen}
                onChange={(e) => setEingabe({ ...eingabe, stand: e.target.value })}
              />
              <span className="betragsfeld__einheit" aria-hidden="true">
                €
              </span>
            </span>
          </label>
          <label className="feld" htmlFor={`${k}-datum`}>
            am (Ende des Tages)
            <DatumFeld
              id={`${k}-datum`}
              wert={eingabe.datum}
              disabled={ansicht.nur_lesen}
              onWert={(w) => setEingabe({ ...eingabe, datum: w })}
            />
          </label>
          <button type="submit" className="knopf knopf--dunkel" disabled={gesperrt}>
            Stand abgleichen
          </button>
        </form>
      )}
      {fehler && (
        <div className="hinweis hinweis--fehler" role="alert">
          {fehler}
        </div>
      )}

      {konto.eintraege.length > 0 && (
        <Abschnitt
          titel="Bisherige Abgleiche"
          flach
          rechts={<span className="klein leise">{konto.eintraege.length}</span>}
          merkmale={{ 'data-abgleich-liste': '' }}
        >
          <ul className="abgleich__liste">
            {konto.eintraege.map((e) => (
              <li key={e.id} className="abgleich__zeile" data-abgleich-eintrag={e.id}>
                <span className="abgleich__text">
                  <span className="abgleich__kopf">
                    <span>{e.datum}</span>
                    <span className="zahl fett" data-kennzahl={e.stand_schluessel}>
                      {e.stand.text}
                    </span>
                  </span>
                  <span className="abgleich__unter">
                    <span className={`pille pille--${e.ton}`}>{e.zustand_text}</span>
                    {e.anker && <span className="klein leise">daraus ist der Anfangsstand gerechnet</span>}
                  </span>
                </span>
                <button
                  type="button"
                  className="knopf knopf--klein"
                  disabled={gesperrt}
                  aria-label={`Abgleich vom ${e.datum} entfernen`}
                  onClick={() => ausfuehren(aufrufen('konto_abgleich_loeschen', { id: e.id }))}
                >
                  Entfernen
                </button>
              </li>
            ))}
          </ul>
        </Abschnitt>
      )}
    </section>
  );
}

/** Achtung: Stand laut Banking-App und gerechneter Stand weichen ab – Differenz, Zeitraum, Hinweise, Knöpfe. */
function Abweichung({
  abweichung: a,
  frage = false,
  children,
}: {
  abweichung: AbgleichAbweichung;
  /** Rückfrage vor dem Speichern (sonst: gespeicherter Abgleich). */
  frage?: boolean;
  children: ReactNode;
}) {
  return (
    <div
      data-hinweis-stufe="achtung" className="hw hw--achtung hw--kasten abgleich__abweichung"
      role={frage ? 'alert' : 'status'}
      data-abgleich-abweichung={frage ? 'frage' : 'gespeichert'}
    >
      <strong>Der Stand am {a.datum} passt nicht.</strong>
      <span>{a.satz}</span>
      <Rechenweg
        zeilen={a.differenz.rechenweg}
        ergebnisTitel={a.differenz.titel}
        ergebnis={a.differenz.betrag}
        schluessel={a.differenz.schluessel}
      />
      <span className="abgleich__zeitraum">{a.zeitraum}</span>
      {a.kandidaten.length > 0 ? (
        <ul className="abgleich__kandidaten" aria-label="Wo es sich zu suchen lohnt">
          {a.kandidaten.map((kandidat, nr) => (
            <li key={nr} data-abgleich-kandidat={kandidat.art}>
              {kandidat.text}
            </li>
          ))}
        </ul>
      ) : (
        <span>{a.nichts_gefunden}</span>
      )}
      <span className="klein">{a.anpassen_text}</span>
      <div className="abgleich__knoepfe">{children}</div>
    </div>
  );
}
