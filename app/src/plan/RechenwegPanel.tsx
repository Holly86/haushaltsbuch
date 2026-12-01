import { Kennzahl as KennzahlKachel } from '../teile/Kennzahl';
import { Rechenweg } from '../teile/Rechenweg';
import { Seitenpanel } from '../teile/Seitenpanel';
import type { Kennzahl } from '../vertrag';

interface Eigenschaften {
  titel: string;
  kennzahlen: Kennzahl[];
  onSchliessen: () => void;
}

/** Ein Rechenweg-Block: Titel, Zahl, Erläuterung und die Einzelposten. Alles kommt fertig aus dem Kern. */
export function KennzahlBlock({ kennzahl }: { kennzahl: Kennzahl }) {
  return (
    <div>
      <div className="seitenpanel__gross">
        <span className="kennzahl__titel">{kennzahl.titel}</span>
        <span className="kennzahl__wert zahl" data-kennzahl={kennzahl.schluessel}>
          {kennzahl.betrag.text}
        </span>
        {kennzahl.untertitel && <span className="kennzahl__titel">{kennzahl.untertitel}</span>}
      </div>
      <h3 className="abschnitt-titel">Wie gerechnet?</h3>
      <Rechenweg
        zeilen={kennzahl.rechenweg}
        ergebnisTitel={kennzahl.titel}
        ergebnis={kennzahl.betrag}
        schluessel={kennzahl.schluessel}
      />
    </div>
  );
}

/** Dialog „Wie gerechnet?“ für eine oder mehrere Kennzahlen. */
export function RechenwegPanel({ titel, kennzahlen, onSchliessen }: Eigenschaften) {
  return (
    <Seitenpanel titel={titel} onSchliessen={onSchliessen}>
      {kennzahlen.map((kennzahl) => (
        <KennzahlBlock key={kennzahl.schluessel} kennzahl={kennzahl} />
      ))}
    </Seitenpanel>
  );
}

/** Kennzahl als Kachel; der Wert ist der Knopf „Wie gerechnet?“ (Vorlage KITTEN). */
export function KennzahlKarte({ kennzahl, onWeg }: { kennzahl: Kennzahl; onWeg: (kennzahl: Kennzahl) => void }) {
  return (
    <KennzahlKachel
      titel={kennzahl.titel}
      wert={kennzahl.betrag}
      schluessel={kennzahl.schluessel}
      untertitel={kennzahl.untertitel ?? undefined}
      onRechenweg={() => onWeg(kennzahl)}
    />
  );
}
