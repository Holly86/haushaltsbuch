// Schritt 7 · B: Bankzeichen eines Kontos – das Kürzel der Bank im farbigen Kreis (eigene Palette,
// keine echten Logos) oder das eigene Bild, das der Nutzer im Konto hinterlegt hat.
// Kürzel, Farbe und Bild kommen fertig aus dem Kern (`bankzeichen_ansicht`). Alle Zeichen einer Seite
// teilen sich einen Aufruf; nach jeder Änderung an Daten wird er neu geholt.
import { useEffect, useState } from 'react';
import { aufrufen } from '../api';
import type { Bankzeichen as Zeichen, BankzeichenAnsicht } from '../vertrag/aufgaben';
import './bankzeichen.css';

const GEAENDERT = 'hhb-daten-geaendert';

let stand: BankzeichenAnsicht | null = null;
let laeuft: Promise<void> | null = null;
const zuhoerer = new Set<() => void>();

function holen(): void {
  if (laeuft) return;
  laeuft = aufrufen('bankzeichen_ansicht')
    .then((antwort) => {
      stand = antwort;
      zuhoerer.forEach((f) => f());
    })
    // Ohne Bankzeichen bleibt der Platz leer – ein Fehler hier soll keine Seite stören.
    .catch(() => undefined)
    .finally(() => {
      laeuft = null;
    });
}

if (typeof window !== 'undefined') {
  window.addEventListener(GEAENDERT, () => {
    if (zuhoerer.size > 0) holen();
    else stand = null;
  });
}

/** Alle Bankzeichen (geteilt von allen Zeichen auf der Seite). */
export function useBankzeichen(): BankzeichenAnsicht | null {
  const [, neu] = useState(0);
  useEffect(() => {
    const f = () => neu((n) => n + 1);
    zuhoerer.add(f);
    if (!stand) holen();
    return () => {
      zuhoerer.delete(f);
    };
  }, []);
  return stand;
}

interface Eigenschaften {
  /** Konto-Id oder – wo eine Liste nur den Namen kennt – der (eindeutige) Kontoname. */
  konto: number | string;
  groesse?: 'klein' | 'mittel' | 'gross';
  /** Vorschau eines gerade gewählten Bildes (Konto-Formular), vor dem Speichern. */
  bild?: string | null;
  /** Leeren Kreis zeigen, wenn es (noch) kein Zeichen gibt – z. B. für ein neues Konto im Formular. */
  platzhalter?: boolean;
}

/** Rundes Bankzeichen links neben einem Kontonamen. Rein schmückend: Der Name steht daneben. */
export function Bankzeichen({ konto, groesse = 'mittel', bild, platzhalter = false }: Eigenschaften) {
  const alle = useBankzeichen();
  const z: Zeichen | undefined = alle?.konten.find((k) => (typeof konto === 'number' ? k.konto_id === konto : k.konto === konto));
  const quelle = bild !== undefined ? bild : (z?.bild ?? null);
  const klasse = `bankzeichen bankzeichen--${groesse}`;
  if (quelle) {
    return (
      <span className={`${klasse} bankzeichen--bild`} title={z?.titel} aria-hidden="true" data-bankzeichen="bild">
        <img src={quelle} alt="" />
      </span>
    );
  }
  // Noch nicht geladen: Platz freihalten, damit die Zeile nicht springt.
  if (!z) return platzhalter || !alle ? <span className={`${klasse} bankzeichen--leer`} aria-hidden="true" /> : null;
  return (
    <span
      className={`${klasse} bankzeichen--farbe-${z.farbe}${z.kuerzel.length > 2 ? ' bankzeichen--lang' : ''}`}
      title={z.titel}
      aria-hidden="true"
      data-bankzeichen={z.kuerzel}
    >
      {z.kuerzel}
    </span>
  );
}
