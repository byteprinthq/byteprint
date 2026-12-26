// The words of the page in the language of the person. Only that one language is loaded, together with the page.
const said = (document.documentElement.lang || 'en').toLowerCase().replace('_', '-');
const known = { en: 'en', ar: 'ar', de: 'de', fr: 'fr', es: 'es', ru: 'ru', zh: 'zh-Hans' };
export const language = known[said.slice(0, 2)] ?? 'en';
export const direction = language === 'ar' ? 'rtl' : 'ltr';

const files = {
    en: () => import('./words/en.js'), ar: () => import('./words/ar.js'), de: () => import('./words/de.js'), fr: () => import('./words/fr.js'),
    es: () => import('./words/es.js'), ru: () => import('./words/ru.js'), 'zh-Hans': () => import('./words/zh-Hans.js'),
};
const { page, about } = (await files[language]()).default;

// Names, versions and commands keep their own direction inside an Arabic sentence.
const whole = (value) => (language === 'ar' && typeof value === 'string' ? `\u2068${value}\u2069` : String(value));

export const t = (key, values = {}) => page[key].replace(/\{(\w+)\}/g, (all, name) => (name in values ? whole(values[name]) : all));
export const has = (key) => key in page;

/** Our own extensions are named and described in seven languages here, others as their makers wrote it. */
export const nameOf = (one) => about[one.id]?.[0] ?? one.name;
export const aboutOf = (one) => about[one.id]?.[1] ?? one.description ?? '';

const tongue = `${language}-u-nu-latn`;
const units = [['year', 31536000], ['month', 2592000], ['week', 604800], ['day', 86400], ['hour', 3600], ['minute', 60]];
export function ago(seconds) {
    const past = Math.round(Date.now() / 1000 - seconds);
    const [unit, size] = units.find(([, size]) => past >= size) ?? ['minute', 60];

    return new Intl.RelativeTimeFormat(tongue, { numeric: 'auto' }).format(-Math.floor(past / size), unit);
}
export const day = (text) => new Intl.DateTimeFormat(tongue, { day: 'numeric', month: 'short', year: 'numeric' }).format(new Date(text));
export const list = (items) => new Intl.ListFormat(tongue, { type: 'conjunction' }).format(items);
