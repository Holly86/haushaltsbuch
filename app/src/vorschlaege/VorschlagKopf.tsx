// Kopf über einem vorausgefüllten Formular (R3): woraus vorausgefüllt wurde, was die KI ergänzt
// hat, und die zugehörigen Buchungen (zugeklappt). Alle Texte kommen fertig aus dem Kern.
import { Abschnitt } from '../teile/Abschnitt';
import type { Vorlage } from '../vertrag/vorschlaege';
import './vorschlaege.css';

export function VorschlagKopf({ vorlage }: { vorlage: Vorlage }) {
  return (
    <div className="vs-kopf" data-vorschlag-kopf>
      <p className="vs-kopf__hinweis">{vorlage.hinweis}</p>
      {vorlage.ki && (
        <p className="vs-kopf__ki" data-vorschlag-ki>
          <span className="pille pille--info">KI</span> {vorlage.ki}
        </p>
      )}
      <Abschnitt flach titel={`Zugehörige Buchungen (${vorlage.buchungen.length})`} merkmale={{ 'data-vorschlag-buchungen': '' }}>
        <ul className="vs-buchungen">
          {vorlage.buchungen.map((b) => (
            <li key={b.umsatz_id} className="vs-buchung">
              <span className="vs-buchung__datum zahl">{b.datum}</span>
              <span className="vs-buchung__text">{b.text}</span>
              <span className="vs-buchung__betrag zahl">{b.betrag.text}</span>
            </li>
          ))}
        </ul>
      </Abschnitt>
    </div>
  );
}
