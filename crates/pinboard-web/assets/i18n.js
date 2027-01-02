// The language of the interface. The server has chosen it and written it to
// <html lang>: by the setting, else by the browser. German stands in the code,
// every other language in a file of its own, loaded only when it is used.
export const LANG = document.documentElement.lang === 'en' ? 'en' : 'de';
/** For numbers and dates: „1.234,5“ and „8. Jan.“, or „1,234.5“ and „8 Jan“. */
export const LOCALE = LANG === 'en' ? 'en-GB' : 'de-DE';
const words = LANG === 'en' ? (await import('./en.js')).default : null;

/** A text of the interface: T`Spalte „${title}“ gelöscht`. What is filled in
    stays as it is, so the words of the people are never translated. */
export function T(parts, ...values) {
  const own = parts.reduce((text, part, i) => `${text}{${i - 1}}${part}`);
  let text = words?.[own] ?? own;
  // „1 notes“ does not exist.
  if (words) text = text.replace(/\{(\d)\} (\w+)s\b/g, (all, i, word) => (String(values[i]) === '1' ? `{${i}} ${word}` : all));
  return text.replace(/\{(\d)\}/g, (hole, i) => (i < values.length ? String(values[i]) : hole));
}

/** The chosen language for a year, „auto“ follows the browser again. */
export function choose(lang) {
  document.cookie = `pinboard_lang=${lang === 'auto' ? '' : lang}; path=/; max-age=${lang === 'auto' ? 0 : 31536000}; samesite=lax${location.protocol === 'https:' ? '; secure' : ''}`;
  location.reload();
}
export const chosen = () => document.cookie.match(/(?:^|; )pinboard_lang=(de|en)/)?.[1] || 'auto';
