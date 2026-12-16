// Geld › Konten: dichte, sortierbare Tabelle (Konto, Zugang, Stand, Aktualität); ein Klick öffnet das
// Konto im Dialog mit Rechenweg und – bei Fremdwährung – der Umrechnung in Euro. Alle Zahlen und Texte
// kommen fertig aus dem Kern; sortiert wird nur die Reihenfolge (Name, Cent-Wert, Zustand).
import { useCallback } from 'react';
import { useAnsicht } from '../ansicht';
import { Abgleich } from '../konten/Abgleich';
import { Umrechnung } from '../kurse/Umrechnung';
import '../kurse/kurse.css';
import { Bankzeichen } from '../teile/Bankzeichen';
import { Hilfe } from '../teile/Hilfe';
import { Hinweis } from '../teile/Hinweis';
import { Vorlaeufig } from '../teile/Vorlaeufig';
import { neuOeffnen } from '../teile/NeuDialog';
import { Rechenweg } from '../teile/Rechenweg';
import { Seitenpanel } from '../teile/Seitenpanel';
import { SortKopf, useSortierung } from '../teile/Sortieren';
import type { KontoZeile } from '../vertrag';
import type { KontoKurse } from '../vertrag/kurse';

interface Eigenschaften {
  /** Konto, das im Dialog gezeigt wird (oder keins). */
  gewaehlt: number | null;
  onWahl: (kontoId: number | null) => void;
}

/** Reihenfolge beim Sortieren nach Aktualität: erst, was Achtung braucht. */
const ZUSTAND_RANG: Record<KontoZeile['zustand'], number> = { achtung: 0, neutral: 1, gut: 2 };

const LEER: KontoZeile[] = [];

export function Konten({ gewaehlt, onWahl }: Eigenschaften) {
  const { daten, fehler } = useAnsicht('konten_ansicht');
  const konto = daten?.konten.find((k) => k.id === gewaehlt) ?? null;
  // T4: Konten in Fremdwährung – Euro-Gegenwert und Kurse (leer, wenn alle Konten Euro führen).
  const kurse = useAnsicht('kurse_ansicht');
  const fremd = (kontoId: number) => kurse.daten?.konten.find((k) => k.konto_id === kontoId) ?? null;
  const kontoKurse = konto ? fremd(konto.id) : null;
  // Schritt 10 · C: Nachweise und Abgleiche mit der Banking-App je Konto.
  const abgleich = useAnsicht('konten_abgleich_ansicht');
  const kontoAbgleich = konto ? (abgleich.daten?.konten.find((k) => k.konto_id === konto.id) ?? null) : null;
  const { sortiert, sortierung, waehlen } = useSortierung(daten?.konten ?? LEER, {
    name: (z) => z.name,
    zugang: (z) => z.zugang,
    stand: (z) => z.stand.cent,
    aktualitaet: (z) => ZUSTAND_RANG[z.zustand],
  });

  const schliessen = useCallback(() => {
    onWahl(null);
    if (gewaehlt !== null) {
      // Fokus zurück auf die Zeile, zu der der Dialog gehörte.
      requestAnimationFrame(() => {
        document.querySelector<HTMLElement>(`[data-konto-zeile="${gewaehlt}"]`)?.focus();
      });
    }
  }, [gewaehlt, onWahl]);

  return (
    <>
      {/* Ohne Daten zeigt der Seitenbereich den Fehler mit „Erneut laden“ (teile/Laden.tsx). */}
      {fehler && daten && (
        <div className="hinweis hinweis--fehler" role="alert">
          {fehler}
        </div>
      )}

      {daten && (
        <div className="konten-leiste">
          <span className="karte__hinweis">
            Zeile anklicken öffnet das Konto mit dem Rechenweg.{' '}
            <Hilfe titel="Woher der Stand kommt">
              Den Stand rechnet das Programm selbst: Anfangsstand plus alle Buchungen. Belegt ist er bis zum letzten
              Kontoauszug oder bis zum letzten Abgleich mit der Banking-App (im Konto unter „Stand abgleichen“);
              danach steht „vorläufig“ dabei.
            </Hilfe>
          </span>
          <button type="button" className="knopf knopf--haupt" data-konto-neu onClick={() => neuOeffnen('konto')}>
            + Konto hinzufügen
          </button>
        </div>
      )}

      {daten && (
        <section className="karte schiebekasten" aria-label="Konten">
          <div className="tabelle konten-tabelle">
            <div className="tabelle__kopf">
              <SortKopf spalte="name" sortierung={sortierung} onWahl={waehlen}>
                Konto
              </SortKopf>
              <SortKopf spalte="zugang" sortierung={sortierung} onWahl={waehlen}>
                Zugang
              </SortKopf>
              <SortKopf spalte="stand" sortierung={sortierung} onWahl={waehlen} rechts>
                Stand
              </SortKopf>
              <SortKopf spalte="aktualitaet" sortierung={sortierung} onWahl={waehlen}>
                Aktualität
              </SortKopf>
            </div>
            {daten.konten.length === 0 && (
              <p className="karte__leer">
                Noch keine Konten. Mit „+ Konto hinzufügen“ ein Konto mit dem Stand von heute anlegen; Umsätze
                kommen danach über Kontoauszüge oder Exporte im Eingang.
              </p>
            )}
            {sortiert.map((zeile) => (
              <button
                key={zeile.id}
                type="button"
                className="tabellenzeile"
                data-konto-zeile={zeile.id}
                aria-expanded={zeile.id === gewaehlt}
                onClick={() => onWahl(zeile.id)}
              >
                <span className="mit-bankzeichen">
                  <Bankzeichen konto={zeile.id} />
                  <span>
                    <span className="tabellenzeile__name">{zeile.name}</span>
                    <span className="tabellenzeile__unter konten-tabelle__unter" data-konto-nummer>
                      {[zeile.bank, zeile.nummer || zeile.art].filter(Boolean).join(' · ')}
                    </span>
                  </span>
                </span>
                <span className="tabellenzeile__zugang">{zeile.zugang}</span>
                <span className="rechts">
                  <span className="zahl fett" data-kennzahl={zeile.stand_schluessel}>
                    {zeile.stand.text}
                  </span>
                  <Gegenwert konto={fremd(zeile.id)} />
                </span>
                <span>
                  {/* Schritt 10 · A: Zeichen mit Kurzinfo; die ganze Begründung steht im Dialog des Kontos. */}
                  {zeile.kurzinfo ? (
                    <Vorlaeufig text={zeile.aktualitaet} kurzinfo={zeile.kurzinfo} ton={zeile.zustand} inZeile merkmale={{ 'data-vorlaeufig-grund': String(zeile.id) }} />
                  ) : (
                    <span className={`pille pille--${zeile.zustand}`}>{zeile.aktualitaet}</span>
                  )}
                </span>
              </button>
            ))}
            <div className="tabelle__summe">
              <span>Summe</span>
              <span />
              <span className="zahl rechts" data-kennzahl={daten.summe.schluessel}>
                {daten.summe.betrag.text}
              </span>
              <span className="tabellenzeile__unter kurse-summe-hinweis" data-summe-hinweis>
                {daten.summe.untertitel ?? ''}
              </span>
            </div>
          </div>
        </section>
      )}

      {konto && (
        <Seitenpanel
          titel={konto.name}
          untertitel={[konto.bank, konto.art, konto.nummer].filter(Boolean).join(' · ')}
          onSchliessen={schliessen}
        >
          <div className="seitenpanel__gross konto-dialog__kopf">
            <div className="mit-bankzeichen">
              <Bankzeichen konto={konto.id} groesse="gross" />
              <span className="konto-dialog__stand">
                <span className="kennzahl__titel">Stand</span>
                <span className="kennzahl__wert zahl" data-kennzahl={konto.stand_schluessel}>
                  {konto.stand.text}
                </span>
              </span>
            </div>
            <span className="konto-dialog__angaben">
              <span>
                <span className="kennzahl__titel">Zugang</span>
                <strong>{konto.zugang}</strong>
              </span>
              <span>
                <span className="kennzahl__titel">Aktualität</span>
                <span className={`pille pille--${konto.zustand}`}>{konto.aktualitaet}</span>
              </span>
            </span>
          </div>
          {konto.erklaerung && (
            <div className="konto-dialog__achtung">
              <Hinweis stufe="achtung" merkmale={{ 'data-vorlaeufig-grund': String(konto.id) }}>
                {konto.erklaerung}
              </Hinweis>
            </div>
          )}
          <h3 className="abschnitt-titel">Wie gerechnet?</h3>
          <Rechenweg zeilen={konto.rechenweg} ergebnisTitel="Stand" ergebnis={konto.stand} schluessel={konto.stand_schluessel} />
          {kontoAbgleich?.moeglich && abgleich.daten && (
            <Abgleich
              key={kontoAbgleich.konto_id}
              konto={kontoAbgleich}
              ansicht={abgleich.daten}
              onGeaendert={abgleich.setzen}
            />
          )}
          {kontoKurse && kurse.daten && (
            <Umrechnung key={kontoKurse.konto_id} konto={kontoKurse} ansicht={kurse.daten} onGeaendert={kurse.setzen} />
          )}
        </Seitenpanel>
      )}
    </>
  );
}

/** T4: Euro-Gegenwert eines Kontos in Fremdwährung unter dem Stand – oder ehrlich „kein Kurs“. */
function Gegenwert({ konto }: { konto: KontoKurse | null }) {
  if (!konto) return null;
  const g = konto.gegenwert;
  return (
    <span className="kurse-gegenwert">
      {g ? (
        <>
          in Euro{' '}
          <span className="zahl" data-kennzahl={g.schluessel}>
            {g.betrag.text}
          </span>
          {konto.vorlaeufig && ' · vorläufig'}
        </>
      ) : (
        'kein Kurs'
      )}
    </span>
  );
}
