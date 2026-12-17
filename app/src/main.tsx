import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';
// Die Schriften liegen im Programm selbst (stil/schriften) – kein Netzaufruf nötig.
import './stil/farben-und-masse.css';
import './stil/oberflaeche.css';
import './stil/bausteine.css';
import './stil/diagramm.css';
import './stil/bewegung.css';
// Thema und Schriftgröße (je PC) vor dem ersten Zeichnen anwenden.
import './einstellungen/darstellungWahl';
import { App } from './App';

const wurzel = document.getElementById('wurzel');
if (wurzel) {
  createRoot(wurzel).render(
    <StrictMode>
      <App />
    </StrictMode>,
  );
}
