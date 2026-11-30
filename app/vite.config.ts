import { defineConfig } from 'vite';
import react from '@vitejs/plugin-react';

// Einstellungen passend für Tauri: fester Port, keine gelöschte Konsole.
export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  envPrefix: ['VITE_', 'TAURI_'],
  server: {
    // Mehrere Arbeitskopien testen gleichzeitig: dann je eine eigene VORSCHAU_PORT setzen.
    port: Number(process.env.VORSCHAU_PORT ?? 1420),
    strictPort: true,
    watch: { ignored: ['**/src-tauri/**'] },
  },
  build: {
    outDir: 'dist',
    target: 'es2022',
    // Die Beispieldaten in public/ braucht nur die Browser-Vorschau. Baut die Tauri-CLI das
    // Programm (TAURI_ENV_PLATFORM ist gesetzt), kommen sie nicht ins fertige Programm.
    copyPublicDir: !process.env.TAURI_ENV_PLATFORM,
  },
});
