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

/** Seitenpanel „Wie gerechnet?“ für eine oder mehrere Kennzahlen. */
export function RechenwegPanel({ titel, kennzahlen, onSchliessen }: Eigenschaften) {
  return (
    <Seitenpanel titel={titel} onSchliessen={onSchliessen} schwebend>
      {kennzahlen.map((kennzahl) => (
        <KennzahlBlock key={kennzahl.schluessel} kennzahl={kennzahl} />
      ))}
    </Seitenpanel>
  );
}

/** Kennzahl als Karte mit Knopf „Wie gerechnet?“. */
export function KennzahlKarte({ kennzahl, onWeg }: { kennzahl: Kennzahl; onWeg: (kennzahl: Kennzahl) => void }) {
  return (
    <div className="karte kennzahl">
      <span className="kennzahl__titel">{kennzahl.titel}</span>
      <span className="kennzahl__wert zahl" data-kennzahl={kennzahl.schluessel}>
        {kennzahl.betrag.text}
      </span>
      {kennzahl.untertitel && <span className="kennzahl__titel">{kennzahl.untertitel}</span>}
      <button type="button" className="knopf knopf--klein" onClick={() => onWeg(kennzahl)}>
        Wie gerechnet?
      </button>
    </div>
  );
}
