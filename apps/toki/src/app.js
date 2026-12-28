// The shell: title bar, navigation, theme, and the screen that is shown.

import '@fontsource-variable/inter';
import './styles.css';
import { api } from './bridge.js';
import { icon } from './icons.js';
import { h, attempt } from './ui.js';
import { t, translatePage } from './i18n.js';
import { day } from './views/day.js';
import { week } from './views/week.js';
import { dashboard } from './views/dashboard.js';
import { reports } from './views/reports.js';
import { settings } from './views/settings.js';

const screens = { day, week, dashboard, reports, settings };
const ctx = { api, overview: null, show, reload };
let current = 'day';

async function reload() {
  ctx.overview = await api.overview();
  return ctx.overview;
}

async function show(name, options = {}) {
  current = name;
  for (const b of document.querySelectorAll('#nav button')) b.classList.toggle('is-active', b.dataset.screen === name);
  document.getElementById('view-title').textContent = screens[name].title;
  const root = document.getElementById('view');
  root.replaceChildren();
  // Without a data file only Settings can help.
  if (ctx.overview.dataError && name !== 'settings') return show('settings');
  await attempt(() => screens[name].render(root, ctx, options));
}

function theme() {
  const stored = ctx.overview.theme;
  const dark = stored ? stored === 'dark' : matchMedia('(prefers-color-scheme: dark)').matches;
  document.documentElement.dataset.theme = dark ? 'dark' : 'light';
  document.getElementById('btn-theme').innerHTML = icon(dark ? 'sun' : 'moon');
}

function chrome() {
  const nav = document.getElementById('nav');
  for (const [name, s] of Object.entries(screens)) {
    nav.append(h('button', { 'data-screen': name, title: t('{screen} (Ctrl+{key})', { screen: s.title, key: s.key }), onclick: () => show(name), html: icon(s.icon) }, h('span', {}, s.title)));
  }
  document.getElementById('btn-theme').addEventListener('click', async () => {
    const next = document.documentElement.dataset.theme === 'dark' ? 'light' : 'dark';
    await api.setTheme(next);
    ctx.overview.theme = next;
    theme();
  });
  document.getElementById('win-min').addEventListener('click', () => api.minimize());
  document.getElementById('win-max').addEventListener('click', () => api.toggleMaximize());
  document.getElementById('win-close').addEventListener('click', () => api.close());
  const maximized = async () => document.body.classList.toggle('is-maximized', await api.isMaximized());
  api.onResized(maximized);
  matchMedia('(prefers-color-scheme: dark)').addEventListener('change', theme);
  document.addEventListener('keydown', (e) => {
    const screen = Object.entries(screens).find(([, s]) => e.ctrlKey && !e.shiftKey && e.key === s.key);
    if (screen) {
      e.preventDefault();
      show(screen[0]);
    }
  });
}

async function start() {
  translatePage();
  await reload();
  chrome();
  theme();
  await show(current);
  document.body.classList.add('is-ready');
  await api.show();
}

start();
