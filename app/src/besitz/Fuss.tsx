// Fußleiste eines Formular-Dialogs (Vorlage KITTEN): links Nebenaktionen, rechts „Abbrechen“ und
// der eine rote Hauptknopf. Der Hauptknopf gehört über `formId` zum Formular im Dialog.
import type { ReactNode } from 'react';

export function FussSpeichern({
  formId,
  onAbbrechen,
  text = 'Speichern',
  links,
  aus = false,
}: {
  formId: string;
  onAbbrechen: () => void;
  text?: string;
  links?: ReactNode;
  /** Hauptknopf gesperrt (z. B. solange eine Pflichtwahl fehlt). */
  aus?: boolean;
}) {
  return (
    <>
      {links && <span className="bz-fuss-links">{links}</span>}
      <button type="button" className="knopf" onClick={onAbbrechen}>
        Abbrechen
      </button>
      <button type="submit" form={formId} className="knopf knopf--haupt" disabled={aus}>
        {text}
      </button>
    </>
  );
}
