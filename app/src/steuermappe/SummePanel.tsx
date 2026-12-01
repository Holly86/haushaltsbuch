// Seitenpanel einer Summe: die Einzelposten als Rechenweg. Alles kommt fertig aus dem Kern.
import { Rechenweg } from '../teile/Rechenweg';
import { Seitenpanel } from '../teile/Seitenpanel';
import type { MappeSumme } from '../vertrag/steuermappe';

export function SummePanel({ summe, onSchliessen }: { summe: MappeSumme; onSchliessen: () => void }) {
  const k = summe.kennzahl;
  return (
    <Seitenpanel titel={k.titel} onSchliessen={onSchliessen}>
      <div className="seitenpanel__gross">
        <span className="kennzahl__titel">{k.untertitel ?? summe.formular}</span>
        <span className="kennzahl__wert zahl" data-kennzahl={k.schluessel}>
          {k.betrag.text}
        </span>
      </div>
      <h3 className="abschnitt-titel">Einzelposten</h3>
      {k.rechenweg.length === 0 ? (
        <p className="sm-klein">Noch kein Fall mit Betrag.</p>
      ) : (
        <Rechenweg zeilen={k.rechenweg} ergebnisTitel="Summe" ergebnis={k.betrag} schluessel={k.schluessel} />
      )}
      <p className="sm-klein">
        Diese Summe gehört in WISO an die genannte Stelle. Das Programm berechnet daraus keine Steuer und keine Erstattung.
      </p>
    </Seitenpanel>
  );
}
