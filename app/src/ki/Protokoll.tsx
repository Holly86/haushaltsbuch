// Abschnitt „Protokoll der KI-Aufträge“ (System › KI und Automatik): alle Aufträge an die KI – ohne Inhalte.
import { Abschnitt } from '../teile/Abschnitt';
import type { KiAnsicht } from '../vertrag/ki';

export function Protokoll({ ansicht, offen = false }: { ansicht: KiAnsicht; offen?: boolean }) {
  return (
    <Abschnitt
      titel="Protokoll der KI-Aufträge"
      merken={offen ? undefined : 'ki.protokoll'}
      offen={offen}
      kurz="Jeder Auftrag an die KI mit Größe, Kosten und Ergebnis – nie mit Inhalten"
      merkmale={{ 'aria-label': 'Protokoll der KI-Aufträge' }}
    >
      {ansicht.protokoll.length === 0 ? (
        <p className="karte__leer">Noch kein Auftrag an die KI.</p>
      ) : (
        <div className="schiebekasten">
          <table className="ki-tabelle ki-protokoll">
            <thead>
              <tr>
                <th scope="col">Tag</th>
                <th scope="col">Aktion</th>
                <th scope="col" className="rechts">
                  Größe
                </th>
                <th scope="col" className="rechts">
                  Kosten
                </th>
                <th scope="col">Ergebnis</th>
                <th scope="col">Status</th>
              </tr>
            </thead>
            <tbody>
              {ansicht.protokoll.map((z) => (
                <tr key={z.id}>
                  <td className="zahl">{z.tag}</td>
                  <td className="ki-tabelle__name">
                    {z.aktion}
                    {z.prompt && (
                      <span className="ki-protokoll__prompt" title="Name und Version der Anweisung an die KI" data-prompt>
                        {z.prompt}
                      </span>
                    )}
                  </td>
                  <td className="rechts zahl">{z.groesse}</td>
                  <td className="rechts zahl">{z.kosten}</td>
                  <td>{z.ergebnis}</td>
                  <td>
                    <span className={`pille pille--${z.ton}`}>{z.status}</span>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
      <p className="tabelle__fuss" style={{ paddingTop: 12 }}>
        {ansicht.protokoll_hinweis}
      </p>
    </Abschnitt>
  );
}
