// Week: the grid of one ISO week. Every cell is that day's hours of one project and task.

import { icon } from '../icons.js';
import { t, locale } from '../i18n.js';
import { h, hours, today, attempt, projectSelect, autocomplete, newListId, parseDate, addDays } from '../ui.js';

/** Monday of the week that holds `d`: the key of the shown week. */
const mondayOf = (d) => addDays(d, -((parseDate(d).getDay() + 6) % 7));
let date = mondayOf(today());
/** Rows the user added, per week label, until they get hours. */
const added = new Map();

const dayLabel = (d) => parseDate(d).toLocaleDateString(locale('en-GB'), { weekday: 'short', day: 'numeric' });
const weekLabel = (label) => {
  const [year, number] = label.split('-W');
  return t('{year} · Week {week}', { year, week: number });
};
const range = (days) => {
  const [first, last] = [parseDate(days[0]), parseDate(days[6])];
  const end = last.toLocaleDateString(locale('en-GB'), { day: 'numeric', month: 'long', year: 'numeric' });
  if (first.getMonth() === last.getMonth()) return t('{day} – {end}', { day: first.getDate(), end });
  return `${first.toLocaleDateString(locale('en-GB'), { day: 'numeric', month: 'long' })} – ${end}`;
};

async function render(root, ctx) {
  const extra = added.get(date) ?? [];
  const data = await ctx.api.week(date, extra);
  const again = () => render(root, ctx);
  const go = (d) => { date = mondayOf(d); again(); };
  const now = today();
  const head = h('div', { class: 'view-head' },
    h('button', { class: 'icon-btn', title: t('Previous week'), html: icon('left'), onclick: () => go(data.previous) }),
    h('h2', { class: 'week-label' }, weekLabel(data.label)),
    h('button', { class: 'icon-btn', title: t('Next week'), html: icon('right'), onclick: () => go(data.next) }),
    data.days.includes(now) ? null : h('button', { class: 'btn', onclick: () => go(now) }, t('This week')),
    h('span', { class: 'muted' }, range(data.days)),
    h('div', { class: 'total' }, h('span', {}, t('Week total')), h('strong', {}, `${hours(data.quarters)} h`)));

  const cell = (r, i) => h('td', { class: data.days[i] === now ? 'is-today' : '' }, h('input', {
    class: 'cell',
    value: r.cells[i] ? hours(r.cells[i]) : '',
    'aria-label': `${r.project} ${r.task} ${data.days[i]}`,
    onkeydown: (e) => e.key === 'Enter' && e.target.blur(),
    onchange: async (e) => {
      await attempt(() => ctx.api.setEntry({ date: data.days[i], projectId: r.projectId, task: r.task }, e.target.value));
      again();
    },
  }));
  const rows = data.rows.map((r) => h('tr', {},
    h('td', { class: 'project' }, r.project), h('td', { class: 'task', title: r.task }, r.task),
    r.cells.map((_, i) => cell(r, i)), h('td', { class: 'num strong' }, hours(r.quarters))));

  const list = h('datalist', { id: newListId() });
  const project = projectSelect(ctx.overview, { placeholder: t('Project…'), 'aria-label': t('Project of the new row') });
  const task = h('input', { placeholder: t('Task of the new row'), list: list.id, 'aria-label': t('Task of the new row'), spellcheck: false });
  autocomplete(ctx.api, task, list, () => Number(project.value));
  const addRow = () => {
    if (!project.value || !task.value.trim()) return;
    added.set(date, [...extra, [Number(project.value), task.value.trim()]]);
    again();
  };
  task.addEventListener('keydown', (e) => e.key === 'Enter' && addRow());

  const table = h('table', { class: 'grid week-grid' },
    h('thead', {}, h('tr', {}, h('th', {}, t('Project')), h('th', {}, t('Task')),
      data.days.map((d) => h('th', { class: `num ${d === now ? 'is-today' : ''}` }, dayLabel(d))), h('th', { class: 'num' }, t('Total')))),
    h('tbody', {}, rows.length ? rows : h('tr', {}, h('td', { colspan: 10, class: 'muted empty-row' }, t('No hours this week yet. Add a row below.')))),
    h('tfoot', {},
      h('tr', { class: 'add-row' }, h('td', {}, project), h('td', { colspan: 8 }, h('div', { class: 'inline' }, task, list,
        h('button', { class: 'btn', onclick: addRow, html: `${icon('plus')}<span>${t('Add row')}</span>` }))), h('td', {})),
      h('tr', { class: 'totals' }, h('td', {}, t('Total')), h('td', {}),
        data.dayQuarters.map((q, i) => h('td', { class: `num ${data.days[i] === now ? 'is-today' : ''}` }, hours(q))), h('td', { class: 'num strong' }, hours(data.quarters)))));
  root.replaceChildren(head, h('div', { class: 'card' }, table), h('p', { class: 'hint' }, t('Type hours into a cell and press Enter; clear a cell to remove that day’s entry.')));
}

export const week = { title: t('Week'), icon: 'week', key: '2', render };
