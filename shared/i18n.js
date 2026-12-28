// German on a German Windows, English everywhere else. The English text is the key, so a missing entry shows English.
import shared from './de.json';

const german = /^de\b/i.test(navigator.language);

/** For dates and numbers; pass the app's own English locale. */
export const locale = (english) => (german ? 'de-DE' : english);

/** The app's t('Saved {name}', { name }) and translatePage() for its static HTML. */
export function translations(app) {
  const de = { ...shared, ...app };
  const t = (text, values = {}) =>
    (german && Object.hasOwn(de, text) ? de[text] : text).replace(/\{(\w+)\}/g, (hole, name) => (name in values ? String(values[name]) : hole));

  function translatePage() {
    if (!german) return;
    document.documentElement.lang = 'de';
    for (const el of document.querySelectorAll('*')) {
      for (const name of ['title', 'placeholder', 'aria-label', 'alt']) {
        if (el.hasAttribute(name)) el.setAttribute(name, t(el.getAttribute(name)));
      }
      if (el.matches('script, style')) continue;
      for (const node of el.childNodes) {
        const text = node.nodeType === Node.TEXT_NODE ? node.data.trim() : '';
        if (text) node.data = node.data.replace(text, () => t(text));
      }
    }
  }
  return { t, translatePage };
}
