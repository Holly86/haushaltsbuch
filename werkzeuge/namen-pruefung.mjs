// Prüft, dass sich keine zwei Quelldateien nur in Groß-/Kleinschreibung unterscheiden
// (Windows unterscheidet das nicht – z. B. `erklaeren.ts` neben `Erklaeren.tsx` bricht dort den Bau).
import { readdirSync, statSync } from 'node:fs';
import { join, parse } from 'node:path';

const fehler = [];
function pruefe(ordner) {
  const gesehen = new Map();
  for (const name of readdirSync(ordner)) {
    if (name === 'node_modules' || name.startsWith('.')) continue;
    const pfad = join(ordner, name);
    if (statSync(pfad).isDirectory()) {
      pruefe(pfad);
      continue;
    }
    const { name: stamm, ext } = parse(name);
    const schluessel = ['.ts', '.tsx', '.js', '.mjs'].includes(ext) ? stamm.toLowerCase() : name.toLowerCase();
    const frueher = gesehen.get(schluessel);
    if (frueher && frueher !== name) fehler.push(`${join(ordner, frueher)} und ${pfad}`);
    gesehen.set(schluessel, name);
  }
}
for (const ordner of process.argv.slice(2)) pruefe(ordner);
if (fehler.length > 0) {
  console.error('Dateinamen, die sich nur in Groß-/Kleinschreibung unterscheiden (unter Windows dieselbe Datei):');
  for (const f of fehler) console.error(`  ${f}`);
  process.exit(1);
}
console.log('Dateinamen in Ordnung.');
