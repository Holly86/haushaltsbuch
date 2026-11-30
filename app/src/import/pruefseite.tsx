// Prüfseite für Vorschau und Oberflächentests (AP1): zeigt die Spaltenzuordnung allein.
// Nicht Teil des Programms – im Programm bindet der Eingang (AP2) <ImportZuordnung /> ein.
import { StrictMode, useState } from 'react';
import { createRoot } from 'react-dom/client';
import '@fontsource/inter/400.css';
import '@fontsource/inter/500.css';
import '@fontsource/inter/600.css';
import '@fontsource/inter/700.css';
import '../stil/farben-und-masse.css';
import '../stil/oberflaeche.css';
import { ImportZuordnung } from '../teile/ImportZuordnung';

function Pruefseite() {
  const [fertig, setFertig] = useState(false);
  return (
    <main className="inhalt import-pruefseite" data-fertig={fertig ? 'ja' : undefined}>
      <ImportZuordnung dokumentId={1} onFertig={() => setFertig(true)} />
    </main>
  );
}

const wurzel = document.getElementById('wurzel');
if (wurzel) {
  createRoot(wurzel).render(
    <StrictMode>
      <Pruefseite />
    </StrictMode>,
  );
}
