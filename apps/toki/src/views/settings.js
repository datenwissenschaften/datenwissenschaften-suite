// Settings: where the data file is, the company that submits reports, customers and projects.

import { icon } from '../icons.js';
import { h, attempt, toast, decimal, parseDate } from '../ui.js';
import { t, locale } from '../i18n.js';

let editing = null; // { kind: 'customer' | 'project', value }

/** Deletes a saved item after a second click; the core refuses anything with booked hours. */
const deleteButton = (item, remove, done) => item.id == null ? null : h('button', {
  class: 'btn danger',
  onclick: async (e) => {
    const btn = e.currentTarget;
    if (!btn.dataset.armed) { btn.dataset.armed = '1'; btn.textContent = t('Click again to delete'); return; }
    if ((await attempt(() => remove(item.id))) !== undefined) done(t('Deleted {name}', { name: item.name }));
  },
  onblur: (e) => { delete e.currentTarget.dataset.armed; e.currentTarget.textContent = t('Delete'); },
}, t('Delete'));

/** YYYY-MM-DD in English (Swedish writes it that way), 31.12.2026 in German. */
const shortDate = (text) => parseDate(text).toLocaleDateString(locale('sv-SE'), { day: '2-digit', month: '2-digit', year: 'numeric' });
const field = (label, input, hint) => [h('label', {}, label, input), hint ? h('p', { class: 'hint inline-hint' }, hint) : null];
const text = (value, props = {}) => h('input', { value: value ?? '', spellcheck: false, ...props });
const area = (value) => h('textarea', { rows: 3, spellcheck: false }, value ?? '');
const pathField = (value, pick) => {
  const input = text(value, { placeholder: t('None') });
  const choose = h('button', { class: 'btn', onclick: async () => { const p = await pick(); if (p) input.value = p; } }, t('Choose…'));
  return { input, el: h('div', { class: 'inline' }, input, choose, h('button', { class: 'icon-btn sm', title: t('Clear'), html: icon('x'), onclick: () => (input.value = '') })) };
};

/** An editable rate history: rows of "valid from" and euros per hour. */
function rateEditor(rates) {
  const body = h('tbody');
  const add = (r = { validFrom: '', euros: '' }) => {
    const tr = h('tr', {},
      h('td', {}, h('input', { type: 'date', value: r.validFrom, 'aria-label': t('Valid from') })),
      h('td', {}, h('input', { class: 'hours-input', value: decimal(r.euros), placeholder: decimal('95.00'), 'aria-label': t('Euros per hour') })),
      h('td', {}, h('button', { class: 'icon-btn sm', title: t('Remove rate'), html: icon('x'), onclick: () => tr.remove() })));
    body.append(tr);
  };
  rates.forEach(add);
  const el = h('div', { class: 'rates' },
    h('table', { class: 'grid compact' }, h('thead', {}, h('tr', {}, h('th', {}, t('Valid from')), h('th', {}, t('€ per hour')), h('th', {}))), body),
    h('button', { class: 'btn', onclick: () => add(), html: `${icon('plus')}<span>${t('Add rate')}</span>` }));
  const value = () => [...body.rows].map((tr) => ({ validFrom: tr.cells[0].firstChild.value, euros: tr.cells[1].firstChild.value }));
  return { el, value };
}

function customerForm(ctx, c, done) {
  const name = text(c.name), short = text(c.shortName), address = area(c.address);
  const folder = pathField(c.reportFolder, ctx.api.pickFolder), rates = rateEditor(c.rates);
  const save = async () => {
    const customer = { ...c, name: name.value, shortName: short.value, address: address.value, reportFolder: folder.input.value, rates: rates.value() };
    if ((await attempt(() => ctx.api.saveCustomer(customer))) !== undefined) done(t('Saved {name}', { name: customer.name }));
  };
  return h('div', { class: 'form editor' },
    field(t('Name'), name), field(t('Short name'), short, t('Reports say “Approved by <short name>”.')), field(t('Address'), address),
    field(t('Report folder'), folder.el, t('Empty means Documents.')), h('label', {}, t('Default hourly rates')), rates.el,
    h('div', { class: 'actions' }, h('button', { class: 'btn primary', onclick: save }, t('Save customer')), h('button', { class: 'btn', onclick: () => done() }, t('Cancel')),
      deleteButton(c, ctx.api.deleteCustomer, done)));
}

function projectForm(ctx, p, done) {
  const customer = h('select', {}, ctx.overview.customers.map((c) => h('option', { value: String(c.id), selected: c.id === p.customerId }, c.name)));
  const name = text(p.name, { placeholder: 'PRJ-2026-01' }), po = text(p.purchaseOrder), budget = text(decimal(p.budget), { placeholder: t('No budget') });
  const archived = h('input', { type: 'checkbox', checked: p.archived });
  const rates = rateEditor(p.rates);
  const save = async () => {
    const project = { ...p, customerId: Number(customer.value), name: name.value, purchaseOrder: po.value, budget: budget.value, archived: archived.checked, rates: rates.value() };
    if ((await attempt(() => ctx.api.saveProject(project))) !== undefined) done(t('Saved {name}', { name: project.name }));
  };
  return h('div', { class: 'form editor' },
    field(t('Customer'), customer), field(t('Name'), name), field(t('Purchase order'), po, t('Empty means none.')), field(t('Hour budget'), budget, t('Warns from 80 %, over from 100 %.')),
    h('label', { class: 'check' }, archived, t('Archived: no longer offered for new hours')),
    h('label', {}, t('Rates that override the customer’s')), rates.el,
    h('div', { class: 'actions' }, h('button', { class: 'btn primary', onclick: save }, t('Save project')), h('button', { class: 'btn', onclick: () => done() }, t('Cancel')),
      deleteButton(p, ctx.api.deleteProject, done)));
}

function dataCard(ctx, rerender) {
  const o = ctx.overview;
  const act = (call) => async () => { const path = await attempt(call); if (path) { toast(t('Using {path}', { path })); rerender(); } };
  return h('section', { class: 'card form' }, h('h3', {}, t('Data file')),
    h('code', { class: 'path' }, o.dataFile),
    o.dataError ? h('p', { class: 'error-text', html: `${icon('alert')}<span></span>` }) : null,
    h('p', { class: 'hint' }, t('All hours, customers and projects live in this one file. A file in a sync folder (Dropbox) works: Toki never keeps a second journal file next to it.')),
    h('div', { class: 'actions' },
      h('button', { class: 'btn', onclick: act(ctx.api.moveDataFile), disabled: Boolean(o.dataError) }, t('Move data to…')),
      h('button', { class: 'btn', onclick: act(ctx.api.openDataFile) }, t('Open another data file…'))));
}

function companyCard(ctx) {
  const c = ctx.overview.company;
  const name = text(c.name), address = area(c.address), submitted = text(c.submittedBy, { placeholder: c.name || t('Your name, company') });
  const logo = pathField(c.logoPath, ctx.api.pickImage), signature = pathField(c.signaturePath, ctx.api.pickImage);
  const save = async () => {
    const company = { name: name.value, address: address.value, logoPath: logo.input.value, signaturePath: signature.input.value, submittedBy: submitted.value };
    if ((await attempt(() => ctx.api.setCompany(company))) !== undefined) { await ctx.reload(); toast(t('Saved the company')); }
  };
  return h('section', { class: 'card form' }, h('h3', {}, t('Your company')),
    field(t('Name'), name), field(t('Address'), address), field(t('Submitted by'), submitted, t('Empty means the company name.')),
    field(t('Logo'), logo.el, t('PNG or JPEG, centred in the report footer.')), field(t('Signature'), signature.el, t('PNG or JPEG, above the “Submitted by” line.')),
    h('div', { class: 'actions' }, h('button', { class: 'btn primary', onclick: save }, t('Save company'))));
}

function listCard(ctx, kind, rerender) {
  const o = ctx.overview;
  const items = kind === 'customer' ? o.customers : o.projects;
  const blank = kind === 'customer'
    ? { id: null, name: '', shortName: '', address: '', reportFolder: '', rates: [] }
    : { id: null, customerId: o.customers[0]?.id, name: '', purchaseOrder: '', budget: '', archived: false, rates: [] };
  const edit = (value) => { editing = { kind, value }; rerender(); };
  const done = async (message) => { editing = null; await ctx.reload(); if (message) toast(message); rerender(); };
  const describe = (x) => kind === 'customer'
    ? `${x.shortName}${x.rates.length ? t(' · €{rate}/h from {date}', { rate: decimal(x.rates.at(-1).euros), date: shortDate(x.rates.at(-1).validFrom) }) : t(' · no rate')}`
    : [o.customers.find((c) => c.id === x.customerId)?.name, x.purchaseOrder && t('PO {number}', { number: x.purchaseOrder }), x.budget && t('{hours} h budget', { hours: decimal(x.budget) }), x.archived && t('archived')].filter(Boolean).join(' · ');
  const rows = items.map((x) => editing?.kind === kind && editing.value.id === x.id
    ? (kind === 'customer' ? customerForm : projectForm)(ctx, x, done)
    : h('button', { class: `list-row ${x.archived ? 'is-dim' : ''}`, onclick: () => edit(x) }, h('strong', {}, x.name), h('span', { class: 'muted' }, describe(x))));
  const adding = editing?.kind === kind && editing.value.id == null;
  const canAdd = kind === 'customer' || o.customers.length;
  return h('section', { class: 'card' },
    h('div', { class: 'card-head' }, h('h3', {}, kind === 'customer' ? t('Customers') : t('Projects')),
      canAdd ? h('button', { class: 'btn', onclick: () => edit(blank), html: `${icon('plus')}<span>${kind === 'customer' ? t('Add customer') : t('Add project')}</span>` }) : h('span', { class: 'muted' }, t('Add a customer first'))),
    adding ? (kind === 'customer' ? customerForm : projectForm)(ctx, blank, done) : null,
    rows.length ? h('div', { class: 'list' }, rows) : adding ? null : h('p', { class: 'hint pad' }, kind === 'customer' ? t('No customers yet.') : t('No projects yet.')));
}

async function render(root, ctx) {
  const rerender = async () => { await ctx.reload(); render(root, ctx); };
  const o = ctx.overview;
  const cards = [dataCard(ctx, rerender)];
  if (!o.dataError) cards.push(companyCard(ctx), listCard(ctx, 'customer', () => render(root, ctx)), listCard(ctx, 'project', () => render(root, ctx)));
  root.replaceChildren(h('div', { class: 'settings' }, cards));
  const error = root.querySelector('.error-text span');
  if (error) error.textContent = o.dataError;
}

export const settings = { title: t('Settings'), icon: 'settings', key: '5', render };
