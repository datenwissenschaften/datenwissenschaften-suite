// Toki's texts in the user's language; see shared/i18n.js.
import de from '../de.json';
import { translations } from '../../../shared/i18n.js';

export { locale } from '../../../shared/i18n.js';
export const { t, translatePage } = translations(de);
