// AP2 · Dateien auf jeder Seite ins Fenster ziehen → Eingang (docs/PLAN-SCHRITT-1.md).
// Nur AP2 ändert diese Datei. Umschließt den Inhaltsbereich des Programms.
//
// Im Programm meldet Tauri gezogene Dateien mit ihren Pfaden; der Kern liest sie selbst.
// In der Browser-Vorschau gibt es keine Pfade: dort wird das Ablegen mit dem Dateinamen nachgespielt.
import { useEffect, useState, type ReactNode } from 'react';
import { imProgramm } from '../api';
import { meldungenSchliessen, pfadeAufnehmen, useMeldungen } from '../eingang/meldungen';
import { springen } from '../springen';
import '../eingang/eingang.css';

function ziehtDateien(ereignis: DragEvent): boolean {
  return ereignis.dataTransfer?.types.includes('Files') ?? false;
}

export function Ablage({ children }: { children: ReactNode }) {
  const [zieht, setZieht] = useState(false);
  const meldungen = useMeldungen();

  // Programm: Ereignis des Fensters mit Dateipfaden.
  useEffect(() => {
    if (!imProgramm) return;
    let abmelden: (() => void) | undefined;
    let beendet = false;
    void import('@tauri-apps/api/webview').then(({ getCurrentWebview }) =>
      getCurrentWebview()
        .onDragDropEvent((ereignis) => {
          const art = ereignis.payload.type;
          if (art === 'enter' || art === 'over') {
            setZieht(true);
          } else {
            setZieht(false);
            if (ereignis.payload.type === 'drop') {
              void pfadeAufnehmen(ereignis.payload.paths);
            }
          }
        })
        .then((weg) => {
          if (beendet) weg();
          else abmelden = weg;
        }),
    );
    return () => {
      beendet = true;
      abmelden?.();
    };
  }, []);

  // Browser-Vorschau: Ziehen und Ablegen über den Browser.
  useEffect(() => {
    if (imProgramm) return;
    let tiefe = 0;
    const rein = (ereignis: DragEvent) => {
      if (!ziehtDateien(ereignis)) return;
      ereignis.preventDefault();
      tiefe += 1;
      setZieht(true);
    };
    const drueber = (ereignis: DragEvent) => {
      if (ziehtDateien(ereignis)) ereignis.preventDefault();
    };
    const raus = (ereignis: DragEvent) => {
      if (!ziehtDateien(ereignis)) return;
      tiefe = Math.max(0, tiefe - 1);
      if (tiefe === 0) setZieht(false);
    };
    const ablegen = (ereignis: DragEvent) => {
      if (!ziehtDateien(ereignis)) return;
      ereignis.preventDefault();
      tiefe = 0;
      setZieht(false);
      const namen = Array.from(ereignis.dataTransfer?.files ?? []).map((datei) => datei.name);
      void pfadeAufnehmen(namen);
    };
    window.addEventListener('dragenter', rein);
    window.addEventListener('dragover', drueber);
    window.addEventListener('dragleave', raus);
    window.addEventListener('drop', ablegen);
    return () => {
      window.removeEventListener('dragenter', rein);
      window.removeEventListener('dragover', drueber);
      window.removeEventListener('dragleave', raus);
      window.removeEventListener('drop', ablegen);
    };
  }, []);

  return (
    <div className="ablage">
      {children}
      {zieht && (
        <div className="ablage__hinweis" role="status" data-ablage-hinweis>
          <span>Hier loslassen – kommt in den Eingang</span>
        </div>
      )}
      {meldungen.length > 0 && (
        <section
          className="eingangsmeldung karte"
          role="status"
          aria-label="Im Eingang angekommen"
          data-eingangsmeldung
        >
          <div className="eingangsmeldung__kopf">
            <strong>Im Eingang</strong>
            <button
              type="button"
              className="knopf knopf--klein knopf--text knopf--weiter"
              onClick={() => {
                meldungenSchliessen();
                springen({ seite: 'eingang', reiter: null, id: null });
              }}
            >
              Zum Eingang →
            </button>
            <button type="button" className="knopf knopf--klein" onClick={meldungenSchliessen}>
              Schließen
            </button>
          </div>
          <ul className="eingangsmeldung__liste">
            {meldungen.map((meldung, nummer) => (
              <li key={nummer} className={`hinweis hinweis--${meldung.ton === 'neutral' ? 'info' : meldung.ton}`}>
                {meldung.dateiname && <span className="hinweis__titel">{meldung.dateiname}: </span>}
                {meldung.text}
              </li>
            ))}
          </ul>
        </section>
      )}
    </div>
  );
}
