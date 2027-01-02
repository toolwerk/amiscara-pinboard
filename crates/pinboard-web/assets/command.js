// The search field also does things: „neu Lampe tauschen in Dorfkino morgen“,
// „48 erledigt“, „Kalender“. Here is what it understands; nothing runs
// before it is chosen from the list.
import { T, LANG } from './i18n.js';
import { api, toast, dueText, isLate, today, mayEdit } from './ui.js';
import { app, go, home, newBoard, importBoards } from './app.js';
import { current, boardCommands, reload } from './board.js';
import { plus, refreshPlan } from './plan.js';
import { setFull } from './view.js';
import { deleteNotes } from './many.js';

const EN = LANG === 'en';
const DAYS = EN ? ['sunday', 'monday', 'tuesday', 'wednesday', 'thursday', 'friday', 'saturday'] : ['sonntag', 'montag', 'dienstag', 'mittwoch', 'donnerstag', 'freitag', 'samstag'];
// The words before a day, for a board and for oneself. „@ich“ and the German
// commands also work on an English page: whoever knows them goes on.
const LEAD = EN ? 'by|on|from|next|this|until' : 'bis|am|ab|nächsten|kommenden|diesen';
const SOON = EN ? { today: 0, tomorrow: 1 } : { heute: 0, morgen: 1, übermorgen: 2 };
const SMALL = EN ? { a: 1, an: 1, one: 1, two: 2, three: 3 } : { einem: 1, einer: 1, zwei: 2, drei: 3 };
const MONTHS = ['jan', 'feb', 'mar', 'apr', 'may', 'jun', 'jul', 'aug', 'sep', 'oct', 'nov', 'dec'];
const PLACE = EN ? 'in|on|to|into' : 'in|auf|im|ins';
const ME = EN ? 'me' : 'ich';
const low = (t) => t.toLocaleLowerCase(LANG);

/** A day at the end of a text: the text before it and the day. */
export function dayAtEnd(text, now = today()) {
  const t = text.trimEnd();
  const hit = (re, run) => { const m = t.match(re); const day = m && run(m); return day ? { rest: t.slice(0, m.index).trimEnd(), day } : null; };
  const real = (y, m, d) => { const x = new Date(y, m - 1, d, 12); return x.getMonth() === m - 1 && x.getDate() === d ? `${y}-${String(m).padStart(2, '0')}-${String(d).padStart(2, '0')}` : null; };
  const lead = String.raw`(?:^|\s)(?:(?:${LEAD})\s+)*`;
  return hit(new RegExp(`${lead}(${Object.keys(SOON).join('|')})$`, 'i'), (m) => plus(now, SOON[low(m[1])]))
    || hit(new RegExp(`${lead}(${DAYS.join('|')})$`, 'i'), (m) => { const by = (DAYS.indexOf(low(m[1])) - new Date(`${now}T12:00:00`).getDay() + 7) % 7; return plus(now, by || 7); })
    || hit(new RegExp(String.raw`(?:^|\s)in\s+(\d{1,3}|${Object.keys(SMALL).join('|')})\s+(${EN ? 'days?|weeks?' : 'tag|tagen|woche|wochen'})$`, 'i'), (m) => plus(now, (SMALL[low(m[1])] ?? Number(m[1])) * (low(m[2]).startsWith('w') ? 7 : 1)))
    || hit(new RegExp(`${lead}(\\d{1,2})\\.(\\d{1,2})\\.(\\d{4}|\\d{2})?$`, 'i'), (m) => {
      const [d, mo] = [Number(m[1]), Number(m[2])], year = Number(now.slice(0, 4));
      if (m[3]) return real(m[3].length === 2 ? 2000 + Number(m[3]) : Number(m[3]), mo, d);
      // Without a year it is the next time this day comes.
      const soon = real(year, mo, d);
      return soon && soon >= now ? soon : real(year + 1, mo, d);
    })
    || (EN && hit(new RegExp(`${lead}(?:(\\d{1,2})(?:st|nd|rd|th)?\\s+(${MONTHS.join('|')})[a-z]*|(${MONTHS.join('|')})[a-z]*\\s+(\\d{1,2})(?:st|nd|rd|th)?)(?:,?\\s+(\\d{4}))?$`, 'i'), (m) => {
      const d = Number(m[1] || m[4]), mo = MONTHS.indexOf(low(m[2] || m[3])) + 1, year = Number(now.slice(0, 4));
      if (m[5]) return real(Number(m[5]), mo, d);
      const soon = real(year, mo, d);
      return soon && soon >= now ? soon : real(year + 1, mo, d);
    }))
    || hit(new RegExp(`${lead}(\\d{4})-(\\d{2})-(\\d{2})$`, 'i'), (m) => real(Number(m[1]), Number(m[2]), Number(m[3])));
}

/** „3 pm“, „at 3:30 pm“, „at 15:30“, „15:30“. */
function englishTime(t) {
  const half = t.match(/(?:^|\s)(?:(?:at|from|by)\s+)?(\d{1,2})(?:[:.](\d{2}))?\s*([ap])\.?m\.?$/i), full = half || t.match(/(?:^|\s)(?:(?:at|from|by)\s+)?(\d{1,2}):(\d{2})$/);
  if (!full) return null;
  const hour = half ? (Number(half[1]) % 12) + (low(half[3]) === 'p' ? 12 : 0) : Number(full[1]);
  if (hour > 23 || Number(full[2] || 0) > 59 || (half && (Number(half[1]) < 1 || Number(half[1]) > 12))) return null;
  return { rest: t.slice(0, full.index).trimEnd(), time: `${String(hour).padStart(2, '0')}:${full[2] || '00'}` };
}

/** A time at the end of a text: „15 Uhr“, „um 15“, „15:30“. */
export function timeAtEnd(text) {
  if (EN) return englishTime(text.trimEnd());
  const m = text.trimEnd().match(/(?:^|\s)(?:(?:um|ab)\s+)?(\d{1,2})[:.](\d{2})\s*uhr$/i) || text.trimEnd().match(/(?:^|\s)(?:(?:um|ab)\s+)?(\d{1,2})\s*uhr$/i)
    || text.trimEnd().match(/(?:^|\s)(?:um\s+)(\d{1,2})(?:[:.](\d{2}))?$/i) || text.trimEnd().match(/(?:^|\s)(\d{1,2}):(\d{2})$/);
  if (!m || Number(m[1]) > 23 || Number(m[2] || 0) > 59) return null;
  return { rest: text.trimEnd().slice(0, m.index).trimEnd(), time: `${m[1].padStart(2, '0')}:${m[2] || '00'}` };
}
/** The next time the clock shows this. */
const dayFor = (time) => (isLate({ due: today(), due_time: time }) ? today(1) : today());

/** Takes tags, people, a day, a time and a board out of a text. */
export function understand(text, { boards = [], people = [], now = today() } = {}) {
  const out = { tags: [] };
  let t = ` ${text} `;
  // The longest name first: „Anna Berg“ before „Anna“.
  for (const name of [...new Set([ME, 'ich']), ...people].sort((a, b) => b.length - a.length)) {
    const i = low(t).indexOf(` @${low(name)} `);
    if (i >= 0) { out.who = name === ME ? 'ich' : name; t = `${t.slice(0, i)} ${t.slice(i + name.length + 3)}`; break; }
  }
  t = t.replace(/(?<=\s)#([^\s#,]+)(?=\s)/gu, (_, tag) => { out.tags.push(tag); return ''; }).replace(/\s+/g, ' ').trim();
  for (let more = true; more;) {
    more = false;
    const day = !out.day && dayAtEnd(t, now);
    if (day) { out.day = day.day; t = day.rest; more = true; }
    const time = !out.time && timeAtEnd(t);
    if (time) { out.time = time.time; t = time.rest; more = true; }
    const m = !out.board && t.match(new RegExp(String.raw`^(.*?)(?:^|\s)(?:${PLACE})\s+(.+)$`, 'i'));
    if (m) {
      // From the last „in“ on, so that „in“ may also stand in the title.
      const at = [...t.matchAll(new RegExp(String.raw`(?:^|\s)(?:${PLACE})\s+`, 'gi'))].reverse();
      for (const a of at) {
        const name = low(t.slice(a.index + a[0].length)), exact = boards.find((b) => low(b.title) === name);
        const begins = name.length > 2 ? boards.filter((b) => low(b.title).startsWith(name)) : [];
        const board = exact || (begins.length === 1 ? begins[0] : null);
        if (board) { out.board = board; t = t.slice(0, a.index).trimEnd(); more = true; break; }
      }
    }
  }
  out.rest = t;
  if (out.time && !out.day) { out.day = dayFor(out.time); out.guessed = true; }
  return out;
}

let people = null;
async function names() {
  people ??= api('account_list').then((r) => r.accounts.filter((a) => !a.disabled).map((a) => a.name)).catch(() => { people = null; return []; });
  return people;
}

const refresh = () => (current() ? reload() : refreshPlan());
/** Runs something, shows the truth afterwards and offers the way back. */
async function act(op, args, text, board) {
  const out = await api(op, args);
  toast(text, false, { text: T`Rückgängig`, run: async () => { await api('undo', { board }); await refresh(); } });
  await refresh();
  return out;
}

const dueOf = (x) => (x.day ? { due: x.time ? `${x.day} ${x.time}` : x.day } : {});
const details = (x) => [x.day ? T`fällig ${dueText({ due: x.day, due_time: x.time }).replace(/^To/, EN ? 'to' : 'To')}` : null, x.who ? (x.who === 'ich' ? T`für mich` : T`für ${x.who}`) : null, ...x.tags.map((t) => `#${t}`)].filter(Boolean);

async function make(text) {
  const boards = app.boards.filter((b) => mayEdit(b) && !b.template), x = understand(text, { boards, people: await names() });
  const board = x.board || boards.find((b) => b.id === current()?.id) || boards.find((b) => b.id === home()?.id) || boards[0];
  if (!x.rest || !board) return [];
  return [{ icon: 'plus', text: T`„${x.rest}“ anlegen`, sub: [T`auf „${board.title}“`, ...details(x)].join(', '), run: async () => {
    const made = await api('note_create', { board: board.id, title: x.rest.slice(0, 200), tags: x.tags, ...dueOf(x), ...(x.who ? { assignee: x.who } : {}) });
    toast(T`„${x.rest}“ angelegt`, false, { text: T`Öffnen`, run: () => go(`/board/${board.id}?zettel=${made.id}`) });
    await refresh();
  } }];
}

async function withNote(id, text) {
  const note = await api('note_get', { note: id }).catch(() => null);
  if (!note) return [];
  const where = app.boards.find((b) => b.id === note.board_id), sub = T`Zettel ${id} auf „${where?.title ?? ''}“`, name = T`„${note.title}“`;
  const open = { icon: 'arrow-up-right', text: T`${name} öffnen`, sub, run: () => go(`/board/${note.board_id}?zettel=${id}`) };
  if (!mayEdit(where)) return [open];
  const change = (args, say) => act('notes_change', { notes: [id], ...args }, `${name}: ${say}`, note.board_id);
  const done = note.done ? { icon: 'rotate-ccw', text: T`${name} wieder öffnen`, sub, run: () => change({ done: false }, T`wieder offen`) } : { icon: 'check', text: T`${name} auf erledigt setzen`, sub, run: () => change({ done: true }, T`erledigt`) };
  const t = text.trim();
  if (!t) return [open, done, note.assignee?.id === app.me.id ? null : { icon: 'user-plus', text: T`${name} selbst übernehmen`, sub, run: () => change({ assignee: 'ich' }, T`für mich`) }].filter(Boolean);
  if (/^(erledigt|fertig|done|ok)$/i.test(t)) return note.done ? [] : [done];
  if (/^(offen|wieder offen|öffnen|auf|open|reopen)$/i.test(t)) return note.done ? [done] : [open];
  if (/^(löschen|weg|delete)$/i.test(t)) return [{ icon: 'trash-2', text: T`${name} löschen`, sub, run: () => deleteNotes([note], name, (op, args, say) => act(op, args, say, note.board_id)) }];
  const to = t.match(/^(?:nach|in|auf|zu|to|into)\s+(.+)$/i);
  if (to) {
    const board = current()?.id === note.board_id ? current() : await api('board_get', { board: note.board_id }), word = low(to[1]);
    const columns = board.arrangement === 'free' ? [] : board.columns.filter((c) => low(c.title).startsWith(word));
    const others = app.boards.filter((b) => mayEdit(b) && b.id !== note.board_id && low(b.title).startsWith(word));
    return [...columns.map((c) => ({ icon: 'arrow-right', text: T`${name} nach „${c.title}“`, sub, run: () => change({ column: c.id }, T`in „${c.title}“`) })),
      ...others.map((b) => ({ icon: 'folder', text: T`${name} auf das Board „${b.title}“`, sub, run: () => act('note_move', { note: id, board: b.id }, T`${name} liegt jetzt auf „${b.title}“`, note.board_id) }))].slice(0, 6);
  }
  const x = understand(t, { people: await names() });
  // Only a time: the day it already has stays.
  if (x.guessed && note.due) x.day = note.due;
  // Something is left over that means nothing: then it is not for this note.
  if (x.rest || !(x.day || x.who || x.tags.length)) return [];
  return [{ icon: 'pencil', text: `${name}: ${details(x).join(', ')}`, sub, run: () => change({ ...dueOf(x), ...(x.who ? { assignee: x.who } : {}), add_tags: x.tags }, details(x).join(', ')) }];
}

/** Pages and switches, found by their words. */
function fixed() {
  const dark = document.documentElement.dataset.theme === 'admin-dark', page = (icon, text, path, words = '') => ({ icon, text, words, run: () => go(path) });
  return [
    page('calendar-days', T`Kalender`, '/kalender', T`monat woche termine`), page('chart-column', T`Rückblick`, '/rueckblick', T`woche bericht statistik`), page('user', T`Meine Zettel`, '/meine', T`aufgaben zuständig`), page('calendar-clock', T`Fällig`, '/faellig', T`überfällig termine`),
    { icon: 'square-kanban', text: T`Board anlegen`, words: T`neues board`, run: newBoard },
    { icon: 'upload', text: T`Boards importieren`, words: T`trello deck nextcloud datei json zip einlesen`, run: importBoards },
    { icon: dark ? 'sun' : 'moon', text: dark ? T`Helles Design` : T`Dunkles Design`, words: T`hell dunkel dunkelmodus darkmode`, run: () => window.pinboardLook.set({ theme: dark ? 'light' : 'dark' }) },
    ...(current() ? [{ icon: 'maximize-2', text: T`Vollbild`, words: T`fullscreen groß`, run: () => setFull(true) }] : []), ...boardCommands(),
    page('palette', T`Einstellungen: Darstellung`, '/einstellungen/darstellung', T`farbe design untergrund tasten`), page('key-round', T`Einstellungen: Mein Zugang`, '/einstellungen/zugaenge', T`passwort passkey token`), page('bell', T`Einstellungen: Benachrichtigungen`, '/einstellungen/benachrichtigungen', T`mail ntfy`), page('plug-zap', T`Einstellungen: Verbindungen`, '/einstellungen/verbindungen', T`nextcloud github`), page('trash-2', T`Papierkorb`, '/einstellungen/papierkorb', T`gelöscht wiederherstellen`),
    ...(app.me.is_admin ? [page('user', T`Verwaltung: Personen`, '/einstellungen/personen', T`konten`), page('users', T`Verwaltung: Gruppen`, '/einstellungen/gruppen'), page('sparkles', T`Verwaltung: Dienste`, '/einstellungen/dienste', T`ki token`), page('archive', T`Verwaltung: Sicherung`, '/einstellungen/sicherung', 'backup')] : []),
  ];
}

/** `first` stands above what the search has found, `after` below. */
export async function commands(text) {
  const t = text.trim();
  const fresh = t.match(/^(?:neuer zettel|neu|zettel|new note|new|note|\+)\s*:?\s+(.+)$/i) || t.match(/^\+(.+)$/);
  if (fresh) return { first: await make(fresh[1]), after: [] };
  const number = t.match(/^(\d{1,9})(?:\s+(.*))?$/) || (t.match(/^(erledigt|fertig|öffne|löschen|done|open|delete)\s+(\d{1,9})$/i) || []).slice(1).reverse();
  if (number.length) {
    const [id, rest] = number.length === 2 ? number : number.slice(1);
    return { first: await withNote(Number(id), /^(öffne|open)$/i.test(rest || '') ? '' : rest || ''), after: [] };
  }
  const words = low(t).split(/\s+/), all = t.length < 2 ? [] : fixed().filter((c) => words.every((w) => low(`${c.text} ${c.words || ''}`).split(/[\s:]+/).some((x) => x.startsWith(w))));
  const begins = (c) => low(c.text).startsWith(low(t));
  return { first: all.filter(begins).slice(0, 4), after: all.filter((c) => !begins(c)).slice(0, 4) };
}

export const EXAMPLES = [[T`neu Lampe tauschen morgen`, T`Zettel anlegen, auch mit „in Dorfkino“, „#Technik“ oder „@ich“`], [T`48 erledigt`, T`Zettel über seine Nummer ändern: „48 am Freitag um 15 Uhr“, „48 @ich“, „48 nach In Arbeit“`], [T`Kalender`, T`Seiten und Schalter öffnen`], [T`#Garten`, T`Nach einem Schlagwort suchen`]];
