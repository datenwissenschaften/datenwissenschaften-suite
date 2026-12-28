// Settings: kept on this PC, never in the evidence folder.

import { api } from '../bridge.js';
import { h, attempt, card, toast } from '../ui.js';

function path(value, pick) {
  const input = h('input', { type: 'text', value: value ?? '', spellcheck: 'false' });
  const choose = async () => { const picked = await attempt(pick); if (picked) input.value = picked; };
  return { input, el: h('div', { class: 'inline' }, input, h('button', { class: 'btn', onclick: choose }, 'Choose…')) };
}

const field = (label, control, hint) => h('div', { class: 'field' }, h('label', {}, label, control), hint ? h('p', { class: 'hint' }, hint) : null);

function render({ data, reload, show }) {
  const s = data.settings;
  const folder = path(s.folder, api.pickFolder), pdf = path(s.handbook, api.pickPdf), sources = path(s.handbookSources, api.pickFolder);
  const error = h('input', { type: 'text', value: s.handbookError ?? '', spellcheck: 'false' });
  const scope = h('textarea', { rows: '8', spellcheck: 'false' });
  scope.value = s.inScope.join('\n');
  const hours = Object.entries(data.expected).map(([key, value]) => [key, value, h('input', { type: 'number', min: '0', max: '8784', step: '1', value: String(value), 'aria-label': `${key}, hours` })]);
  const save = async () => {
    // Only what differs from before is stored on top of what the file already holds.
    const changed = hours.filter(([, before, input]) => input.valueAsNumber !== before).map(([key, , input]) => [key, input.valueAsNumber]);
    if (changed.some(([, n]) => !Number.isInteger(n))) return toast('Hours are whole numbers', 'error');
    const settings = {
      folder: folder.input.value.trim() || null,
      handbook: pdf.input.value.trim() || null,
      handbookSources: sources.input.value.trim() || null,
      handbookError: error.value.trim() || null,
      inScope: scope.value.split('\n'),
      expectedHours: { ...s.expectedHours, ...Object.fromEntries(changed) },
    };
    const done = await attempt(async () => { await api.setSettings(settings); return true; });
    if (!done) return;
    toast('Saved');
    await reload();
    show('settings');
  };
  return h('div', { class: 'settings' },
    data.problem ? h('p', { class: 'error-text' }, data.problem) : null,
    card('Folders', h('div', { class: 'form' },
      field('Evidence folder', folder.el, 'Holds evidence and status. Yagura only reads it.'),
      field('ISMS handbook (PDF)', pdf.el),
      field('Handbook sources', sources.el, 'The folder with the Markdown files. Yagura says when one is newer than the PDF. The folder that holds the PDF and _build folders don\'t count.'),
      field('Build error note', error, 'A text file the build leaves when it fails. Yagura shows it while it exists.'))),
    card('Certification scope', h('div', { class: 'form' }, field('Names in scope, one per line', scope, 'Hosts, agents, monitors, tools, domains, container images (without tag) and evidence categories.'))),
    card('Expected interval', h('div', { class: 'form' },
      h('p', { class: 'hint' }, 'Hours between two runs. Evidence is late after twice that. 0 means not expected.'),
      h('div', { class: 'hours' }, hours.map(([key, , input]) => h('label', {}, h('span', {}, key), input))))),
    h('div', { class: 'actions' }, h('button', { class: 'btn primary', onclick: save }, 'Save settings')));
}

export const settings = { title: 'Settings', render };
