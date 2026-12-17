import { Abschnitt } from '../teile/Abschnitt';
import { Hilfe } from '../teile/Hilfe';
import type { AbschlussAnsicht, ZeilenTon } from '../vertrag/abschluss';

/** Farbe der Ergebnis-Pille. Rot nur für eine Differenz (Achtung). */
export function pillenKlasse(ton: ZeilenTon): string {
  return ton === 'differenz' ? 'pille abschluss-pille--differenz' : `pille pille--${ton}`;
}

interface Eigenschaften {
  ansicht: AbschlussAnsicht;
  gewaehlt: number | null;
  onWahl: (kontoId: number) => void;
}

/** „Saldenprobe je Konto: Anfang + Eingänge − Ausgänge = Ende“ als Abschnitt. Ganze Zeile öffnet das Konto im Dialog. */
export function Saldentabelle({ ansicht, gewaehlt, onWahl }: Eigenschaften) {
  return (
    <Abschnitt
      titel="Saldenprobe je Konto"
      offen
      merken="abschluss.saldenprobe"
      kurz="Anfang + Eingänge − Ausgänge = Ende, verglichen mit dem Nachweis"
      status={ansicht.zeilen
        .filter((z) => z.ton === 'differenz')
        .map((z) => (
          <span key={z.konto_id} className={pillenKlasse(z.ton)}>
            {z.name}: {z.status_text}
          </span>
        ))}
      aktionen={
        <Hilfe titel="Saldenprobe">
          Je Konto: Anfang + Eingänge − Ausgänge = Ende. Nachweis ist der Endsaldo eines Kontoauszugs, ein
          gezählter Bestand oder – schwächer – ein Abgleich mit der Banking-App („laut Banking-App“). Widerspricht
          ein Kontoauszug dem Abgleich, gilt der Kontoauszug.
        </Hilfe>
      }
      merkmale={{ 'aria-label': 'Saldenprobe je Konto' }}
    >
      <p className="karte__hinweis abschluss-hinweis">Zeile anklicken zeigt, wie gerechnet wurde.</p>
      <div className="schiebekasten">
        <div className="abschluss-tabelle">
          <div className="abschluss-tabelle__zeile abschluss-tabelle__kopf" aria-hidden="true">
            <span>Konto</span>
            <span className="rechts">
              {ansicht.anfang_titel}
            </span>
            <span className="rechts">
              Eingänge
            </span>
            <span className="rechts">
              Ausgänge
            </span>
            <span className="rechts">
              {ansicht.ende_titel}
            </span>
            <span className="rechts">
              Nachweis sagt
            </span>
            <span>Ergebnis</span>
          </div>
          {ansicht.zeilen.length === 0 && <p className="karte__leer">Für diesen Monat gibt es noch keine Konten.</p>}
          {ansicht.zeilen.map((z) => (
            <button
              key={z.konto_id}
              type="button"
             
              className="abschluss-tabelle__zeile abschluss-tabelle__eintrag"
              data-abschluss-zeile={z.konto_id}
              aria-expanded={z.konto_id === gewaehlt}
              onClick={() => onWahl(z.konto_id)}
            >
              <span className="fett">
                {z.name}
              </span>
              <span className="zahl rechts" data-kennzahl={z.anfang.schluessel}>
                {z.anfang.betrag.text}
              </span>
              <span className="zahl rechts" data-kennzahl={z.eingaenge.schluessel}>
                {z.eingaenge.betrag.text}
              </span>
              <span className="zahl rechts" data-kennzahl={z.ausgaenge.schluessel}>
                {z.ausgaenge.betrag.text}
              </span>
              <span className="zahl rechts fett" data-kennzahl={z.ende.schluessel}>
                {z.ende.betrag.text}
              </span>
              <span className="zahl rechts">
                {z.nachweis ? (
                  <>
                    <span data-kennzahl={z.nachweis.schluessel}>{z.nachweis.betrag.text}</span>
                    {z.nachweis.zusatz && <span className="abschluss-tabelle__zusatz">{z.nachweis.zusatz}</span>}
                  </>
                ) : (
                  <span className="leise">–</span>
                )}
              </span>
              <span>
                <span className={pillenKlasse(z.ton)}>{z.status_text}</span>
              </span>
            </button>
          ))}
        </div>
      </div>
    </Abschnitt>
  );
}
