// Day: one date's entries, editable in place, with an add row and the day total.

import { icon } from '../icons.js';
import { t, locale } from '../i18n.js';
import { h, hours, today, addDays, attempt, projectSelect, autocomplete, newListId } from '../ui.js';

let date = today();

/** One row: project, task (with suggestions) and hours. `entry` is null for the add row. */
function row(ctx, entry, submit) {
  const list = h('datalist', { id: newListId() });
  const project = projectSelect(ctx.overview, {
    selected: entry?.projectId ?? null,
    include: (p) => p.id === entry?.projectId,
    placeholder: entry ? null : t('Project…'),
    'aria-label': t('Project'),
  });
  const task = h('input', { value: entry?.task ?? '', placeholder: t('Task, e.g. ABC-12 Login page'), list: list.id, 'aria-label': t('Task'), spellcheck: false });
  const time = h('input', { class: 'hours-input', value: entry ? hours(entry.quarters) : '', placeholder: '1:30', 'aria-label': t('Hours') });
  autocomplete(ctx.api, task, list, () => Number(project.value));
  const values = () => ({ key: { date, projectId: Number(project.value), task: task.value }, hours: time.value });
  const keys = (e) => e.key === 'Enter' && (e.preventDefault(), submit(values()));
  for (const el of [task, time]) el.addEventListener('keydown', keys);
  if (entry) for (const el of [project, task, time]) el.addEventListener('change', () => submit(values()));
  const action = entry
    ? h('button', { class: 'icon-btn sm', title: t('Remove'), html: icon('x'), onclick: () => submit({ ...values(), hours: '' }) })
    : h('button', { class: 'icon-btn sm accent', title: t('Add (Enter)'), html: icon('plus'), onclick: () => submit(values()) });
  return { el: h('tr', { class: entry ? '' : 'add-row' }, h('td', {}, project), h('td', {}, task, list), h('td', {}, time), h('td', {}, action)), focus: () => (entry ? task : project).focus() };
}

async function render(root, ctx) {
  const data = await ctx.api.day(date);
  const again = () => render(root, ctx);
  const go = (d) => { date = d; again(); };
  const picker = h('input', { type: 'date', value: date, onchange: (e) => e.target.value && go(e.target.value), 'aria-label': t('Date') });
  const label = new Date(`${date}T12:00`).toLocaleDateString(locale('en-GB'), { weekday: 'long', day: 'numeric', month: 'long', year: 'numeric' });
  const head = h('div', { class: 'view-head' },
    h('button', { class: 'icon-btn', title: t('Previous day'), html: icon('left'), onclick: () => go(addDays(date, -1)) }),
    picker,
    h('button', { class: 'icon-btn', title: t('Next day'), html: icon('right'), onclick: () => go(addDays(date, 1)) }),
    date !== today() ? h('button', { class: 'btn', onclick: () => go(today()) }, t('Today')) : null,
    h('h2', {}, label),
    h('div', { class: 'total' }, h('span', {}, t('Day total')), h('strong', {}, `${hours(data.quarters)} h`)));
  if (!ctx.overview.projects.some((p) => !p.archived)) {
    root.replaceChildren(head, h('div', { class: 'empty' }, h('p', {}, t('Add a customer and a project first.')), h('button', { class: 'btn primary', onclick: () => ctx.show('settings') }, t('Open Settings'))));
    return;
  }
  const save = (replacing) => async ({ key, hours: typed }) => {
    if (!key.projectId) return;
    if ((await attempt(() => ctx.api.setEntry(key, typed, replacing))) !== undefined || replacing) again();
  };
  const rows = data.entries.map((e) => row(ctx, e, save({ date, projectId: e.projectId, task: e.task })).el);
  const add = row(ctx, null, async (v) => {
    if (!v.key.projectId || !v.key.task.trim()) return;
    if ((await attempt(() => ctx.api.setEntry(v.key, v.hours))) !== undefined) await render(root, ctx).then(() => root.querySelector('.add-row input')?.focus());
  });
  const table = h('table', { class: 'grid day-grid' },
    h('thead', {}, h('tr', {}, h('th', {}, t('Project')), h('th', {}, t('Task')), h('th', { class: 'num' }, t('Hours')), h('th', {}))),
    h('tbody', {}, rows, add.el));
  root.replaceChildren(head, h('div', { class: 'card' }, table), h('p', { class: 'hint' }, t('Hours as 1:30, 1.5, 90m or 2, in quarter hours. Clear the hours to remove an entry.')));
  if (!data.entries.length) add.focus();
}

export const day = { title: t('Day'), icon: 'day', key: '1', render };
