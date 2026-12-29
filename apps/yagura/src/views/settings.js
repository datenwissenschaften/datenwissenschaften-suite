// Settings: kept on this PC, never in the evidence folder.

import { api } from '../bridge.js';
import { t } from '../i18n.js';
import { h, attempt, card, toast } from '../ui.js';

function path(value, pick) {
  const input = h('input', { type: 'text', value: value ?? '', spellcheck: 'false' });
  const choose = async () => { const picked = await attempt(pick); if (picked) input.value = picked; };
  return { input, el: h('div', { class: 'inline' }, input, h('button', { class: 'btn', onclick: choose }, t('Choose…'))) };
}

const field = (label, control, hint) => h('div', { class: 'field' }, h('label', {}, label, control), hint ? h('p', { class: 'hint' }, hint) : null);

function render({ data, reload, show }) {
  const s = data.settings;
  const folder = path(s.folder, api.pickFolder), pdf = path(s.handbook, api.pickPdf), sources = path(s.handbookSources, api.pickFolder);
  const error = h('input', { type: 'text', value: s.handbookError ?? '', spellcheck: 'false' });
  const scope = h('textarea', { rows: '8', spellcheck: 'false' });
  scope.value = s.inScope.join('\n');
  const company = h('textarea', { rows: '6', spellcheck: 'false' });
  company.value = s.company.join('\n');
  const links = h('textarea', { rows: '4', spellcheck: 'false' });
  links.value = Object.entries(s.links).map(([name, place]) => `${name}=${place}`).join('\n');
  const hours = Object.entries(data.expected).map(([key, value]) => [key, value, h('input', { type: 'number', min: '0', max: '8784', step: '1', value: String(value), 'aria-label': t('{category}, hours', { category: key }) })]);
  const save = async () => {
    // Only what differs from before is stored on top of what the file already holds.
    const changed = hours.filter(([, before, input]) => input.valueAsNumber !== before).map(([key, , input]) => [key, input.valueAsNumber]);
    if (changed.some(([, n]) => !Number.isInteger(n))) return toast(t('Hours are whole numbers'), 'error');
    const settings = {
      folder: folder.input.value.trim() || null,
      handbook: pdf.input.value.trim() || null,
      handbookSources: sources.input.value.trim() || null,
      handbookError: error.value.trim() || null,
      inScope: scope.value.split('\n'),
      company: company.value.split('\n'),
      links: Object.fromEntries(links.value.split('\n').map((l) => l.split(/=(.*)/s).map((x) => x.trim())).filter(([name, place]) => name && place)),
      expectedHours: { ...s.expectedHours, ...Object.fromEntries(changed) },
    };
    const done = await attempt(async () => { await api.setSettings(settings); return true; });
    if (!done) return;
    toast(t('Saved'));
    await reload();
    show('settings');
  };
  return h('div', { class: 'settings' },
    data.problem ? h('p', { class: 'error-text' }, data.problem) : null,
    card(t('Folders'), h('div', { class: 'form' },
      field(t('Evidence folder'), folder.el, t('Holds evidence and status. Yagura only reads it.')),
      field(t('ISMS handbook (PDF)'), pdf.el),
      field(t('Handbook sources'), sources.el, t('The folder with the Markdown files. Yagura says when one is newer than the PDF. The folder that holds the PDF and _build folders don\'t count.')),
      field(t('Build error note'), error, t('A text file the build leaves when it fails. Yagura shows it while it exists.')))),
    card(t('Company'), h('div', { class: 'form' }, field(t('The company\'s own names, one per line'), company, t('Hosts, domains (*.example.com for all subdomains), container images and backups. Yagura shows only these. Empty shows everything. address=name gives an address a name.')))),
    card(t('Certification scope'), h('div', { class: 'form' }, field(t('Names in scope, one per line'), scope, t('Hosts, agents, monitors, tools, domains, container images (without tag) and evidence categories.')))),
    card(t('Evidence links'), h('div', { class: 'form' }, field(t('Where the evidence is, one per line'), links, t('Name of the deadline=folder or https address, such as Internal audit=C:\\ISMS\\Audits. Without a line, the evidence file is shown.')))),
    card(t('Expected interval'), h('div', { class: 'form' },
      h('p', { class: 'hint' }, t('Hours between two runs. Evidence is late after twice that. 0 means not expected.')),
      h('div', { class: 'hours' }, hours.map(([key, , input]) => h('label', {}, h('span', { title: key }, data.labels[key] ?? key), input))))),
    h('div', { class: 'actions' }, h('button', { class: 'btn primary', onclick: save }, t('Save settings'))));
}

export const settings = { title: t('Settings'), render };
