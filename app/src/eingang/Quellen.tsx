// V3 · Zeile „Quellen“ im Eingang: Wege, auf denen Dokumente von selbst hereinkommen
// (Paperless, beobachteter Ordner). Zu zeigt sie je Quelle eine Pille; aufgeklappt die
// Einzelheiten. Warnungen (eine Quelle ist nicht erreichbar) bleiben sichtbar.
// Schritt 6: Der Abruf bei der Bank ist ausgebaut – Umsätze kommen über Kontoauszüge und Exporte.
import { useState } from 'react';
import { OrdnerStand, useOrdnerStand } from '../ordner/OrdnerStand';
import { PaperlessStand, usePaperlessStand } from '../paperless/PaperlessStand';
import { Abschnitt } from '../teile/Abschnitt';
import { HandyBons } from './HandyBons'; // Schritt 10 · V

type Ton = 'gut' | 'achtung' | 'info' | 'neutral';

function Pille({ name, text, ton }: { name: string; text: string; ton: Ton }) {
  return (
    <span className="quellen__pille" data-quelle={name}>
      <span className="quellen__name">{name}</span>
      <span className={`pille pille--${ton}`}>{text}</span>
    </span>
  );
}

export function Quellen() {
  const paperless = usePaperlessStand();
  const ordner = useOrdnerStand();
  const p = paperless.daten;
  const o = ordner.daten;
  // Schritt 10 · V: Einrichtungshilfe „Bons vom Handy“ (Dialog).
  const [handy, setHandy] = useState(false);

  // Warnung: eine eingeschaltete Quelle meldet ein Problem.
  const warnung = (p?.aktiv === true && p.ton === 'achtung') || (o?.aktiv === true && o.ton === 'achtung');

  return (
    <div className="quellen">
      {/* Kommt eine Warnung dazu, beginnt der Abschnitt neu – dann offen, wenn nichts anderes gemerkt ist. */}
      <Abschnitt
        key={warnung ? 'warnung' : 'ruhig'}
        titel="Quellen"
        merken="eingang.quellen"
        offen={warnung}
        merkmale={{ 'data-quellen': '' }}
        aktionen={
          <button type="button" className="knopf knopf--klein" aria-haspopup="dialog" onClick={() => setHandy(true)} data-handy-knopf>
            Bons vom Handy …
          </button>
        }
        status={
          <>
            {p && <Pille name="Paperless" text={p.zustand} ton={p.ton} />}
            {o && <Pille name="Ordner" text={o.zustand} ton={o.ton} />}
          </>
        }
      >
        <div className="quellen__inhalt">
          <PaperlessStand stand={paperless} />
          <OrdnerStand stand={ordner} />
        </div>
      </Abschnitt>
      {handy && <HandyBons onSchliessen={() => setHandy(false)} />}
    </div>
  );
}
