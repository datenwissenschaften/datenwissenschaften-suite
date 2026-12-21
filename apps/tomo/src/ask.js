// "How is it?": Shizuka asks now and then; the answer teaches it. Closes itself after 30 s.

import { invoke } from '@tauri-apps/api/core';
import { getCurrentWindow } from '@tauri-apps/api/window';
import './styles.css';

const TIERS = { quiet: 'Quiet', balanced: 'Balanced', performance: 'Performance' };
const AUDIO = { headphones: 'headphones', music: 'music on speakers', silent: 'silent' };
const close = () => getCurrentWindow().close();

invoke('shizuka_question').then((q) => {
  if (!q) return close();
  document.getElementById('question').textContent = `${TIERS[q.tier]} with ${q.app} (${AUDIO[q.audio]}). How is it?`;
});
document.querySelectorAll('button[data-answer]').forEach((b) =>
  b.addEventListener('click', () => invoke('shizuka_send', { name: b.dataset.answer }).finally(close)));
setTimeout(close, 30000);
