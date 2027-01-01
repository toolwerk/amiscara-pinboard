// The search field also does things: „neu Lampe tauschen in Dorfkino morgen“,
// „48 erledigt“, „Kalender“. Here is what it understands; nothing runs
// before it is chosen from the list.
import { api, toast, dueText, isLate, today, mayEdit } from './ui.js';
import { app, go, home, newBoard, importBoards } from './app.js';
import { current, boardCommands, reload } from './board.js';
import { plus, refreshPlan } from './plan.js';
import { setFull } from './view.js';
import { deleteNotes } from './many.js';

const DAYS = ['sonntag', 'montag', 'dienstag', 'mittwoch', 'donnerstag', 'freitag', 'samstag'];
const low = (t) => t.toLocaleLowerCase('de');

/** A day at the end of a text: the text before it and the day. */
export function dayAtEnd(text, now = today()) {
  const t = text.trimEnd();
  const hit = (re, run) => { const m = t.match(re); const day = m && run(m); return day ? { rest: t.slice(0, m.index).trimEnd(), day } : null; };
  const real = (y, m, d) => { const x = new Date(y, m - 1, d, 12); return x.getMonth() === m - 1 && x.getDate() === d ? `${y}-${String(m).padStart(2, '0')}-${String(d).padStart(2, '0')}` : null; };
  const lead = String.raw`(?:^|\s)(?:(?:bis|am|ab|nächsten|kommenden|diesen)\s+)*`;
  return hit(new RegExp(`${lead}(heute|morgen|übermorgen)$`, 'i'), (m) => plus(now, { heute: 0, morgen: 1, übermorgen: 2 }[low(m[1])]))
    || hit(new RegExp(`${lead}(${DAYS.join('|')})$`, 'i'), (m) => { const by = (DAYS.indexOf(low(m[1])) - new Date(`${now}T12:00:00`).getDay() + 7) % 7; return plus(now, by || 7); })
    || hit(/(?:^|\s)in\s+(\d{1,3}|einem|einer|zwei|drei)\s+(tag|tagen|woche|wochen)$/i, (m) => plus(now, ({ einem: 1, einer: 1, zwei: 2, drei: 3 }[low(m[1])] ?? Number(m[1])) * (low(m[2]).startsWith('w') ? 7 : 1)))
    || hit(new RegExp(`${lead}(\\d{1,2})\\.(\\d{1,2})\\.(\\d{4}|\\d{2})?$`, 'i'), (m) => {
      const [d, mo] = [Number(m[1]), Number(m[2])], year = Number(now.slice(0, 4));
      if (m[3]) return real(m[3].length === 2 ? 2000 + Number(m[3]) : Number(m[3]), mo, d);
      // Without a year it is the next time this day comes.
      const soon = real(year, mo, d);
      return soon && soon >= now ? soon : real(year + 1, mo, d);
    })
    || hit(new RegExp(`${lead}(\\d{4})-(\\d{2})-(\\d{2})$`, 'i'), (m) => real(Number(m[1]), Number(m[2]), Number(m[3])));
}

/** A time at the end of a text: „15 Uhr“, „um 15“, „15:30“. */
export function timeAtEnd(text) {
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
  for (const name of ['ich', ...people].sort((a, b) => b.length - a.length)) {
    const i = low(t).indexOf(` @${low(name)} `);
    if (i >= 0) { out.who = name; t = `${t.slice(0, i)} ${t.slice(i + name.length + 3)}`; break; }
  }
  t = t.replace(/(?<=\s)#([^\s#,]+)(?=\s)/gu, (_, tag) => { out.tags.push(tag); return ''; }).replace(/\s+/g, ' ').trim();
  for (let more = true; more;) {
    more = false;
    const day = !out.day && dayAtEnd(t, now);
    if (day) { out.day = day.day; t = day.rest; more = true; }
    const time = !out.time && timeAtEnd(t);
    if (time) { out.time = time.time; t = time.rest; more = true; }
    const m = !out.board && t.match(/^(.*?)(?:^|\s)(?:in|auf|im|ins)\s+(.+)$/i);
    if (m) {
      // From the last „in“ on, so that „in“ may also stand in the title.
      const at = [...t.matchAll(/(?:^|\s)(?:in|auf|im|ins)\s+/gi)].reverse();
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
  toast(text, false, { text: 'Rückgängig', run: async () => { await api('undo', { board }); await refresh(); } });
  await refresh();
  return out;
}

const dueOf = (x) => (x.day ? { due: x.time ? `${x.day} ${x.time}` : x.day } : {});
const details = (x) => [x.day ? `fällig ${dueText({ due: x.day, due_time: x.time })}` : null, x.who ? (x.who === 'ich' ? 'für mich' : `für ${x.who}`) : null, ...x.tags.map((t) => `#${t}`)].filter(Boolean);

async function make(text) {
  const boards = app.boards.filter((b) => mayEdit(b) && !b.template), x = understand(text, { boards, people: await names() });
  const board = x.board || boards.find((b) => b.id === current()?.id) || boards.find((b) => b.id === home()?.id) || boards[0];
  if (!x.rest || !board) return [];
  return [{ icon: 'plus', text: `„${x.rest}“ anlegen`, sub: [`auf „${board.title}“`, ...details(x)].join(', '), run: async () => {
    const made = await api('note_create', { board: board.id, title: x.rest.slice(0, 200), tags: x.tags, ...dueOf(x), ...(x.who ? { assignee: x.who } : {}) });
    toast(`„${x.rest}“ angelegt`, false, { text: 'Öffnen', run: () => go(`/board/${board.id}?zettel=${made.id}`) });
    await refresh();
  } }];
}

async function withNote(id, text) {
  const note = await api('note_get', { note: id }).catch(() => null);
  if (!note) return [];
  const where = app.boards.find((b) => b.id === note.board_id), sub = `Zettel ${id} auf „${where?.title ?? ''}“`, name = `„${note.title}“`;
  const open = { icon: 'arrow-up-right', text: `${name} öffnen`, sub, run: () => go(`/board/${note.board_id}?zettel=${id}`) };
  if (!mayEdit(where)) return [open];
  const change = (args, say) => act('notes_change', { notes: [id], ...args }, `${name}: ${say}`, note.board_id);
  const done = note.done ? { icon: 'rotate-ccw', text: `${name} wieder öffnen`, sub, run: () => change({ done: false }, 'wieder offen') } : { icon: 'check', text: `${name} auf erledigt setzen`, sub, run: () => change({ done: true }, 'erledigt') };
  const t = text.trim();
  if (!t) return [open, done, note.assignee?.id === app.me.id ? null : { icon: 'user-plus', text: `${name} selbst übernehmen`, sub, run: () => change({ assignee: 'ich' }, 'für mich') }].filter(Boolean);
  if (/^(erledigt|fertig|done|ok)$/i.test(t)) return note.done ? [] : [done];
  if (/^(offen|wieder offen|öffnen|auf)$/i.test(t)) return note.done ? [done] : [open];
  if (/^(löschen|weg)$/i.test(t)) return [{ icon: 'trash-2', text: `${name} löschen`, sub, run: () => deleteNotes([note], name, (op, args, say) => act(op, args, say, note.board_id)) }];
  const to = t.match(/^(?:nach|in|auf|zu)\s+(.+)$/i);
  if (to) {
    const board = current()?.id === note.board_id ? current() : await api('board_get', { board: note.board_id }), word = low(to[1]);
    const columns = board.arrangement === 'free' ? [] : board.columns.filter((c) => low(c.title).startsWith(word));
    const others = app.boards.filter((b) => mayEdit(b) && b.id !== note.board_id && low(b.title).startsWith(word));
    return [...columns.map((c) => ({ icon: 'arrow-right', text: `${name} nach „${c.title}“`, sub, run: () => change({ column: c.id }, `in „${c.title}“`) })),
      ...others.map((b) => ({ icon: 'folder', text: `${name} auf das Board „${b.title}“`, sub, run: () => act('note_move', { note: id, board: b.id }, `${name} liegt jetzt auf „${b.title}“`, note.board_id) }))].slice(0, 6);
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
    page('calendar-days', 'Kalender', '/kalender', 'monat woche termine'), page('chart-column', 'Rückblick', '/rueckblick', 'woche bericht statistik'), page('user', 'Meine Zettel', '/meine', 'aufgaben zuständig'), page('calendar-clock', 'Fällig', '/faellig', 'überfällig termine'),
    { icon: 'square-kanban', text: 'Board anlegen', words: 'neues board', run: newBoard },
    { icon: 'upload', text: 'Boards importieren', words: 'trello deck nextcloud datei json zip einlesen', run: importBoards },
    { icon: dark ? 'sun' : 'moon', text: dark ? 'Helles Design' : 'Dunkles Design', words: 'hell dunkel dunkelmodus darkmode', run: () => window.pinboardLook.set({ theme: dark ? 'light' : 'dark' }) },
    ...(current() ? [{ icon: 'maximize-2', text: 'Vollbild', words: 'fullscreen groß', run: () => setFull(true) }] : []), ...boardCommands(),
    page('palette', 'Einstellungen: Darstellung', '/einstellungen/darstellung', 'farbe design untergrund tasten'), page('key-round', 'Einstellungen: Mein Zugang', '/einstellungen/zugaenge', 'passwort passkey token'), page('bell', 'Einstellungen: Benachrichtigungen', '/einstellungen/benachrichtigungen', 'mail ntfy'), page('plug-zap', 'Einstellungen: Verbindungen', '/einstellungen/verbindungen', 'nextcloud github'), page('trash-2', 'Papierkorb', '/einstellungen/papierkorb', 'gelöscht wiederherstellen'),
    ...(app.me.is_admin ? [page('user', 'Verwaltung: Personen', '/einstellungen/personen', 'konten'), page('users', 'Verwaltung: Gruppen', '/einstellungen/gruppen'), page('sparkles', 'Verwaltung: Dienste', '/einstellungen/dienste', 'ki token'), page('archive', 'Verwaltung: Sicherung', '/einstellungen/sicherung', 'backup')] : []),
  ];
}

/** `first` stands above what the search has found, `after` below. */
export async function commands(text) {
  const t = text.trim();
  const fresh = t.match(/^(?:neuer zettel|neu|zettel|\+)\s*:?\s+(.+)$/i) || t.match(/^\+(.+)$/);
  if (fresh) return { first: await make(fresh[1]), after: [] };
  const number = t.match(/^(\d{1,9})(?:\s+(.*))?$/) || (t.match(/^(erledigt|fertig|öffne|löschen)\s+(\d{1,9})$/i) || []).slice(1).reverse();
  if (number.length) {
    const [id, rest] = number.length === 2 ? number : number.slice(1);
    return { first: await withNote(Number(id), /^öffne$/i.test(rest || '') ? '' : rest || ''), after: [] };
  }
  const words = low(t).split(/\s+/), all = t.length < 2 ? [] : fixed().filter((c) => words.every((w) => low(`${c.text} ${c.words || ''}`).split(/[\s:]+/).some((x) => x.startsWith(w))));
  const begins = (c) => low(c.text).startsWith(low(t));
  return { first: all.filter(begins).slice(0, 4), after: all.filter((c) => !begins(c)).slice(0, 4) };
}

export const EXAMPLES = [['neu Lampe tauschen morgen', 'Zettel anlegen, auch mit „in Dorfkino“, „#Technik“ oder „@ich“'], ['48 erledigt', 'Zettel über seine Nummer ändern: „48 am Freitag um 15 Uhr“, „48 @ich“, „48 nach In Arbeit“'], ['Kalender', 'Seiten und Schalter öffnen'], ['#Garten', 'Nach einem Schlagwort suchen']];
