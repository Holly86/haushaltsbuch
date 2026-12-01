// Fußleiste eines Formular-Dialogs (Vorlage KITTEN): links Nebenaktionen, rechts „Abbrechen“ und
// der eine rote Hauptknopf. Der Hauptknopf gehört über `formId` zum Formular im Dialog.
import type { ReactNode } from 'react';

export function FussSpeichern({
  formId,
  onAbbrechen,
  text = 'Speichern',
  links,
}: {
  formId: string;
  onAbbrechen: () => void;
  text?: string;
  links?: ReactNode;
}) {
  return (
    <>
      {links && <span className="bz-fuss-links">{links}</span>}
      <button type="button" className="knopf" onClick={onAbbrechen}>
        Abbrechen
      </button>
      <button type="submit" form={formId} className="knopf knopf--haupt">
        {text}
      </button>
    </>
  );
}
