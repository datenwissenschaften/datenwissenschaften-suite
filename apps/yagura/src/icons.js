// Lucide line icons (https://lucide.dev, ISC licence).

const paths = {
  overview: '<path d="M22 12h-4l-3 9L9 3l-3 9H2"/>',
  alerts: '<path d="M10.3 21a1.94 1.94 0 0 0 3.4 0"/><path d="M6 8a6 6 0 0 1 12 0c0 7 3 9 3 9H3s3-2 3-9"/>',
  servers: '<rect width="20" height="8" x="2" y="2" rx="2"/><rect width="20" height="8" x="2" y="14" rx="2"/><path d="M6 6h.01"/><path d="M6 18h.01"/>',
  findings: '<circle cx="11" cy="11" r="8"/><path d="m21 21-4.3-4.3"/>',
  iso: '<path d="M20 13c0 5-3.5 7.5-8 9-4.5-1.5-8-4-8-9V6c2.5 0 5-1.5 8-4 3 2.500 5.500 4 8 4Z"/><path d="m9 12 2 2 4-4"/>',
  register: '<path d="m3 17 2 2 4-4"/><path d="m3 7 2 2 4-4"/><path d="M13 6h8"/><path d="M13 12h8"/><path d="M13 18h8"/>',
  handbook: '<path d="M4 19.500A2.500 2.500 0 0 1 6.500 17H20V2H6.500A2.500 2.500 0 0 0 4 4.500v15Z"/><path d="M4 19.500A2.500 2.500 0 0 0 6.500 22H20v-5"/>',
  advisories: '<path d="M4 11a9 9 0 0 1 9 9"/><path d="M4 4a16 16 0 0 1 16 16"/><circle cx="5" cy="19" r="1"/>',
  settings: '<line x1="21" x2="14" y1="4" y2="4"/><line x1="10" x2="3" y1="4" y2="4"/><line x1="21" x2="12" y1="12" y2="12"/><line x1="8" x2="3" y1="12" y2="12"/><line x1="21" x2="16" y1="20" y2="20"/><line x1="12" x2="3" y1="20" y2="20"/><line x1="14" x2="14" y1="2" y2="6"/><line x1="8" x2="8" y1="10" y2="14"/><line x1="16" x2="16" y1="18" y2="22"/>',
};

/** The one place that parses markup, and only the constants above. */
export function icon(name) {
  const box = document.createElement('template');
  box.innerHTML = `<svg class="icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${paths[name]}</svg>`;
  return box.content.firstChild;
}
