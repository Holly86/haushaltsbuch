// T1 · Eingabe einer Einstellung nach ihrer Art (aus dem Kern): Zahl mit Einheit, Betrag in Euro,
// Prozent, ja/nein, Auswahl, Text; U4: mehrere Kategorien als Kästchen. Die Oberfläche prüft nichts selbst – das macht der Kern.
import type { EinstellungZeile } from '../vertrag/einstellungen';

interface Eigenschaften {
  zeile: EinstellungZeile;
  wert: string;
  onWert: (wert: string) => void;
  gesperrt: boolean;
  /** Kennung für das Feld (für die Beschriftung). */
  id: string;
}

export function EinstellungEingabe({ zeile, wert, onWert, gesperrt, id }: Eigenschaften) {
  const e = zeile.eingabe;

  if (e.art === 'janein' || (e.art === 'wahl' && e.wahl.length <= 3)) {
    return (
      <fieldset className="umschalter es-umschalter" disabled={gesperrt}>
        <legend>{zeile.titel}</legend>
        <div className="umschalter__flaeche">
          {e.wahl.map((p) => (
            <label key={p.wert} className="umschalter__wahl">
              <input
                type="radio"
                name={id}
                value={p.wert}
                checked={wert === p.wert}
                onChange={() => onWert(p.wert)}
              />
              <span>{p.text}</span>
            </label>
          ))}
        </div>
      </fieldset>
    );
  }

  if (e.art === 'wahl') {
    return (
      <label className="feld" htmlFor={id}>
        {zeile.titel}
        <select
          id={id}
          className="eingabe"
          value={wert}
          disabled={gesperrt}
          onChange={(ereignis) => onWert(ereignis.target.value)}
        >
          {e.wahl.map((p) => (
            <option key={p.wert} value={p.wert}>
              {p.text}
            </option>
          ))}
        </select>
      </label>
    );
  }

  // U4: mehrere Kategorien als Kästchen; gespeichert werden die Kennungen mit Komma.
  if (e.art === 'kategorien') {
    const gewaehlt = new Set(wert.split(',').map((k) => k.trim()).filter((k) => k !== ''));
    const umschalten = (kennung: string, an: boolean) => {
      if (an) gewaehlt.add(kennung);
      else gewaehlt.delete(kennung);
      onWert(e.wahl.filter((p) => gewaehlt.has(p.wert)).map((p) => p.wert).join(','));
    };
    return (
      <fieldset className="es-kaestchen" disabled={gesperrt} data-kaestchen={id}>
        <legend>{zeile.titel}</legend>
        {e.wahl.map((p) => (
          <label key={p.wert} className="es-kaestchen__wahl">
            <input
              type="checkbox"
              value={p.wert}
              checked={gewaehlt.has(p.wert)}
              onChange={(ereignis) => umschalten(p.wert, ereignis.target.checked)}
            />
            <span>{p.text}</span>
          </label>
        ))}
      </fieldset>
    );
  }

  if (e.art === 'mehrzeilig') {
    return (
      <label className="feld" htmlFor={id}>
        {zeile.titel}
        <textarea
          id={id}
          className="eingabe es-mehrzeilig"
          rows={5}
          value={wert}
          disabled={gesperrt}
          onChange={(ereignis) => onWert(ereignis.target.value)}
        />
      </label>
    );
  }

  const zahlenfeld = e.art === 'zahl' || e.art === 'prozent' || e.art === 'betrag';
  return (
    <label className="feld" htmlFor={id}>
      {zeile.titel}
      <span className="es-mit-einheit">
        <input
          id={id}
          className={`eingabe${zahlenfeld ? ' zahl' : ''}`}
          inputMode={e.art === 'betrag' ? 'decimal' : zahlenfeld ? 'numeric' : undefined}
          autoComplete="off"
          value={wert}
          disabled={gesperrt}
          onChange={(ereignis) => onWert(ereignis.target.value)}
        />
        {e.einheit && <span className="es-einheit">{e.einheit}</span>}
      </span>
    </label>
  );
}
