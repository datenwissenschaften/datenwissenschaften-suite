// Bundles the renderer into dist/ and copies the pdf.js runtime files it loads at run time.
import { build } from 'esbuild';
import { cpSync, mkdirSync, rmSync, copyFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const dist = join(root, 'dist');
const pdfjs = join(root, 'node_modules', 'pdfjs-dist');

rmSync(dist, { recursive: true, force: true });
mkdirSync(join(dist, 'pdfjs'), { recursive: true });

await build({
  entryPoints: { app: join(root, 'src', 'app.js'), app_css: join(root, 'src', 'style.css') },
  outdir: dist,
  entryNames: '[name]',
  bundle: true,
  format: 'esm',
  target: 'chrome140',
  minify: true,
  sourcemap: true,
  loader: { '.woff2': 'file', '.woff': 'file', '.svg': 'file', '.png': 'file', '.gif': 'file', '.cur': 'file' },
  assetNames: 'assets/[name]-[hash]',
  logLevel: 'warning',
});
// esbuild names the CSS output after its entry; index.html loads app.css.
copyFileSync(join(dist, 'app_css.css'), join(dist, 'app.css'));
rmSync(join(dist, 'app_css.css'));
rmSync(join(dist, 'app_css.css.map'), { force: true });

copyFileSync(join(root, 'src', 'index.html'), join(dist, 'index.html'));
copyFileSync(join(root, 'src-tauri', 'icons', '128x128@2x.png'), join(dist, 'icon.png'));
for (const f of ['pdf.worker.min.mjs', 'pdf.sandbox.min.mjs']) copyFileSync(join(pdfjs, 'build', f), join(dist, 'pdfjs', f));
for (const d of ['cmaps', 'standard_fonts', 'wasm', 'iccs']) cpSync(join(pdfjs, d), join(dist, 'pdfjs', d), { recursive: true });
cpSync(join(pdfjs, 'web', 'images'), join(dist, 'pdfjs', 'images'), { recursive: true });
console.log('built dist/');
