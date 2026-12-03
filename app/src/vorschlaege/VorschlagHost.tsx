// Einmal im Programmrahmen eingebunden (App.tsx): zeigt das vorausgefüllte Formular, wenn
// irgendwo `vorschlagOeffnen` gerufen wird (Zu erledigen, Verträge, Meldung nach dem Zuordnen).
import { useEffect, useState } from 'react';
import { VORSCHLAG_EREIGNIS, type VorschlagWahl } from './oeffnen';
import { VorschlagDialog } from './VorschlagDialog';

export function VorschlagHost() {
  const [wahl, setWahl] = useState<(VorschlagWahl & { nr: number }) | null>(null);

  useEffect(() => {
    let nr = 0;
    const oeffnen = (ereignis: Event) => {
      nr += 1;
      setWahl({ ...(ereignis as CustomEvent<VorschlagWahl>).detail, nr });
    };
    window.addEventListener(VORSCHLAG_EREIGNIS, oeffnen);
    return () => window.removeEventListener(VORSCHLAG_EREIGNIS, oeffnen);
  }, []);

  if (!wahl) return null;
  return (
    <VorschlagDialog key={wahl.nr} aufgabeId={wahl.aufgabeId} art={wahl.art} onSchliessen={() => setWahl(null)} />
  );
}
