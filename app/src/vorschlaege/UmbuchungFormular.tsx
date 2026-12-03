// Formular „Regelmäßige Umbuchung“ (Schritt 7 · U): vorausgefüllt aus erkannten Umbuchungen –
// von Konto, an Konto, Betrag, Rhythmus, nächster Termin. Gespeichert legt der Kern einen Planposten
// an (beide Konten in der Vorschau), ordnet die bisherigen Umbuchungen zu und nimmt den Vorschlag
// an. Die Oberfläche rechnet nichts; Betrag und Datum liest und prüft der Kern. Überwiesen wird nie.
import { useId, useState, type FormEvent, type ReactNode } from 'react';
import { datenGeaendert } from '../ansicht';
import { aufrufen, fehlertext } from '../api';
import { FussSpeichern } from '../besitz/Fuss';
import '../plan/plan.css';
import { DatumFeld } from '../teile/DatumFeld';
import { Dialog } from '../teile/Dialog';
import { melden } from '../teile/Meldungen';
import type { UmbuchungEingabe, UmbuchungRhythmus, Vorlage } from '../vertrag/vorschlaege';
import './vorschlaege.css';

const RHYTHMEN: { wert: UmbuchungRhythmus; text: string }[] = [
  { wert: 'monatlich', text: 'jeden Monat' },
  { wert: 'vierteljaehrlich', text: 'alle drei Monate' },
  { wert: 'halbjaehrlich', text: 'jedes halbe Jahr' },
  { wert: 'jaehrlich', text: 'einmal im Jahr' },
];

/** Wert der Auswahl „an Konto“ für ein eigenes Konto außerhalb des Programms. */
const AUSSERHALB = 'ausserhalb';

function Feld({ titel, children }: { titel: string; children: (id: string) => ReactNode }) {
  const id = useId();
  return (
    <div className="feld">
      <label htmlFor={id}>{titel}</label>
      {children(id)}
    </div>
  );
}

interface Eigenschaften {
  vorlage: Vorlage;
  start: UmbuchungEingabe;
  kopf: ReactNode;
  onSchliessen: () => void;
}

export function UmbuchungFormular({ vorlage, start, kopf, onSchliessen }: Eigenschaften) {
  const formId = useId();
  const [eingabe, setEingabe] = useState<UmbuchungEingabe>(start);
  const [fehler, setFehler] = useState<string | null>(null);
  const [laeuft, setLaeuft] = useState(false);
  const setze = (teil: Partial<UmbuchungEingabe>) => setEingabe((e) => ({ ...e, ...teil }));

  const speichern = (ereignis: FormEvent) => {
    ereignis.preventDefault();
    setFehler(null);
    setLaeuft(true);
    aufrufen('vorschlag_umbuchung_planen', { eingabe })
      .then((geplant) => {
        melden(geplant.satz, 'gut');
        datenGeaendert();
        onSchliessen();
      })
      .catch((grund: unknown) => setFehler(fehlertext(grund)))
      .finally(() => setLaeuft(false));
  };

  const ausserhalbText = start.ausserhalb
    ? `${start.ausserhalb} (eigenes Konto außerhalb)`
    : 'Eigenes Konto außerhalb des Programms';

  return (
    <Dialog
      titel="Regelmäßige Umbuchung planen"
      untertitel="Vorschlag aus Buchungen"
      onSchliessen={onSchliessen}
      fuss={<FussSpeichern formId={formId} onAbbrechen={onSchliessen} text="Umbuchung planen" aus={laeuft} />}
      merkmale={{ 'data-vorschlag-dialog': 'umbuchung', 'data-seitenpanel': '' }}
    >
      <form id={formId} className="plan-formular" onSubmit={speichern} data-umbuchung-formular>
        {kopf}
        <Feld titel="Name">
          {(id) => (
            <input
              id={id}
              className="eingabe"
              value={eingabe.name}
              onChange={(e) => setze({ name: e.target.value })}
              required
              data-umbuchung-feld="name"
            />
          )}
        </Feld>
        <div className="plan-formular__paar">
          <Feld titel="Von Konto">
            {(id) => (
              <select
                id={id}
                className="auswahl"
                value={eingabe.von_konto_id}
                onChange={(e) => setze({ von_konto_id: Number(e.target.value) })}
                data-umbuchung-feld="von"
              >
                {vorlage.konten.map((k) => (
                  <option key={k.id} value={k.id}>
                    {k.name}
                  </option>
                ))}
              </select>
            )}
          </Feld>
          <Feld titel="An Konto">
            {(id) => (
              <select
                id={id}
                className="auswahl"
                value={eingabe.an_konto_id ?? AUSSERHALB}
                onChange={(e) =>
                  setze({ an_konto_id: e.target.value === AUSSERHALB ? null : Number(e.target.value) })
                }
                data-umbuchung-feld="an"
              >
                {vorlage.konten
                  .filter((k) => k.id !== eingabe.von_konto_id)
                  .map((k) => (
                    <option key={k.id} value={k.id}>
                      {k.name}
                    </option>
                  ))}
                <option value={AUSSERHALB}>{ausserhalbText}</option>
              </select>
            )}
          </Feld>
        </div>
        <div className="plan-formular__paar">
          <Feld titel="Betrag in €">
            {(id) => (
              <input
                id={id}
                className="eingabe zahl"
                inputMode="decimal"
                value={eingabe.betrag}
                onChange={(e) => setze({ betrag: e.target.value })}
                required
                data-umbuchung-feld="betrag"
              />
            )}
          </Feld>
          <Feld titel="Rhythmus">
            {(id) => (
              <select
                id={id}
                className="auswahl"
                value={eingabe.rhythmus}
                onChange={(e) => setze({ rhythmus: e.target.value as UmbuchungRhythmus })}
                data-umbuchung-feld="rhythmus"
              >
                {RHYTHMEN.map((r) => (
                  <option key={r.wert} value={r.wert}>
                    {r.text}
                  </option>
                ))}
              </select>
            )}
          </Feld>
        </div>
        <Feld titel="Nächster Termin">
          {(id) => (
            <DatumFeld
              id={id}
              className="eingabe"
              wert={eingabe.naechster}
              onWert={(naechster) => setze({ naechster })}
              required
              data-umbuchung-feld="naechster"
            />
          )}
        </Feld>
        <span className="plan-formular__hilfe">
          Das Programm plant nur – überweisen tut ihr selbst (z. B. als Dauerauftrag bei der Bank).
        </span>
        {fehler && (
          <div className="hinweis hinweis--fehler" role="alert">
            {fehler}
          </div>
        )}
      </form>
    </Dialog>
  );
}
