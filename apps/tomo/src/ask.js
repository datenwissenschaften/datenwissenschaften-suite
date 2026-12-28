// "How is it?": Shizuka asks now and then; the answer teaches it. Closes itself after 30 s.

import { invoke } from '@tauri-apps/api/core';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { translations } from '../../../shared/i18n.js';
import de from '../de.json';
import './styles.css';

const { t, translatePage } = translations(de);
translatePage();

const TIERS = { quiet: t('Quiet'), balanced: t('Balanced'), performance: t('Performance') };
const AUDIO = { headphones: t('headphones'), music: t('music on speakers'), silent: t('silent') };
const close = () => getCurrentWindow().close();

invoke('shizuka_question').then((q) => {
  if (!q) return close();
  document.getElementById('question').textContent = t('{tier} with {app} ({audio}). How is it?', { tier: TIERS[q.tier], app: q.app, audio: AUDIO[q.audio] });
});
document.querySelectorAll('button[data-answer]').forEach((b) =>
  b.addEventListener('click', () => invoke('shizuka_send', { name: b.dataset.answer }).finally(close)));
setTimeout(close, 30000);
