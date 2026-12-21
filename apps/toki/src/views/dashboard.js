// Dashboard: one month per customer and project, with amounts, budgets and unbilled hours.

import { icon } from '../icons.js';
import { h, hours, euros, thisMonth, addMonths } from '../ui.js';

let month = thisMonth();

function budget(b) {
  if (!b) return h('span', { class: 'faint' }, 'No budget');
  return h('div', { class: `budget is-${b.state}`, title: `${hours(b.usedQuarters)} of ${hours(b.budgetQuarters)} h booked in total` },
    h('div', { class: 'bar' }, h('div', { class: 'fill', style: `width:${Math.min(b.percent, 100)}%` })),
    h('span', {}, `${b.percent} % of ${hours(b.budgetQuarters)} h`));
}

const unbilled = (q) => (q ? h('span', { class: 'warn-text' }, `${hours(q)} h`) : h('span', { class: 'faint' }, '–'));

async function render(root, ctx) {
  const data = await ctx.api.month(month);
  const go = (m) => { month = m; render(root, ctx); };
  const head = h('div', { class: 'view-head' },
    h('button', { class: 'icon-btn', title: 'Previous month', html: icon('left'), onclick: () => go(addMonths(month, -1)) }),
    h('h2', {}, data.label),
    h('button', { class: 'icon-btn', title: 'Next month', html: icon('right'), onclick: () => go(addMonths(month, 1)) }),
    month !== thisMonth() ? h('button', { class: 'btn', onclick: () => go(thisMonth()) }, 'This month') : null);
  const stat = (label, value, cls = '') => h('div', { class: `stat ${cls}` }, h('span', {}, label), h('strong', {}, value));
  const stats = h('div', { class: 'stats' },
    stat('Hours', `${hours(data.totals.quarters)} h`),
    stat('Amount', euros(data.totals.amountCents)),
    stat('Unbilled', `${hours(data.totals.unbilledQuarters)} h`, data.totals.unbilledQuarters ? 'is-warn' : ''));
  const customers = data.customers.map((c) => h('section', { class: 'card customer' },
    h('div', { class: 'card-head' }, h('h3', {}, c.name), h('span', { class: 'muted' }, `${hours(c.totals.quarters)} h · ${euros(c.totals.amountCents)}`)),
    h('table', { class: 'grid' },
      h('thead', {}, h('tr', {}, h('th', {}, 'Project'), h('th', { class: 'num' }, 'Hours'), h('th', { class: 'num' }, 'Amount'), h('th', {}, 'Budget'), h('th', { class: 'num' }, 'Unbilled'))),
      h('tbody', {}, c.projects.map((p) => h('tr', {},
        h('td', { class: 'project' }, p.name), h('td', { class: 'num' }, hours(p.totals.quarters)), h('td', { class: 'num' }, euros(p.totals.amountCents)),
        h('td', { class: 'budget-cell' }, budget(p.budget)), h('td', { class: 'num' }, unbilled(p.totals.unbilledQuarters))))))));
  const empty = h('div', { class: 'empty' }, h('p', {}, 'No projects yet.'), h('button', { class: 'btn primary', onclick: () => ctx.show('settings') }, 'Open Settings'));
  root.replaceChildren(head, stats, ...(customers.length ? customers : [empty]),
    data.totals.unbilledQuarters ? h('p', { class: 'hint' }, 'Unbilled hours have no rate on their date: set one for the customer or project in Settings.') : null);
}

export const dashboard = { title: 'Dashboard', icon: 'dashboard', key: '3', render };
