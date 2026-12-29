// Servers: one sentence per topic, the figures on request.

import { t } from '../i18n.js';
import { age, badge, card, details, link, number, percent, sentence, table } from '../ui.js';

const active = (v) => badge(v, ['active'], ['inactive', 'failed']);
const uptime = (s) => (s == null ? '–' : s < 172800 ? `${Math.round(s / 3600)} h` : t('{count} days', { count: Math.round(s / 86400) }));
const offline = (r) => !['up', 'paused', 'maintenance'].includes(r.status);
const names = (rows, name) => rows.map(name).join(', ');

/** A topic with nothing in it is left out. `bad` rows are named, the others only counted. */
function topic(key, title, rows, { name = (r) => r.name, bad, good, problem }, columns) {
  if (!rows.length) return null;
  const wrong = rows.filter(bad);
  const stale = rows.some((r) => r.stale);
  return card(title,
    wrong.length ? sentence(`${problem}: ${names(wrong, name)}.`, true) : sentence(good(rows.length)),
    stale ? sentence(t('The evidence is not current.'), true) : null,
    details(key, t('Show details'), table(columns, rows)));
}

function render({ data }) {
  const s = data.view.all;
  const cards = [
    topic('hosts', t('Servers'), s.hosts, { bad: (r) => !['up', 'paused'].includes(r.status), good: (count) => t('Online: {count} of {count}.', { count }), problem: t('Not reachable') }, [
      [t('Server'), (r) => r.name], [t('State'), (r) => badge(r.status, ['up'], ['down'])], [t('Processor'), (r) => percent(r.cpu), 'num'], [t('Memory'), (r) => percent(r.memory), 'num'],
      [t('Disk'), (r) => percent(r.disk), 'num'], [t('Up for'), (r) => uptime(r.uptime_seconds)]]),
    topic('mamori', t('Protection and updates'), s.mamori, { name: (r) => r.host, bad: (r) => r.security_updates || r.reboot_required || [r.ufw, r.fail2ban, r.crowdsec].some((v) => v !== 'active'), good: () => t('All protection services are active and there are no open security updates.'), problem: t('Needs a look') }, [
      [t('Server'), (r) => r.host], [t('Security updates'), (r) => number(r.security_updates), 'num'], [t('Reboot'), (r) => (r.reboot_required ? badge('needed', []) : t('no'))],
      ['Firewall', (r) => active(r.ufw)], ['fail2ban', (r) => active(r.fail2ban)], ['CrowdSec', (r) => active(r.crowdsec)]]),
    topic('addresses', t('Availability'), s.addresses, { bad: offline, good: (count) => t('All {count} monitored addresses are reachable.', { count }), problem: t('Not reachable') }, [
      [t('Address'), (r) => r.name], [t('State'), (r) => badge(r.status, ['up'], ['down'])], [t('24 hours'), (r) => percent(r.day_percent, 2), 'num'], [t('30 days'), (r) => percent(r.month_percent, 2), 'num']]),
    // Backups and disks report in themselves, so a share of the time says nothing about them.
    topic('checks', t('Backups and disks'), s.checks, { bad: offline, good: (count) => t('All {count} checks report no problem.', { count }), problem: t('Needs a look') }, [
      [t('Check'), (r) => r.name], [t('State'), (r) => badge(r.status, ['up'], ['down'])]]),
    topic('tools', t('Services'), s.tools, { bad: (r) => !r.up, good: (count) => t('All {count} services are reachable.', { count }), problem: t('Not reachable') }, [
      [t('Service'), (r) => link(r.url, r.name)], [t('State'), (r) => badge(r.up ? 'up' : 'down', ['up'], ['down'])]]),
    topic('agents', t('Monitored devices'), s.agents, { bad: (r) => r.status !== 'active', good: (count) => t('Connected to monitoring: {count} of {count}.', { count }), problem: t('Not connected at the last check') }, [
      [t('Device'), (r) => r.name], [t('State'), (r) => badge(r.status, ['active'])], [t('Last seen'), (r) => age(r.last_seen)]]),
    topic('wireguard', t('VPN connections'), s.wireguard, { bad: () => false, good: (count) => t('Devices of the company with VPN access: {count}.', { count }), problem: '' }, [
      [t('Device'), (r) => r.name], [t('Address'), (r) => r.allowed_ips.replace(/\/32$/, '')], [t('Last connection'), (r) => age(r.latest_handshake)]]),
  ].filter(Boolean);
  return cards.length ? cards : card(t('Servers'), sentence(t('No evidence mentions a server of the company.')));
}

export const servers = { title: t('Servers'), render };
