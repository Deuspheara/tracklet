// Writes every section of the app as a file, `<component>/<section>.imljson`, for reading, for
// pasting into the web editor, or for the editor schemas' validator:
//   node src/dump.mjs <directory>
import { mkdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { sections } from './app.mjs';

const target = process.argv[2];
if (!target) {
  console.error('usage: node src/dump.mjs <directory>');
  process.exit(1);
}
const all = sections();
const write = (dir, name, text) => {
  mkdirSync(join(target, dir), { recursive: true });
  writeFileSync(join(target, dir, `${name}.imljson`), text);
};
write('.', 'base', all.base);
for (const [section, text] of Object.entries(all.connection)) write('connections/tracklet', section, text);
for (const [name, rpc] of Object.entries(all.rpcs)) for (const s of ['api', 'parameters']) write(`rpcs/${name}`, s, rpc[s]);
for (const [name, hook] of Object.entries(all.webhooks)) for (const s of ['api', 'parameters', 'attach', 'detach']) write(`webhooks/${name}`, s, hook[s]);
for (const [name, m] of Object.entries(all.modules)) for (const s of ['api', 'parameters', 'expect', 'interface', 'samples']) write(`modules/${name}`, s, m[s]);
