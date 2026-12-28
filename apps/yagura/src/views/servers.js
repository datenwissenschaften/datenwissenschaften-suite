// Servers: hosts, Mamori, WireGuard, DNS, uptime, tools and Wazuh agents.

import { age, badge, card, collected, link, number, percent, table } from '../ui.js';

const active = (v) => badge(v, ['active'], ['inactive', 'failed']);
const megabytes = (n) => `${number(Math.round(n / 1048576))} MB`;
const uptime = (s) => (s == null ? '–' : s < 172800 ? `${Math.round(s / 3600)} h` : `${Math.round(s / 86400)} days`);

export const tables = {
  hosts: (s) => card('Hosts', table([
    ['Host', (r) => r.name], ['State', (r) => badge(r.status, ['up'], ['down'])], ['CPU', (r) => percent(r.cpu), 'num'], ['Memory', (r) => percent(r.memory), 'num'],
    ['Disk', (r) => percent(r.disk), 'num'], ['Cores', (r) => number(r.cores), 'num'], ['Up for', (r) => uptime(r.uptime_seconds)], ['Last seen', (r) => age(r.last_seen)], ['Agent', (r) => r.agent_version ?? '–'], collected,
  ], s.hosts)),
  mamori: (s) => card('Mamori', table([
    ['Host', (r) => r.host], ['Updates', (r) => number(r.pending_updates), 'num'], ['Security', (r) => number(r.security_updates), 'num'],
    ['Reboot', (r) => (r.reboot_required ? badge('needed', []) : 'no')], ['Firewall', (r) => active(r.ufw)], ['fail2ban', (r) => active(r.fail2ban)], ['CrowdSec', (r) => active(r.crowdsec)],
    ['Booted', (r) => age(r.last_boot)], ['Version', (r) => r.mamori_version ?? '–'], collected,
  ], s.mamori)),
  monitors: (s) => card('Uptime', table([
    ['Monitor', (r) => r.name], ['Domain', (r) => r.domain ?? '–'], ['State', (r) => badge(r.status, ['up'], ['down'])], ['24 h', (r) => `${r.day_percent.toFixed(2)} %`, 'num'], ['30 days', (r) => `${r.month_percent.toFixed(2)} %`, 'num'], collected,
  ], s.monitors)),
  tools: (s) => card('Tools', table([['Tool', (r) => link(r.url, r.name)], ['State', (r) => badge(r.up ? 'up' : 'down', ['up'], ['down'])], collected], s.tools)),
  wireguard: (s) => card('WireGuard', table([
    ['Peer', (r) => r.name], ['Endpoint', (r) => r.endpoint ?? '–'], ['Allowed', (r) => r.allowed_ips], ['Handshake', (r) => age(r.latest_handshake)], ['Received', (r) => megabytes(r.received_bytes), 'num'], ['Sent', (r) => megabytes(r.sent_bytes), 'num'], collected,
  ], s.wireguard)),
  dns: (s) => card('DNS', table([['Queries', (r) => number(r.queries), 'num'], ['Blocked', (r) => number(r.blocked), 'num'], ['Share', (r) => percent(r.percent), 'num'], collected], s.dns)),
  agents: (s) => card('Wazuh agents', table([['Agent', (r) => r.name], ['State', (r) => badge(r.status, ['active'])], ['Last seen', (r) => age(r.last_seen)], collected], s.agents)),
};

const render = ({ data }) => Object.values(tables).map((t) => t(data.view.all));

export const servers = { title: 'Servers', render };
