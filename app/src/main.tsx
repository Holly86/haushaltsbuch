import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';
// Schrift Inter liegt im Programm selbst – kein Netzaufruf nötig.
import '@fontsource/inter/400.css';
import '@fontsource/inter/500.css';
import '@fontsource/inter/600.css';
import '@fontsource/inter/700.css';
import './stil/farben-und-masse.css';
import './stil/oberflaeche.css';
import { App } from './App';

const wurzel = document.getElementById('wurzel');
if (wurzel) {
  createRoot(wurzel).render(
    <StrictMode>
      <App />
    </StrictMode>,
  );
}
