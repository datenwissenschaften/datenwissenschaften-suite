// The pop-up: one tab per section (Mail is Fumi, Clips is Hako). Each tab starts with its switch; while a section is off
// (test mode) the old tool stays in charge and Tomo only shows readings. First the state in one line and the daily actions;
// everything else waits in the closed "Settings".

import { invoke } from '@tauri-apps/api/core';
import { locale, translations } from '../../../shared/i18n.js';
import de from '../de.json';
import './styles.css';

const { t, translatePage } = translations(de);
translatePage();

const TIERS = { quiet: t('Quiet'), balanced: t('Balanced'), performance: t('Performance') };
// A forward's state comes from Rust, where code compares it; only what is shown is translated.
const STATES = { sent: t('sent'), 'would send': t('would send'), 'already sent': t('already sent'), failed: t('failed') };
let tab = 'fan';
let data = null;

/** Builds an element: el('div', { class: 'x', onclick }, child, 'text'). */
function el(tag, attrs = {}, ...children) {
  const node = document.createElement(tag);
  for (const [k, v] of Object.entries(attrs)) {
    if (k.startsWith('on')) node.addEventListener(k.slice(2), v);
    else if (v !== false && v != null) node.setAttribute(k, v === true ? '' : v);
  }
  node.append(...children.flat(Infinity).filter((c) => c != null && c !== false));
  return node;
}

/** A mail problem as shown: its fixed parts are translated. */
const problem = (e) => e.replace(/^Sorting stopped: /, () => t('Sorting stopped: '))
  .replace('login failed – reload from Vaultwarden', () => t('login failed – reload from Vaultwarden'));

/** Rust's `2026-12-28 10:05:00` (local time) as "28 Dec, 10:05". */
const when = (time) => new Date(time.replace(' ', 'T')).toLocaleString(locale('en-GB'), { day: 'numeric', month: 'short', hour: '2-digit', minute: '2-digit' });
/** A shortcut as a tooltip. */
const keys = (key) => t('Ctrl+Alt+{key}', { key });
const state = (...parts) => el('p', { class: 'state' }, parts.filter(Boolean).join(' · '));

const kv = (label, value, attrs = {}) => el('div', { class: 'kv' }, el('span', {}, label), el('span', attrs, value ?? '–'));

function showError(e) {
  const box = document.getElementById('error');
  box.textContent = String(e);
  box.hidden = !e;
}

/** Runs a command, then refreshes; errors show at the top. */
const run = (cmd, args) => invoke(cmd, args).then(() => (showError(''), refresh()), showError);

// The tabs whose settings are open; they stay open when a refresh rebuilds the tab.
const opened = new Set();
function settings(...children) {
  const name = tab;
  return el('details', { open: opened.has(name), ontoggle: (e) => (e.target.open ? opened.add(name) : opened.delete(name)) },
    el('summary', {}, t('Settings')), children);
}

function sectionSwitch(name, label, oldTool) {
  const on = data.sections[name];
  return el('div', { class: 'switch' },
    el('div', {}, el('strong', {}, label), !on && oldTool && el('small', {}, t('Off (test mode): {tool} stays in charge.', { tool: oldTool }))),
    el('button', { class: `toggle${on ? ' on' : ''}`, title: on ? t('Switch off') : t('Switch on'), onclick: () => run('section_set', { name, on: !on }) }));
}

function fanState(load, fan, temp) {
  return state(
    load != null && t('CPU {load}%', { load }),
    fan != null ? t('{n} rpm', { n: fan.toLocaleString() }) : t('bridge not running'),
    temp != null && `${Math.round(temp)} °C`,
  );
}

function fan() {
  const s = data.shizuka;
  const top = sectionSwitch('shizuka', 'Shizuka', 'Shizuka');
  if (!s) return [top, fanState(null, data.telemetry?.cpu_fan, data.telemetry?.temp)];
  const send = (name, value) => run('shizuka_send', { name, value });
  return [
    top,
    el('div', { class: 'tier' }, el('span', { class: 'dot', style: `background: var(--${s.tier})` }), TIERS[s.tier]),
    fanState(s.load, s.fan, s.temp),
    el('div', { class: 'row' }, ['auto', 'quiet', 'balanced', 'performance'].map((m) =>
      el('button', { class: s.mode === m ? 'on' : '', onclick: () => send('mode', m) }, TIERS[m] ?? 'Auto'))),
    el('div', { class: 'row' }, [['too_loud', t('Too loud')], ['right', t('Just right')], ['more_power', t('More power')]].map(([k, label]) =>
      el('button', { onclick: () => send(k) }, label))),
    settings(
      kv(t('Output'), el('button', { title: t('Click to change'), onclick: () => send('output', s.headphones ? 'speaker' : 'headphones') },
        `${s.headphones ? t('Headphones') : t('Speaker')}${s.output_guessed ? t(' (guess)') : ''}`)),
      el('label', {}, el('input', { type: 'checkbox', checked: s.ask, onchange: (e) => send('questions', String(e.target.checked)) }), t('Ask me now and then')),
    ),
  ];
}

function audio() {
  const k = data.kanade;
  const on = data.sections.kanade;
  return [
    sectionSwitch('kanade', 'Kanade', 'Kanade'),
    el('div', { class: 'card' }, k.outputs.map((name) => kv(name,
      el('button', { class: name === k.current ? 'on' : '', disabled: !on || !k.connected.includes(name), onclick: () => run('kanade_pick', { name }) },
        name === k.current ? t('Current') : k.connected.includes(name) ? t('Switch') : t('Not connected'))))),
    el('div', { class: 'row' }, el('button', { disabled: !on, title: keys('F11'), onclick: () => run('kanade_next') }, t('Next output'))),
    el('div', { class: 'card' }, kv(k.microphone, k.muted == null ? t('not connected') : k.muted ? t('muted') : t('on'))),
    el('div', { class: 'row' }, el('button', { disabled: !on || k.muted == null, title: keys('M'), onclick: () => run('kanade_mute') }, k.muted ? t('Unmute') : t('Mute'))),
  ];
}

function windows() {
  const { displays, rules } = data.ichi;
  return [
    sectionSwitch('ichi', 'Ichi', 'Ichi'),
    el('div', { class: 'card' }, rules.length ? rules.map((r) => kv(r.exe, `${r.display}${r.maximize ? t(', maximized') : ''}`)) : kv(t('No rules'), '')),
    settings(displays.map((d) => kv(`${d.width} × ${d.height}${d.primary ? t(' (primary)') : ''}`, d.selectors.join(', ') || '–'))),
  ];
}

// Typed values outlive the re-render that a status change (the index growing) causes.
const draft = {};
const field = (key, value, attrs) => {
  const node = el(attrs.rows ? 'textarea' : 'input', { id: key, ...attrs, oninput: (e) => { draft[key] = e.target.value; } });
  node.value = draft[key] ?? value;
  return node;
};

function saga() {
  const s = data.saga;
  const st = s.status;
  const last = st.last;
  const excluded = s.settings.excludeFromClaude.join('\n');
  const never = s.settings.excludeFromIndex.join('\n');
  const local = s.settings.localOnlyRoots.join('\n');
  const saveSettings = () => run('saga_settings_set', {
    root: draft.root ?? s.settings.root,
    excludeFromClaude: (draft.exclude ?? excluded).split('\n'),
    excludeFromIndex: (draft.never ?? never).split('\n'),
    localOnlyRoots: (draft.local ?? local).split('\n'),
  }).then(() => { delete draft.root; delete draft.exclude; delete draft.never; delete draft.local; });
  const saveKey = () => run('saga_key_set', { key: draft.key ?? '' }).then(() => { delete draft.key; });
  const problems = [
    st.error,
    !s.tesseract && t('Tesseract is not installed: scanned pages stay unread.'),
    st.model.startsWith('downloading ') && t('Search by meaning: downloading {progress}', { progress: st.model.slice(12) }),
    st.model.startsWith('failed: ') && t('Search by meaning is off: {error}', { error: st.model.slice(8) }),
    last?.failed > 0 && t('Unreadable PDFs: {count}', { count: last.failed.toLocaleString() }),
  ].filter(Boolean);
  return [
    sectionSwitch('saga', 'Saga', null),
    state(last ? t('{files} PDFs', { files: last.files.toLocaleString() }) : t('Not indexed yet'), st.updated && t('updated {time}', { time: when(st.updated) })),
    problems.map((text) => el('p', { class: 'problem' }, text)),
    el('div', { class: 'row' },
      el('button', { title: keys('F'), onclick: () => run('saga_toggle') }, t('Open Saga')),
      el('button', { disabled: st.updating, onclick: () => run('saga_reindex') }, st.updating ? t('Indexing {done} of {total}', { done: st.done, total: st.total }) : t('Update index'))),
    settings(
      el('label', { for: 'root', class: 'stack' }, t('PDFs under this folder (empty: Dropbox)'),
        field('root', s.settings.root, { type: 'text', placeholder: s.root, spellcheck: 'false' })),
      el('label', { for: 'never', class: 'stack' }, t('Never index (one folder per line)'),
        field('never', never, { rows: 3, spellcheck: 'false' })),
      el('p', { class: 'hint' }, t('Never read or shown, and never sent to Claude.')),
      el('label', { for: 'exclude', class: 'stack' }, t('Exclude folders from Claude (one per line)'),
        field('exclude', excluded, { rows: 3, spellcheck: 'false' })),
      el('p', { class: 'hint' }, t('Saga finds them, but nothing from them is sent to Claude.')),
      el('label', { for: 'local', class: 'stack' }, t('Local-only folders outside the folder above (one per line)'),
        field('local', local, { rows: 2, spellcheck: 'false', placeholder: t('e.g. D:\\Company') })),
      el('p', { class: 'hint' }, t('Never sent to Claude, but the index keeps their text unencrypted on this PC.')),
      el('div', { class: 'row' }, el('button', { onclick: saveSettings }, t('Save folders'))),
      el('label', { for: 'key', class: 'stack' }, s.hasKey ? t('Claude API key (stored)') : t('Claude API key (none: no reasons or answers)'),
        field('key', '', { type: 'password', placeholder: 'sk-ant-…', autocomplete: 'off' })),
      el('p', { class: 'hint' }, t('Only snippets of the best hits go to Claude, never whole files.')),
      el('div', { class: 'row' },
        el('button', { onclick: saveKey }, t('Save key')),
        el('button', { disabled: !s.hasKey, onclick: () => run('saga_key_forget') }, t('Forget key'))),
    ),
  ];
}

function mail() {
  const f = data.fumi;
  const s = f.settings;
  const st = f.status;
  const boxes = st.report?.mailboxes ?? [];
  const set = (change) => run('fumi_settings_set', { ...s, ...change });
  const sw = (key, label, off) => el('div', { class: 'switch' },
    el('div', {}, el('strong', {}, label), !s[key] && el('small', {}, off)),
    el('button', { class: `toggle${s[key] ? ' on' : ''}`, title: s[key] ? t('Switch off') : t('Switch on'), onclick: () => set({ [key]: !s[key] }) }));
  const loadLogins = () => invoke('fumi_load_logins').then((msg) => { showError(''); draft.fumiNote = msg; render(); refresh(); }, showError);
  const box = (b) => {
    const count = Object.values(b.moved).reduce((sum, n) => sum + n, 0).toLocaleString();
    const left = b.left.toLocaleString();
    // A mailbox that could not be read has no numbers, only its problem.
    const unread = b.errors.length > 0 && !b.left && count === '0';
    return [
      kv(b.name, unread ? null : b.sorted ? t('{count} moved · {left} left', { count, left }) : t('would move {count} · {left} left', { count, left })),
      b.errors.map((e) => el('p', { class: 'problem' }, problem(e))),
      b.errors.some((e) => e.includes('login failed')) && el('div', { class: 'row' }, el('button', { onclick: loadLogins }, t('Reload logins from Vaultwarden'))),
    ];
  };
  const details = (b) => [
    Object.entries(b.moved).map(([folder, n]) => kv(`${b.name} → ${folder}`, n.toLocaleString())),
    b.forwards.map((x) => kv(`${x.date} ${x.from}`,
      `${STATES[x.state] ?? t('held: {reason}', { reason: x.state.slice(6) })}: ${x.vendor}, ${x.parts.map((p) => (p === 'mail body' ? t('mail body') : p)).join(', ')}`,
      { title: x.subject })),
  ];
  const lastRun = boxes.flatMap(details).flat();
  return [
    sectionSwitch('fumi', 'Fumi', 'sort_mail.py'),
    state(st.running ? t('running now') : st.lastRun ? t('Last run {time}', { time: when(st.lastRun) }) : t('Not run yet'),
      !s.sortMail && t('dry run, no mail is moved')),
    [f.rulesError || st.error, st.report?.stopped && problem(st.report.stopped)].filter(Boolean).map((text) => el('p', { class: 'problem' }, text)),
    boxes.length > 0 && el('div', { class: 'card' }, boxes.map(box)),
    draft.fumiNote && el('p', { class: 'hint' }, draft.fumiNote),
    el('div', { class: 'row' }, el('button', { disabled: st.running, onclick: () => run('fumi_run') }, st.running ? t('Sorting…') : t('Sort now'))),
    settings(
      sw('sortMail', t('Move mail'), t('Off (dry run): Fumi only says what it would move.')),
      sw('forwardInvoices', t('Forward invoices to Xolo'), t('Off (dry run): Fumi only lists what it would send.')),
      el('label', { for: 'fumiInterval' }, t('Sort every'),
        field('fumiInterval', String(s.intervalMinutes), { type: 'text', size: 3, onchange: (e) => set({ intervalMinutes: Number(e.target.value) || 10 }).then(() => delete draft.fumiInterval) }), t('min')),
      lastRun.length > 0 && [el('h3', {}, t('Last run')), lastRun],
      el('h3', {}, t('Logins')),
      kv('Fastmail', f.logins.fastmail || t('none')),
      kv('iCloud', f.logins.icloud || t('none')),
      el('div', { class: 'row' },
        el('button', { onclick: loadLogins }, t('Load from Vaultwarden')),
        el('button', { disabled: !f.logins.fastmail && !f.logins.icloud, onclick: () => run('fumi_forget_logins') }, t('Forget logins'))),
      el('p', { class: 'hint' }, t('No mail text goes to an AI.')),
    ),
  ];
}

function clips() {
  const h = data.hako;
  const s = h.settings;
  const apps = s.excludeApps.join('\n');
  const save = () => run('hako_settings_set', { settings: {
    maxItems: Number(draft.hakoItems ?? s.maxItems) || 200,
    maxDays: Number(draft.hakoDays ?? s.maxDays) || 30,
    excludeApps: (draft.hakoApps ?? apps).split('\n').map((a) => a.trim()).filter(Boolean),
  } }).then(() => { delete draft.hakoItems; delete draft.hakoDays; delete draft.hakoApps; });
  return [
    sectionSwitch('hako', 'Hako', null),
    state(t('{count} kept, {pinned} pinned', { count: h.clips.toLocaleString(), pinned: h.pinned.toLocaleString() })),
    el('div', { class: 'row' },
      el('button', { disabled: !data.sections.hako, title: keys('V'), onclick: () => run('hako_toggle') }, t('Open Hako')),
      el('button', { disabled: h.clips === h.pinned, onclick: () => run('hako_clear', { pinnedToo: false }) }, t('Clear history'))),
    settings(
      el('div', { class: 'row' },
        el('label', { for: 'hakoItems' }, t('Keep at most'), field('hakoItems', String(s.maxItems), { type: 'text', size: 4 }), t('clips')),
        el('label', { for: 'hakoDays' }, t('for'), field('hakoDays', String(s.maxDays), { type: 'text', size: 3 }), t('days'))),
      el('label', { for: 'hakoApps', class: 'stack' }, t('Never keep clips from these apps (exe names, one per line)'),
        field('hakoApps', apps, { rows: 4, spellcheck: 'false' })),
      el('p', { class: 'hint' }, t('Passwords an app marks as private are never kept. Nothing leaves this PC.')),
      el('div', { class: 'row' },
        el('button', { onclick: save }, t('Save')),
        el('button', { disabled: !h.clips, onclick: () => run('hako_clear', { pinnedToo: true }) }, t('Clear, pinned too'))),
    ),
  ];
}

const VIEWS = {
  fan,
  audio,
  windows,
  saga,
  mail,
  clips,
};

function render() {
  document.getElementById('mode').hidden = Object.values(data.sections).some(Boolean);
  const [text, button] = data.update ?? [];
  const update = document.getElementById('update');
  update.hidden = !text;
  update.replaceChildren(...[text, button && el('button', { onclick: () => invoke('update_now').catch(showError) }, button)].filter(Boolean));
  if (data.settingsError) showError(data.settingsError);
  document.querySelectorAll('#tabs button').forEach((b) => b.classList.toggle('active', b.dataset.tab === tab));
  const focused = document.activeElement?.id;
  document.getElementById('view').replaceChildren(...[VIEWS[tab]()].flat(Infinity).filter(Boolean));
  if (focused) document.getElementById(focused)?.focus();
}

async function refresh() {
  try {
    const next = { ...(await invoke('overview')), saga: await invoke('saga_overview'), fumi: await invoke('fumi_overview'), hako: await invoke('hako_overview') };
    // Re-render only on a change, so a click isn't lost to a rebuilt button.
    if (JSON.stringify(next) === JSON.stringify(data)) return;
    data = next;
    render();
  } catch (e) {
    showError(e);
  }
}

document.querySelectorAll('#tabs button').forEach((b) => b.addEventListener('click', () => { tab = b.dataset.tab; delete draft.fumiNote; render(); }));
document.getElementById('quit').addEventListener('click', () => invoke('quit'));
document.addEventListener('keydown', (e) => e.key === 'Escape' && window.blur());
window.addEventListener('focus', refresh);
setInterval(() => document.hasFocus() && refresh(), 2000);
refresh();
