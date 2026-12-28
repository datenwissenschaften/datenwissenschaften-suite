// The shell: title bar, navigation and the screen that is shown.

import '@fontsource-variable/inter';
import './styles.css';
import { api } from './bridge.js';
import { t, translatePage } from './i18n.js';
import { icon } from './icons.js';
import { h, attempt, refreshAges } from './ui.js';
import { overview } from './views/overview.js';
import { alerts } from './views/alerts.js';
import { servers } from './views/servers.js';
import { findings } from './views/findings.js';
import { iso } from './views/iso.js';
import { handbook } from './views/handbook.js';
import { advisories } from './views/advisories.js';
import { settings } from './views/settings.js';

const screens = { overview, alerts, servers, findings, iso, handbook, advisories, settings };
const ctx = { data: null, show, reload };
let current = 'overview';
let drawn = '';

/** Fetches and draws again. While nothing changed only the ages move, so scrolling and focus stay. */
async function reload() {
  const data = await attempt(api.overview);
  if (!data) return;
  const text = JSON.stringify(data);
  if (text === drawn) return refreshAges();
  drawn = text;
  ctx.data = data;
  // Settings keep what is being typed; saving draws them again.
  if (current !== 'settings') draw();
  chrome();
}

function draw() {
  const root = document.getElementById('view');
  const { view } = ctx.data;
  const book = document.getElementById('book');
  book.hidden = true; // The handbook screen shows it again.
  root.className = '';
  if (!view && current !== 'settings') return root.replaceChildren(h('p', { class: 'empty' }, t('Reading the evidence folder…')));
  root.replaceChildren(...[screens[current].render(ctx)].flat(Infinity).filter(Boolean));
  root.className = book.hidden ? '' : 'is-handbook';
}

function show(name) {
  current = name;
  for (const b of document.querySelectorAll('#nav button')) b.classList.toggle('is-active', b.dataset.screen === name);
  document.getElementById('view-title').textContent = screens[name].title;
  document.getElementById('view').scrollTop = 0;
  if (ctx.data) draw();
}

/** What the frame says: the update that waits and the counts in the navigation. */
function chrome() {
  const { update, view } = ctx.data;
  const button = document.getElementById('btn-update');
  button.hidden = !update;
  if (update) button.textContent = update[1] ? t('Restart to update to {version}', { version: update[0] }) : t('Quit to update to {version}', { version: update[0] });
  const counts = { overview: view?.attention.length, alerts: view?.all.alerts.filter((g) => g.new).length, advisories: view?.advisories.filter((a) => a.new).length };
  for (const b of document.querySelectorAll('#nav button')) b.querySelector('.count').textContent = counts[b.dataset.screen] || '';
}

function start() {
  translatePage();
  const nav = document.getElementById('nav');
  Object.entries(screens).forEach(([name, s], i) => {
    nav.append(h('button', { 'data-screen': name, title: t('{screen} (Ctrl+{number})', { screen: s.title, number: i + 1 }), onclick: () => show(name) }, icon(name), h('span', {}, s.title), h('span', { class: 'count' })));
  });
  document.getElementById('btn-update').addEventListener('click', api.updateNow);
  document.getElementById('win-min').addEventListener('click', api.minimize);
  document.getElementById('win-max').addEventListener('click', api.toggleMaximize);
  document.getElementById('win-close').addEventListener('click', api.close);
  api.onResized(async () => document.body.classList.toggle('is-maximized', await api.isMaximized()));
  const dark = matchMedia('(prefers-color-scheme: dark)');
  const theme = () => (document.documentElement.dataset.theme = dark.matches ? 'dark' : 'light');
  dark.addEventListener('change', theme);
  theme();
  document.addEventListener('keydown', (e) => {
    const name = Object.keys(screens)[Number(e.key) - 1];
    if (e.ctrlKey && !e.shiftKey && !e.altKey && name) {
      e.preventDefault();
      show(name);
    }
  });
  show(current);
  document.body.classList.add('is-ready');
  api.onRead(reload);
  reload();
}

start();
