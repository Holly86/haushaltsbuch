// Schritt 7 · V: Läuft gerade eine Arbeit der KI, und wie weit ist sie? Für Knöpfe („Mit KI
// einordnen“ während eines Laufs gesperrt) und für Dialoge, über denen die Statusanzeige unten
// rechts nicht zu sehen ist. Die Texte kommen fertig aus dem Kern (über `teile/KiStatus.tsx`).
import { useEffect, useState } from 'react';
import { aufrufen } from '../api';
import { KI_ERGEBNIS_EREIGNIS, KI_STAND_EREIGNIS } from '../teile/KiStatus';
import type { KiArbeitAnzeige, KiArbeitEnde } from '../vertrag/ki';

export function useKiArbeit(onEnde?: (ende: KiArbeitEnde) => void): KiArbeitAnzeige | null {
  const [anzeige, setAnzeige] = useState<KiArbeitAnzeige | null>(null);

  useEffect(() => {
    let aktuell = true;
    aufrufen('ki_arbeit_stand')
      .then((a) => {
        if (aktuell) setAnzeige(a);
      })
      .catch(() => {
        // ohne offenen Haushalt: nichts
      });
    const stand = (e: Event) => setAnzeige((e as CustomEvent<KiArbeitAnzeige | null>).detail);
    const ende = (e: Event) => onEnde?.((e as CustomEvent<KiArbeitEnde>).detail);
    window.addEventListener(KI_STAND_EREIGNIS, stand);
    window.addEventListener(KI_ERGEBNIS_EREIGNIS, ende);
    return () => {
      aktuell = false;
      window.removeEventListener(KI_STAND_EREIGNIS, stand);
      window.removeEventListener(KI_ERGEBNIS_EREIGNIS, ende);
    };
  }, [onEnde]);

  return anzeige;
}
