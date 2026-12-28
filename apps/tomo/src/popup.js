// The pop-up: one tab per section (Mail is Fumi, Clips is Hako). Each tab starts with its switch; while a section is off
// (test mode) the old tool stays in charge and Tomo only shows readings.

import { invoke } from '@tauri-apps/api/core';
import './styles.css';

const TIERS = { quiet: 'Quiet', balanced: 'Balanced', performance: 'Performance' };
const FAN_PROFILE = { 0: 'Standard', 1: 'Performance', 2: 'Whisper' };
let tab = 'fan';
let data = null;

/** Builds an element: el('div', { class: 'x', onclick }, child, 'text'). */
function el(tag, attrs = {}, ...children) {
  const node = document.createElement(tag);
  for (const [k, v] of Object.entries(attrs)) {
    if (k.startsWith('on')) node.addEventListener(k.slice(2), v);
    else if (v !== false && v != null) node.setAttribute(k, v === true ? '' : v);
  }
  node.append(...children.flat().filter((c) => c != null && c !== false));
  return node;
}

const kv = (label, value, attrs = {}) => el('div', { class: 'kv' }, el('span', {}, label), el('span', attrs, value ?? '–'));

function showError(e) {
  const box = document.getElementById('error');
  box.textContent = String(e);
  box.hidden = !e;
}

/** Runs a command, then refreshes; errors show at the top. */
const run = (cmd, args) => invoke(cmd, args).then(() => (showError(''), refresh()), showError);

function sectionSwitch(name, label, oldTool) {
  const on = data.sections[name];
  const off = oldTool ? `Off (test mode): ${oldTool} stays in charge.` : 'Off.';
  return el('div', { class: 'switch' },
    el('div', {}, el('strong', {}, label), el('small', {}, on ? 'On: Tomo is in charge.' : off)),
    el('button', { class: `toggle${on ? ' on' : ''}`, title: on ? 'Switch off' : 'Switch on', onclick: () => run('section_set', { name, on: !on }) }));
}

function fanOff() {
  const t = data.telemetry;
  return el('div', { class: 'card' },
    kv('Bridge', t ? 'running' : 'not running'),
    t && kv('Fan profile', FAN_PROFILE[t.policy] ?? t.policy),
    t && kv('CPU fan', t.cpu_fan != null ? `${t.cpu_fan.toLocaleString()} rpm` : null),
    t && kv('GPU fan', t.gpu_fan != null ? `${t.gpu_fan.toLocaleString()} rpm` : null),
    t && kv('Temperature (ACPI)', t.temp != null ? `${Math.round(t.temp)} °C` : null));
}

function fanOn(s) {
  const send = (name, value) => run('shizuka_send', { name, value });
  const sub = s.mode !== 'auto' ? 'Fixed mode · Auto is off' : s.held ? 'Auto · holding your last choice' : `Auto · score ${s.score.toFixed(2)}`;
  const learned = s.learned.map(([k, v]) => `${k.split(':')[1]} ${v >= 0 ? '+' : ''}${v.toFixed(2)}`).join(', ');
  const b = s.bias || {};
  return [
    el('div', { class: 'tier' }, el('span', { class: 'dot', style: `background: var(--${s.tier})` }), TIERS[s.tier]),
    el('div', { class: 'sub' }, sub),
    el('div', { class: 'row' }, ['auto', 'quiet', 'balanced', 'performance'].map((m) =>
      el('button', { class: s.mode === m ? 'on' : '', onclick: () => send('mode', m) }, m[0].toUpperCase() + m.slice(1)))),
    el('div', { class: 'card' },
      kv('CPU', `${s.load}% now · ${s.load_avg}% avg`),
      kv('Fan', s.fan != null ? `${s.fan.toLocaleString()} rpm` : 'bridge not running'),
      kv('Temperature (ACPI, slow)', s.temp != null ? `${Math.round(s.temp)} °C` : null),
      kv('Output', `${s.headphones ? 'Headphones' : 'Speaker'}${s.output_guessed ? ' (guess, click to change)' : ' (click to change)'}`,
        { class: 'clickable', onclick: () => send('output', s.headphones ? 'speaker' : 'headphones') }),
      kv('Sound', s.playing ? 'Playing' : 'Silent'),
      kv('Focused app', s.app),
      kv('Power', s.ac ? 'Plugged in' : 'Battery (max. Balanced)')),
    el('div', { class: 'sub' }, 'How is it right now?'),
    el('div', { class: 'row' }, [['too_loud', 'Too loud'], ['right', 'Just right'], ['more_power', 'More power']].map(([k, t]) =>
      el('button', { onclick: () => send(k) }, t))),
    el('p', { class: 'hint' }, `Noise tolerance here: audio ${b.audio ?? 0} · app ${b.app ?? 0} · time ${b.hour ?? 0}. Learned: ${learned || 'nothing yet'}`),
    el('label', {}, el('input', { type: 'checkbox', checked: s.ask, onchange: (e) => send('questions', String(e.target.checked)) }), 'Ask me now and then'),
  ];
}

function audio() {
  const k = data.kanade;
  const on = data.sections.kanade;
  return [
    sectionSwitch('kanade', 'Kanade', 'Kanade'),
    el('h3', {}, 'Outputs'),
    el('div', { class: 'card' }, k.outputs.map((name) => kv(name,
      el('button', { class: name === k.current ? 'on' : '', disabled: !on || !k.connected.includes(name), onclick: () => run('kanade_pick', { name }) },
        name === k.current ? 'Current' : k.connected.includes(name) ? 'Switch' : 'Not connected')))),
    el('div', { class: 'row' }, el('button', { disabled: !on, onclick: () => run('kanade_next') }, 'Next output  (Ctrl+Alt+F11)')),
    el('h3', {}, 'Microphone'),
    el('div', { class: 'card' }, kv(k.microphone, k.muted == null ? 'not connected' : k.muted ? 'muted' : 'on')),
    el('div', { class: 'row' }, el('button', { disabled: !on || k.muted == null, onclick: () => run('kanade_mute') }, `${k.muted ? 'Unmute' : 'Mute'}  (Ctrl+Alt+M)`)),
    el('p', { class: 'hint' }, 'While on, the microphone stays the default recording device. Config: %LOCALAPPDATA%\\Kanade\\config.json'),
  ];
}

function windows() {
  const { displays, rules } = data.ichi;
  return [
    sectionSwitch('ichi', 'Ichi', 'Ichi'),
    el('h3', {}, 'Rules'),
    el('div', { class: 'card' }, rules.length ? rules.map((r) => kv(r.exe, `${r.display}${r.maximize ? ', maximized' : ''}`)) : kv('No rules', '')),
    el('h3', {}, 'Displays'),
    el('div', { class: 'card' }, displays.map((d) => kv(`${d.width} × ${d.height} at ${d.left}, ${d.top}${d.primary ? ' (primary)' : ''}`, d.selectors.join(', ') || '–'))),
    el('p', { class: 'hint' }, 'Rules: %LOCALAPPDATA%\\Ichi\\rules.json, read when Ichi is switched on.'),
  ];
}

function panel() {
  return [
    sectionSwitch('kumo', 'Kumo', 'Klaus'),
    el('div', { class: 'row' },
      el('button', { onclick: () => run('panel_toggle') }, 'Show panel'),
      el('button', { onclick: () => run('panel_restart') }, 'Restart Claude')),
    el('p', { class: 'hint' }, 'Ctrl+Alt+K (while on) shows or hides Claude Code at the top of the screen under the mouse. '
      + 'It runs %USERPROFILE%\\.claude\\launchers\\claude-home.cmd with CLAUDE_PANEL=1.'),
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
  return [
    sectionSwitch('saga', 'Saga', null),
    el('div', { class: 'row' },
      el('button', { onclick: () => run('saga_toggle') }, 'Open Saga  (Ctrl+Alt+F)'),
      el('button', { disabled: st.updating, onclick: () => run('saga_reindex') }, st.updating ? `Indexing ${st.done} of ${st.total}` : 'Update index')),
    el('div', { class: 'card' },
      kv('Indexed', last ? `${last.files.toLocaleString()} PDFs, ${last.pages.toLocaleString()} pages` : 'not yet'),
      last && kv('Last update', `${last.read} read in ${(last.ms / 1000).toFixed(1)} s`),
      last && kv('Skipped', `${last.encrypted} need a password, ${last.failed} unreadable, ${last.onlineOnly} online-only`),
      kv('OCR (Tesseract)', s.tesseract ? 'installed' : 'not installed: scanned pages stay unread'),
      kv('Search by meaning', st.embedding[1] ? `embedding ${st.embedding[0]} of ${st.embedding[1]} PDFs`
        : st.model === 'ready' ? `ready, ${st.chunks.toLocaleString()} passages` : st.model || 'model not downloaded yet'),
      st.error && kv('Problem', st.error)),
    el('h3', {}, 'Folder'),
    el('label', { for: 'root', class: 'stack' }, 'PDFs under this folder (empty: Dropbox)',
      field('root', s.settings.root, { type: 'text', placeholder: s.root, spellcheck: 'false' })),
    el('label', { for: 'never', class: 'stack' }, 'Never index (client data; one per line, %USERPROFILE% works)',
      field('never', never, { rows: 3, spellcheck: 'false' })),
    el('p', { class: 'hint' }, 'Files under these folders are never read, OCR\'d, embedded or shown, and never reach Claude. '
      + 'A folder added here leaves the index at the next update. Saga never follows links, so a mounted Cryptomator vault is not read.'),
    el('label', { for: 'exclude', class: 'stack' }, 'Exclude folders from Claude (one per line; their hits stay local)',
      field('exclude', excluded, { rows: 3, spellcheck: 'false' })),
    el('label', { for: 'local', class: 'stack' }, 'Local-only folders (searched too, never sent to Claude; one per line)',
      field('local', local, { rows: 2, spellcheck: 'false', placeholder: 'e.g. D:\\Company' })),
    el('p', { class: 'hint' }, 'Indexed beside the folder above, but no text, snippet or file name from them reaches Claude. '
      + 'A folder that is gone (a locked vault) leaves the index at the next update and is never searched meanwhile. '
      + 'The index keeps their text on this PC, so use them only on an encrypted disk.'),
    el('div', { class: 'row' }, el('button', { onclick: saveSettings }, 'Save folders')),
    el('h3', {}, 'Claude'),
    el('div', { class: 'card' }, kv('API key', s.hasKey ? `stored (Credential Manager: ${s.keyTarget})` : 'none: search works, without reasons and answers')),
    el('label', { for: 'key', class: 'stack' }, s.hasKey ? 'Replace the key' : 'Anthropic API key',
      field('key', '', { type: 'password', placeholder: 'sk-ant-…', autocomplete: 'off' })),
    el('div', { class: 'row' },
      el('button', { onclick: saveKey }, 'Save key'),
      el('button', { disabled: !s.hasKey, onclick: () => run('saga_key_forget') }, 'Forget key')),
    el('p', { class: 'hint' }, `Index: ${s.indexFile}. Only snippets of the best hits go to Claude, never whole files.`),
  ];
}

function mail() {
  const f = data.fumi;
  const s = f.settings;
  const st = f.status;
  const set = (change) => run('fumi_settings_set', { ...s, ...change });
  const sw = (key, label, on, off) => el('div', { class: 'switch' },
    el('div', {}, el('strong', {}, label), el('small', {}, s[key] ? on : off)),
    el('button', { class: `toggle${s[key] ? ' on' : ''}`, title: s[key] ? 'Switch off' : 'Switch on', onclick: () => set({ [key]: !s[key] }) }));
  const loadLogins = () => invoke('fumi_load_logins').then((msg) => { showError(''); draft.fumiNote = msg; refresh(); }, showError);
  const login = (name, user) => kv(name, user ? `stored: ${user}` : 'none');
  const box = (b) => {
    const moved = Object.entries(b.moved);
    const failedLogin = b.errors.some((e) => e.includes('login failed'));
    return el('div', { class: 'card' },
      el('div', { class: 'kv' }, el('strong', {}, b.name), el('span', {}, `${b.left.toLocaleString()} left in the inbox`)),
      moved.length ? moved.map(([folder, n]) => kv(`${b.sorted ? 'Moved' : 'Would move'} to ${folder}`, n.toLocaleString())) : kv(b.sorted ? 'Moved' : 'Would move', 'nothing'),
      b.forwards.map((x) => kv(`${x.date} ${x.from}`, `${x.state}: ${x.vendor}, ${x.parts.join(', ')}`, { title: x.subject })),
      b.errors.map((e) => kv('Problem', e)),
      failedLogin && el('div', { class: 'row' }, el('button', { onclick: loadLogins }, 'Reload logins from Vaultwarden')));
  };
  return [
    sectionSwitch('fumi', 'Fumi', 'sort_mail.py'),
    sw('sortMail', 'Move mail', 'On: inbox mail moves into the topic folders.', 'Off (dry run): Fumi only says what it would move.'),
    sw('forwardInvoices', 'Forward invoices to Xolo', 'On: new company invoices go to Xolo.', 'Off (dry run): Fumi only lists what it would send.'),
    el('div', { class: 'row' },
      el('button', { disabled: st.running, onclick: () => run('fumi_run') }, st.running ? 'Sorting…' : 'Sort now'),
      el('label', { for: 'fumiInterval' }, 'every',
        field('fumiInterval', String(s.intervalMinutes), { type: 'text', size: 3, onchange: (e) => set({ intervalMinutes: Number(e.target.value) || 10 }).then(() => delete draft.fumiInterval) }), 'min')),
    el('div', { class: 'card' },
      kv('Last run', st.running ? 'running now' : st.lastRun || 'not yet'),
      (f.rulesError || st.error) && kv('Problem', f.rulesError || st.error),
      st.report?.stopped && kv('Stopped', st.report.stopped)),
    (st.report?.mailboxes || []).map(box),
    el('h3', {}, 'Logins'),
    el('div', { class: 'card' }, login('Fastmail', f.logins.fastmail), login('iCloud', f.logins.icloud)),
    el('div', { class: 'row' },
      el('button', { onclick: loadLogins }, 'Load logins from Vaultwarden'),
      el('button', { disabled: !f.logins.fastmail && !f.logins.icloud, onclick: () => run('fumi_forget_logins') }, 'Forget logins')),
    draft.fumiNote && el('p', { class: 'hint' }, draft.fumiNote),
    el('p', { class: 'hint' }, `Vaultwarden items: ${f.vaultItems.filter(Boolean).join(', ') || 'none named'}. Needs an unlocked bw (BW_SESSION or %USERPROFILE%\.bw_session); `
      + `the logins then live in Credential Manager (${f.targets.join(', ')}).`),
    el('p', { class: 'hint' }, `Rules: ${f.rulesFile} (re-read at every run). Sent-log: ${f.sentLog}. No mail text goes to an AI.`),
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
    el('div', { class: 'row' },
      el('button', { disabled: !data.sections.hako, onclick: () => run('hako_toggle') }, 'Open Hako  (Ctrl+Alt+V)')),
    el('div', { class: 'card' },
      kv('Clips', `${h.clips.toLocaleString()} kept, ${h.pinned.toLocaleString()} pinned`)),
    el('div', { class: 'row' },
      el('button', { disabled: h.clips === h.pinned, onclick: () => run('hako_clear', { pinnedToo: false }) }, 'Clear history'),
      el('button', { disabled: !h.clips, onclick: () => run('hako_clear', { pinnedToo: true }) }, 'Clear, pinned too')),
    el('h3', {}, 'Keep'),
    el('div', { class: 'row' },
      el('label', { for: 'hakoItems' }, 'at most', field('hakoItems', String(s.maxItems), { type: 'text', size: 4 }), 'clips'),
      el('label', { for: 'hakoDays' }, 'for', field('hakoDays', String(s.maxDays), { type: 'text', size: 3 }), 'days')),
    el('label', { for: 'hakoApps', class: 'stack' }, 'Never keep clips from these apps (exe names, one per line)',
      field('hakoApps', apps, { rows: 4, spellcheck: 'false' })),
    el('div', { class: 'row' }, el('button', { onclick: save }, 'Save')),
    el('p', { class: 'hint' }, 'Never kept either: what an app marks as private for clipboard tools (password managers, '
      + 'password fields). Pinned clips stay beyond the caps until unpinned or deleted.'),
    el('p', { class: 'hint' }, `History: ${h.folder}, sealed with Windows DPAPI for your account. Nothing leaves this PC.`),
  ];
}

const VIEWS = {
  fan: () => [sectionSwitch('shizuka', 'Shizuka', 'Shizuka'), data.shizuka ? fanOn(data.shizuka) : fanOff()],
  audio,
  windows,
  panel,
  saga,
  mail,
  clips,
};

function render() {
  const anyOn = Object.values(data.sections).some(Boolean);
  const mode = document.getElementById('mode');
  const count = Object.values(data.sections);
  mode.textContent = anyOn ? `${count.filter(Boolean).length} of ${count.length} on` : 'Test mode: all off';
  mode.className = `pill${anyOn ? '' : ' test'}`;
  const [text, button] = data.update ?? [];
  const update = document.getElementById('update');
  update.hidden = !text;
  update.replaceChildren(...[text, button && el('button', { onclick: () => invoke('update_now').catch(showError) }, button)].filter(Boolean));
  if (data.settingsError) showError(data.settingsError);
  document.querySelectorAll('#tabs button').forEach((b) => b.classList.toggle('active', b.dataset.tab === tab));
  const focused = document.activeElement?.id;
  document.getElementById('view').replaceChildren(...[VIEWS[tab]()].flat(Infinity));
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

document.querySelectorAll('#tabs button').forEach((b) => b.addEventListener('click', () => { tab = b.dataset.tab; render(); }));
document.getElementById('quit').addEventListener('click', () => invoke('quit'));
document.addEventListener('keydown', (e) => e.key === 'Escape' && window.blur());
window.addEventListener('focus', refresh);
setInterval(() => document.hasFocus() && refresh(), 2000);
refresh();
