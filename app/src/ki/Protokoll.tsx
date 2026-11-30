// Reiter „Protokoll“: alle Aufträge an die KI – ohne Inhalte.
import type { KiAnsicht } from '../vertrag/ki';

export function Protokoll({ ansicht }: { ansicht: KiAnsicht }) {
  return (
    <section className="karte" aria-label="Protokoll der KI-Aufträge">
      <div className="karte__kopf">
        <h2 className="karte__titel">Protokoll der KI-Aufträge</h2>
      </div>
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
                  <td className="ki-tabelle__name">{z.aktion}</td>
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
    </section>
  );
}
