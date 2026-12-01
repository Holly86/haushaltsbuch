// V3 · Zeile „Quellen“ im Eingang: Wege, auf denen Umsätze und Dokumente von selbst hereinkommen
// (Bankabruf, Paperless, beobachteter Ordner). Zu zeigt sie je Quelle eine Pille und den Knopf
// „Umsätze abrufen“; aufgeklappt die Einzelheiten. Ergebnisse eines Abrufs und Warnungen (ein
// Kontostand weicht ab, eine Quelle ist nicht erreichbar) bleiben sichtbar.
import { AbrufEinzelheiten, AbrufKnopf, useAbruf } from '../bankabruf/Abruf';
import { OrdnerStand, useOrdnerStand } from '../ordner/OrdnerStand';
import { PaperlessStand, usePaperlessStand } from '../paperless/PaperlessStand';
import { Abschnitt } from '../teile/Abschnitt';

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
  const bank = useAbruf();
  const paperless = usePaperlessStand();
  const ordner = useOrdnerStand();
  const p = paperless.daten;
  const o = ordner.daten;

  // Warnung: Kontostand der Bank weicht ab oder eine eingeschaltete Quelle meldet ein Problem.
  const warnung = bank.warnung || (p?.aktiv === true && p.ton === 'achtung') || (o?.aktiv === true && o.ton === 'achtung');

  return (
    <div className="quellen" data-bankabruf>
      {bank.fehler && (
        <div className="hinweis hinweis--fehler" role="alert">
          {bank.fehler}
        </div>
      )}
      {/* Kommt eine Warnung dazu, beginnt der Abschnitt neu – dann offen, wenn nichts anderes gemerkt ist. */}
      <Abschnitt
        key={warnung ? 'warnung' : 'ruhig'}
        titel="Quellen"
        merken="eingang.quellen"
        offen={warnung}
        merkmale={{ 'data-quellen': '' }}
        status={
          <>
            {bank.zustand && <Pille name="Bank" text={bank.zustand.text} ton={bank.zustand.ton} />}
            {p && <Pille name="Paperless" text={p.zustand} ton={p.ton} />}
            {o && <Pille name="Ordner" text={o.zustand} ton={o.ton} />}
          </>
        }
        aktionen={<AbrufKnopf abruf={bank} />}
      >
        <div className="quellen__inhalt">
          <div className="quelle-bank" aria-label="Bankabruf" role="group">
            <div className="quelle quelle--kopf">
              <span className="quelle__name">Bank</span>
              {bank.zustand && <span className={`pille pille--${bank.zustand.ton}`}>{bank.zustand.text}</span>}
              <span className="quelle__text">Umsätze und Kontostände direkt von der Bank.</span>
            </div>
            <AbrufEinzelheiten abruf={bank} />
          </div>
          <PaperlessStand stand={paperless} />
          <OrdnerStand stand={ordner} />
        </div>
      </Abschnitt>
      <div role="status" aria-live="polite" className="ba-karte__ergebnis">
        {bank.ergebnis}
      </div>
      {bank.dialog}
    </div>
  );
}
