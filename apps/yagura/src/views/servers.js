// Servers: hosts, Mamori, WireGuard, DNS, uptime, tools and Wazuh agents.

import { t } from '../i18n.js';
import { age, badge, card, collected, link, number, percent, table } from '../ui.js';

const active = (v) => badge(v, ['active'], ['inactive', 'failed']);
const megabytes = (n) => `${number(Math.round(n / 1048576))} MB`;
const uptime = (s) => (s == null ? '–' : s < 172800 ? `${Math.round(s / 3600)} h` : t('{count} days', { count: Math.round(s / 86400) }));

export const tables = {
  hosts: (s) => card('Hosts', table([
    ['Host', (r) => r.name], [t('State'), (r) => badge(r.status, ['up'], ['down'])], ['CPU', (r) => percent(r.cpu), 'num'], [t('Memory'), (r) => percent(r.memory), 'num'],
    [t('Disk'), (r) => percent(r.disk), 'num'], [t('Cores'), (r) => number(r.cores), 'num'], [t('Up for'), (r) => uptime(r.uptime_seconds)], [t('Last seen'), (r) => age(r.last_seen)], ['Agent', (r) => r.agent_version ?? '–'], collected,
  ], s.hosts)),
  mamori: (s) => card('Mamori', table([
    ['Host', (r) => r.host], ['Updates', (r) => number(r.pending_updates), 'num'], [t('Security'), (r) => number(r.security_updates), 'num'],
    [t('Reboot'), (r) => (r.reboot_required ? badge('needed', []) : t('no'))], ['Firewall', (r) => active(r.ufw)], ['fail2ban', (r) => active(r.fail2ban)], ['CrowdSec', (r) => active(r.crowdsec)],
    [t('Booted'), (r) => age(r.last_boot)], ['Version', (r) => r.mamori_version ?? '–'], collected,
  ], s.mamori)),
  monitors: (s) => card(t('Uptime'), table([
    ['Monitor', (r) => r.name], ['Domain', (r) => r.domain ?? '–'], [t('State'), (r) => badge(r.status, ['up'], ['down'])], ['24 h', (r) => percent(r.day_percent, 2), 'num'], [t('30 days'), (r) => percent(r.month_percent, 2), 'num'], collected,
  ], s.monitors)),
  tools: (s) => card('Tools', table([['Tool', (r) => link(r.url, r.name)], [t('State'), (r) => badge(r.up ? 'up' : 'down', ['up'], ['down'])], collected], s.tools)),
  wireguard: (s) => card('WireGuard', table([
    ['Peer', (r) => r.name], ['Endpoint', (r) => r.endpoint ?? '–'], [t('Allowed'), (r) => r.allowed_ips], ['Handshake', (r) => age(r.latest_handshake)], [t('Received'), (r) => megabytes(r.received_bytes), 'num'], [t('Sent'), (r) => megabytes(r.sent_bytes), 'num'], collected,
  ], s.wireguard)),
  dns: (s) => card('DNS', table([[t('Queries'), (r) => number(r.queries), 'num'], [t('Blocked'), (r) => number(r.blocked), 'num'], [t('Share'), (r) => percent(r.percent), 'num'], collected], s.dns)),
  agents: (s) => card(t('Wazuh agents'), table([['Agent', (r) => r.name], [t('State'), (r) => badge(r.status, ['active'])], [t('Last seen'), (r) => age(r.last_seen)], collected], s.agents)),
};

const render = ({ data }) => Object.values(tables).map((draw) => draw(data.view.all));

export const servers = { title: t('Servers'), render };
