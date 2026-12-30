// Every text the code asks for has a German entry with the same placeholders, and no entry is left over.
import assert from 'node:assert/strict';
import { readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';

const root = join(import.meta.dirname, '..');
const read = (path) => readFileSync(join(root, path), 'utf8');
const files = (dir, ends) =>
  readdirSync(join(root, dir), { recursive: true })
    .map((name) => join(dir, name))
    .filter((name) => ends.test(name) && !/[\\/](node_modules|dist|target|gen|tests|examples)[\\/]/.test(name));

const unquote = (literal) => (literal[0] === '"' ? JSON.parse(literal) : JSON.parse(`"${literal.slice(1, -1).replaceAll("\\'", "'").replaceAll('"', '\\"')}"`));
const matches = (text, pattern) => [...text.matchAll(pattern)].map((m) => unquote(m[1]));
const STRING = String.raw`('(?:[^'\\\n]|\\.)*'|"(?:[^"\\]|\\.)*")`;
const inScript = (path) => matches(read(path), new RegExp(String.raw`(?<![\w.$])t\(\s*${STRING}`, 'g'));
// a line break after a backslash in a Rust text continues it without the indent
const inRust = (path) => matches(read(path).replace(/\\\r?\n\s*/g, ''), new RegExp(String.raw`\btr!\(\s*${STRING}`, 'g'));

const holes = (text) => [...text.matchAll(/\{\w+\}/g)].map(String).sort().join();
const shared = JSON.parse(read('shared/de.json'));
const common = files('crates', /\.rs$/).filter((path) => !/i18n/.test(path)).flatMap(inRust);
const usedAnywhere = new Set(common);
const problems = common.filter((text) => !(text in shared)).map((text) => `shared/de.json misses: ${text}`);

for (const app of ['kami', 'sumi', 'toki', 'tomo', 'tsugi', 'yagura']) {
  const de = JSON.parse(read(`apps/${app}/de.json`));
  const code = [...files(`apps/${app}/src`, /\.js$/).flatMap(inScript), ...files(`apps/${app}/src-tauri`, /\.rs$/).flatMap(inRust)];
  const pages = files(`apps/${app}/src`, /\.html$/).map(read).join('\n');
  code.forEach((text) => usedAnywhere.add(text));
  problems.push(...code.filter((text) => !(text in de) && !(text in shared)).map((text) => `apps/${app}/de.json misses: ${text}`));
  problems.push(...Object.keys(de).filter((text) => !code.includes(text) && !pages.includes(text)).map((text) => `apps/${app}/de.json has an unused: ${text}`));
  problems.push(...Object.keys(de).filter((text) => text in shared).map((text) => `apps/${app}/de.json repeats shared/de.json: ${text}`));
  for (const [english, german] of Object.entries({ ...shared, ...de })) {
    if (holes(english) !== holes(german)) problems.push(`placeholders differ: ${english} → ${german}`);
  }
}
assert.deepEqual([...new Set(problems)], []);
