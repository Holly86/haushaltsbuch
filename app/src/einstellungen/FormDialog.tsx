// V6 · Kleine Bausteine für Einstellungen an ihrem Ort: eine Zeile „Name · Wert · Ändern“ und ein
// Dialog mit Formular, dessen Hauptknopf (rot) und „Abbrechen“ in der Fußleiste stehen.
import { useId, type ReactNode } from 'react';
import { Dialog, type DialogBreite } from '../teile/Dialog';

interface AngabeEigenschaften {
  name: ReactNode;
  children: ReactNode;
  /** Knopf rechts, meist „Ändern“. */
  knopf?: ReactNode;
  merkmale?: Record<string, string>;
}

/** Zeile „Name · Wert · Knopf“ wie unter Daten und Sicherung. */
export function Angabe({ name, children, knopf, merkmale }: AngabeEigenschaften) {
  return (
    <div className="angabe angabe--breit sy-angabe" {...merkmale}>
      <span className="angabe__name">{name}</span>
      <span className="angabe__wert">{children}</span>
      {knopf && <span className="sy-angabe__knopf">{knopf}</span>}
    </div>
  );
}

interface DialogEigenschaften {
  titel: string;
  untertitel?: string;
  breite?: DialogBreite;
  onSchliessen: () => void;
  /** Speichern; der Dialog schließt sich selbst nicht – das macht der Aufrufer bei Erfolg. */
  onSpeichern: () => void;
  speichernText?: string;
  /** Hauptknopf gesperrt (nur ansehen, beschäftigt, nichts geändert). */
  gesperrt?: boolean;
  /** Fehler aus dem Kern, steht im Dialog über der Fußleiste. */
  fehler?: string | null;
  /** Weitere Knöpfe links in der Fußleiste (z. B. „Entfernen“). */
  weitere?: ReactNode;
  merkmale?: Record<string, string>;
  children: ReactNode;
}

/** Einstellungs-Dialog: Formular im Inhalt, „Abbrechen“ und der eine rote Knopf in der Fußleiste. */
export function FormDialog({
  titel,
  untertitel,
  breite = 'schmal',
  onSchliessen,
  onSpeichern,
  speichernText = 'Speichern',
  gesperrt = false,
  fehler,
  weitere,
  merkmale,
  children,
}: DialogEigenschaften) {
  const formId = useId();
  return (
    <Dialog
      titel={titel}
      untertitel={untertitel}
      breite={breite}
      onSchliessen={onSchliessen}
      merkmale={merkmale}
      fuss={
        <>
          {weitere && <span className="sy-fuss-links">{weitere}</span>}
          <button type="button" className="knopf" onClick={onSchliessen}>
            Abbrechen
          </button>
          <button type="submit" form={formId} className="knopf knopf--haupt" disabled={gesperrt}>
            {speichernText}
          </button>
        </>
      }
    >
      <form
        id={formId}
        className="karte__inhalt sy-formular"
        noValidate
        onSubmit={(ereignis) => {
          ereignis.preventDefault();
          if (!gesperrt) onSpeichern();
        }}
      >
        {children}
        {fehler && (
          <div className="hinweis hinweis--fehler" role="alert">
            {fehler}
          </div>
        )}
      </form>
    </Dialog>
  );
}
