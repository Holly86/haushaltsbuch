import { defineConfig } from 'vite';
import react from '@vitejs/plugin-react';

// Einstellungen passend für Tauri: fester Port, keine gelöschte Konsole.
export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  envPrefix: ['VITE_', 'TAURI_'],
  server: {
    port: 1420,
    strictPort: true,
    watch: { ignored: ['**/src-tauri/**'] },
  },
  build: { outDir: 'dist', target: 'es2022' },
});
