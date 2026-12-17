// Schritt 10 · V · „Bons vom Handy“: Einrichtungshilfe im Eingang. Der Kern sucht die Ordner der
// üblichen Cloud-Speicher auf diesem PC (`kern::ordner::cloud`) und schlägt darin den Unterordner
// „Haushaltsbuch-Bons“ vor. Angelegt wird er erst auf Klick; danach ist er der beobachtete Ordner
// (wie unter System › Anbindungen › Ordner). Alle Sätze und Pfade kommen aus dem Kern.
import { useId, useState } from 'react';
import { aufrufen, fehlertext } from '../api';
import { datenGeaendert, useAnsicht } from '../ansicht';
import { springen } from '../springen';
import { Dialog } from '../teile/Dialog';
import { Hilfe } from '../teile/Hilfe';
import { melden } from '../teile/Meldungen';
import type { HandyBonsAnsicht } from '../vertrag/handy_bons';
import { Hinweis } from '../teile/Hinweis';

function Inhalt({ a, onSchliessen }: { a: HandyBonsAnsicht; onSchliessen: () => void }) {
  const id = useId();
  const [wahl, setWahl] = useState(a.eingerichtet ?? a.ordner[0]?.kennung ?? '');
  const [fehler, setFehler] = useState<string | null>(null);
  const [laeuft, setLaeuft] = useState(false);
  const gewaehlt = a.ordner.find((o) => o.kennung === wahl) ?? null;
  const fertig = gewaehlt !== null && a.eingerichtet === gewaehlt.kennung;

  const einrichten = () => {
    if (!gewaehlt) return;
    setLaeuft(true);
    setFehler(null);
    aufrufen('handy_bons_einrichten', { kennung: gewaehlt.kennung })
      .then((r) => {
        onSchliessen();
        datenGeaendert();
        melden(r.meldung);
      })
      .catch((g: unknown) => setFehler(fehlertext(g)))
      .finally(() => setLaeuft(false));
  };

  return (
    <Dialog
      titel="Bons vom Handy"
      untertitel="Bon fotografieren – er landet von selbst im Eingang"
      breite="mittel"
      onSchliessen={onSchliessen}
      merkmale={{ 'data-handy-bons': '' }}
      fuss={
        <>
          <button type="button" className="knopf" onClick={onSchliessen}>
            {gewaehlt && !fertig ? 'Abbrechen' : 'Schließen'}
          </button>
          {gewaehlt && !fertig && (
            <button type="button" className="knopf knopf--haupt" disabled={laeuft || a.nur_lesen} onClick={einrichten} data-handy-einrichten>
              {gewaehlt.vorhanden ? 'Ordner beobachten' : 'Ordner anlegen und beobachten'}
            </button>
          )}
        </>
      }
    >
      <div className="hb">
        <p className="hb__einleitung">
          Dazu braucht es einen Ordner, den Handy und PC teilen. Das Programm sieht regelmäßig hinein und nimmt neue Fotos in den Eingang.{' '}
          <Hilfe titel="Bons vom Handy">{a.erklaerung}</Hilfe>
        </p>

        {a.leer && (
          <Hinweis
            merkmale={{ 'data-handy-leer': '' }}
            aktion={
              <button type="button" className="knopf knopf--klein knopf--text knopf--weiter" onClick={() => springen({ seite: 'ki', reiter: 'ordner', id: null })}>
                Zu den Ordner-Einstellungen →
              </button>
            }
          >
            {a.leer}
          </Hinweis>
        )}

        {a.anderer_ordner && (
          <p data-hinweis-stufe="achtung" className="hw hw--achtung hw--kasten" data-handy-anderer>
            {a.anderer_ordner}
          </p>
        )}

        {a.ordner.length > 0 && (
          <fieldset className="hb__wahl">
            <legend>1. Ordner auf diesem PC</legend>
            {a.ordner.map((o) => (
              <label key={o.kennung} className={`hb__ordner${wahl === o.kennung ? ' hb__ordner--gewaehlt' : ''}`} data-handy-ordner={o.kennung}>
                <input type="radio" name={`${id}-ordner`} checked={wahl === o.kennung} onChange={() => setWahl(o.kennung)} />
                <span className="hb__ordner-text">
                  <span className="hb__dienst">
                    {o.dienst}
                    {a.eingerichtet === o.kennung ? (
                      <span className="pille pille--gut">wird beobachtet</span>
                    ) : (
                      o.vorhanden && <span className="pille pille--neutral">Ordner gibt es schon</span>
                    )}
                  </span>
                  <span className="hb__pfad">{o.ziel}</span>
                  {o.hinweis && <span className="hb__achtung">{o.hinweis}</span>}
                </span>
              </label>
            ))}
          </fieldset>
        )}

        {gewaehlt && (
          <section className="hb__schritte" aria-labelledby={`${id}-s`}>
            <h3 id={`${id}-s`}>2. Auf dem Handy</h3>
            <ol data-handy-schritte>
              {gewaehlt.schritte.map((s) => (
                <li key={s}>{s}</li>
              ))}
            </ol>
          </section>
        )}

        <p className="hb__format">{a.format_hinweis}</p>

        {fehler && (
          <p className="hinweis hinweis--fehler" role="alert">
            {fehler}
          </p>
        )}
      </div>
    </Dialog>
  );
}

export function HandyBons({ onSchliessen }: { onSchliessen: () => void }) {
  const { daten, fehler } = useAnsicht('handy_bons_ansicht');
  if (daten) return <Inhalt a={daten} onSchliessen={onSchliessen} />;
  return (
    <Dialog titel="Bons vom Handy" breite="mittel" onSchliessen={onSchliessen} merkmale={{ 'data-handy-bons': '' }}>
      <div className="hb">
        {fehler ? (
          <p className="hinweis hinweis--fehler" role="alert">
            {fehler}
          </p>
        ) : (
          <p className="leise">Sucht die Cloud-Ordner auf diesem PC …</p>
        )}
      </div>
    </Dialog>
  );
}
