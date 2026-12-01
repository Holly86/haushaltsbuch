// P4 · Besitz (Käufe, Garantien, Energie) (docs/PLAN-SCHRITT-2.md). Nur dieses Arbeitspaket ändert diese Datei.
// Reiter Gegenstände, Belege, Energie; ?reiter=gegenstaende|belege|energie und ?id=… springen direkt hin.
import { useState } from 'react';
import { reiterAusAdresse } from '../bereiche';
import '../besitz/besitz.css';
import { Belege } from '../besitz/Belege';
import { Energie } from '../besitz/Energie';
import { Gegenstaende } from '../besitz/Gegenstaende';
import { idAusAdresse } from '../springen';
import { Nebenkosten, VERFUEGBAR as NEBENKOSTEN_DA } from '../nebenkosten/Nebenkosten';
import { Reiter } from '../teile/Reiter';

/** Hat dieser Teil schon Inhalt? Erst auf true setzen, wenn er fertig ist. */
export const VERFUEGBAR = true;

// Schritt 3: Reiter Nebenkosten (S5), sobald er Inhalt hat.
const NAMEN = ['Gegenstände', 'Belege', 'Energie', ...(NEBENKOSTEN_DA ? ['Nebenkosten'] : [])];

/** Reiter aus der Adresse; „gegenstaende“ und „gegenstände“ meinen dasselbe. */
function startReiter(): string {
  if (new URLSearchParams(window.location.search).get('seite') !== 'besitz') return 'Gegenstände';
  switch (reiterAusAdresse()) {
    case 'belege':
      return 'Belege';
    case 'energie':
      return 'Energie';
    case 'nebenkosten':
      return NEBENKOSTEN_DA ? 'Nebenkosten' : 'Gegenstände';
    default:
      return 'Gegenstände';
  }
}

/** Id nur, wenn die Adresse wirklich hierher zeigt (Sprung „→“ auf Besitz mit Reiter). */
function sprungId(): number | null {
  const adresse = new URLSearchParams(window.location.search);
  const reiter = adresse.get('reiter') ?? '';
  const meins = ['gegenstaende', 'gegenstände', 'belege', 'energie', 'nebenkosten'].includes(reiter);
  return adresse.get('seite') === 'besitz' && meins ? idAusAdresse() : null;
}

export function Besitz() {
  const [reiter, setReiter] = useState(startReiter);
  // Die Id aus der Adresse gilt nur für den Reiter, mit dem die Seite geöffnet wurde.
  const [start] = useState(() => ({ reiter: startReiter(), id: sprungId() }));
  const id = start.reiter === reiter ? start.id : null;

  return (
    <>
      <Reiter namen={NAMEN} aktiv={reiter} verfuegbar={NAMEN} onWahl={setReiter} />
      {reiter === 'Gegenstände' && <Gegenstaende startId={id} />}
      {reiter === 'Belege' && <Belege startId={id} />}
      {reiter === 'Energie' && <Energie startId={id} />}
      {reiter === 'Nebenkosten' && <Nebenkosten />}
    </>
  );
}
