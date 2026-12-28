// Reports: the performance report of one project and month, saved as PDF and opened.

import { h, attempt, thisMonth, addMonths, toast } from '../ui.js';
import { projectSelect } from '../ui.js';
import { t } from '../i18n.js';

let choice = { projectId: null, month: addMonths(thisMonth(), -1) };

async function render(root, ctx) {
  const project = projectSelect(ctx.overview, { selected: choice.projectId, include: () => true, placeholder: t('Choose a project…'), id: 'report-project' });
  const month = h('input', { type: 'month', value: choice.month, id: 'report-month' });
  const result = h('div', { class: 'report-result' });
  const make = h('button', { class: 'btn primary' }, t('Generate PDF'));
  make.addEventListener('click', async () => {
    choice = { projectId: Number(project.value) || null, month: month.value };
    if (!choice.projectId || !choice.month) return toast(t('Choose a project and a month first'), 'error');
    make.disabled = true;
    make.textContent = t('Generating…');
    const path = await attempt(() => ctx.api.makeReport(choice.projectId, choice.month));
    make.disabled = false;
    make.textContent = t('Generate PDF');
    if (path) result.replaceChildren(h('p', {}, t('Saved and opened:')), h('code', { class: 'path' }, path));
  });
  const chosen = () => ctx.overview.projects.find((p) => p.id === Number(project.value));
  const folder = h('p', { class: 'hint' });
  const where = () => {
    const customer = ctx.overview.customers.find((c) => c.id === chosen()?.customerId);
    folder.textContent = customer ? t('Saved to {folder}', { folder: customer.reportFolder || t('Documents (no report folder set for this customer)') }) : '';
  };
  project.addEventListener('change', where);
  where();
  root.replaceChildren(h('div', { class: 'card form narrow' },
    h('label', { for: 'report-project' }, t('Project')), project,
    h('label', { for: 'report-month' }, t('Month')), month,
    h('div', { class: 'actions' }, make), folder, result),
  h('p', { class: 'hint' }, t('The report lists the month’s hours per task for the customer to approve, in English, in the layout of the old Timesheets report.')));
}

export const reports = { title: t('Reports'), icon: 'report', key: '4', render };
