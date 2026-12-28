// Bundles the pop-up, the Kumo panel, the Saga window, the Hako strip and the question window into dist/, which Tauri serves.
// `--watch` rebuilds on change.
import * as esbuild from 'esbuild';
import { copyFile, mkdir } from 'node:fs/promises';

const watch = process.argv.includes('--watch');
await mkdir('dist', { recursive: true });
for (const page of ['index.html', 'panel.html', 'saga.html', 'hako.html', 'ask.html']) await copyFile(`src/${page}`, `dist/${page}`);

const ctx = await esbuild.context({
  entryPoints: { popup: 'src/popup.js', panel: 'src/panel.js', saga: 'src/saga.js', hako: 'src/hako.js', ask: 'src/ask.js' },
  bundle: true,
  outdir: 'dist',
  format: 'iife',
  target: 'chrome130',
  minify: !watch,
  sourcemap: watch ? 'inline' : false,
  logLevel: 'info',
});
if (watch) await ctx.watch();
else {
  await ctx.rebuild();
  await ctx.dispose();
}
