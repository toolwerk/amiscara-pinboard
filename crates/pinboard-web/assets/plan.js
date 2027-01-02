// Over all boards along the time: the calendar, and the look back at a week.
import { T, LANG, LOCALE } from './i18n.js';
import { h, icon, noteIcon, api, toast, dialog, face, dateText, dueText, isLate, today, mayEdit } from './ui.js';
import { app, go, home, loadBoards, widePage, page } from './app.js';
import { feedsDialog } from './feeds.js';

// ---- days, as „2027-01-31“ in the calendar here
const at = (iso) => new Date(`${iso}T12:00:00`);
const iso = (d) => `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`;
export const plus = (day, n) => { const d = at(day); d.setDate(d.getDate() + n); return iso(d); };
export const monday = (day) => plus(day, -((at(day).getDay() + 6) % 7));
const say = (day, how) => at(day).toLocaleDateString(LOCALE, how);
const NAMES = [T`Mo`, T`Di`, T`Mi`, T`Do`, T`Fr`, T`Sa`, T`So`];
const isDay = (t) => /^\d{4}-\d{2}-\d{2}$/.test(t || '') && !Number.isNaN(at(t).getTime());
/** Number of the week as on calendars here: the one with the first Thursday. */
export function week(day) {
  const thursday = plus(monday(day), 3), year = thursday.slice(0, 4);
  return 1 + Math.round((at(thursday) - at(plus(monday(`${year}-01-04`), 3))) / 6048e5);
}

const narrow = matchMedia('(max-width: 767px)');
const KEY = 'pinboard.calendar';
let choice = { board: '', mine: false, view: 'monat' };
try { choice = { ...choice, ...JSON.parse(localStorage.getItem(KEY)) }; } catch { /* starts with everything */ }
const keep = (change) => { Object.assign(choice, change); try { localStorage.setItem(KEY, JSON.stringify(choice)); } catch { /* lasts for this page */ } };

const writable = () => app.boards.filter((b) => mayEdit(b) && !b.template);

/** A new note with a date. */
function addOn(day) {
  const all = writable(), first = all.find((b) => b.id === choice.board) || all.find((b) => b.id === choice.last) || home() || all[0];
  if (!all.length) return toast(T`Es gibt kein Board, das du bearbeiten darfst.`, true);
  const input = h('input', { class: 'input w-full', id: 'plan-title', maxlength: 200, required: true, autocomplete: 'off' });
  const time = h('input', { class: 'input w-auto', id: 'plan-time', type: 'time' });
  const board = h('select', { class: 'select w-full', id: 'plan-board' }, all.map((b) => h('option', { value: b.id, selected: b.id === first?.id }, b.title)));
  const d = dialog(T`Neuer Zettel, ${say(day, { weekday: 'long', day: 'numeric', month: 'long' })}`, h('form', { class: 'pb-cards', onsubmit: async (e) => {
    e.preventDefault();
    const made = await api('note_create', { board: board.value, title: input.value, due: time.value ? `${day} ${time.value}` : day });
    keep({ last: board.value });
    d.close();
    toast(T`„${input.value}“ angelegt`, false, { text: T`Öffnen`, run: () => go(`/board/${board.value}?zettel=${made.id}`) });
    await again();
  } }, h('div', { class: 'fieldset' }, h('label', { class: 'fieldset-legend', for: 'plan-title' }, T`Titel`), input), h('div', { class: 'fieldset' }, h('label', { class: 'fieldset-legend', for: 'plan-board' }, T`Board`), board),
  h('div', { class: 'fieldset' }, h('label', { class: 'fieldset-legend', for: 'plan-time' }, T`Uhrzeit, wenn du magst`), time),
  h('div', { class: 'pb-actions' }, h('span', { class: 'flex-1' }), h('button', { type: 'submit', class: 'btn btn-primary' }, icon('plus'), T`Anlegen`))));
  input.focus();
}

let again = async () => {}, focusNote = null;
async function move(n, day) {
  if (day === n.due) return;
  await api('note_update', { note: n.id, due: day });
  toast(T`„${n.title}“: ${dateText(day)}`, false, { text: T`Rückgängig`, run: async () => { await api('undo', { board: n.board_id }); await again(); } });
  focusNote = n.id;
  await again();
}

/** A note on its day. Drawn to another day it gets that date. */
function chip(n, full) {
  const may = mayEdit(n), late = isLate(n);
  const el = h('a', { class: `pb-chip${n.done ? ' is-done' : ''}${late ? ' is-late' : ''}`, 'data-color': n.color, 'data-note': n.id, href: `/board/${n.board_id}?zettel=${n.id}`, draggable: 'false',
    title: `${n.title} (${n.board})${may ? T`\nAuf einen anderen Tag ziehen, oder Umschalt und Pfeiltasten` : ''}` },
  n.icon ? noteIcon(n.icon, 'size-3.5') : null, h('span', {}, n.due_time ? h('b', {}, `${n.due_time} `) : null, n.title, full ? h('small', {}, n.board) : null), n.repeats ? icon('repeat', 'size-3') : null, n.assignee && full ? face(n.assignee, true) : null,
  h('span', { class: 'sr-only' }, [n.board, n.done ? T`erledigt` : late ? T`überfällig` : ''].filter(Boolean).join(', ')));
  if (!may) return el;
  el.addEventListener('keydown', (e) => {
    const by = e.shiftKey && { ArrowLeft: -1, ArrowRight: 1, ArrowUp: -7, ArrowDown: 7 }[e.key];
    if (by) { e.preventDefault(); move(n, plus(n.due, by)); }
  });
  el.addEventListener('pointerdown', (e) => {
    if (e.button || e.pointerType === 'touch') return;
    const start = { x: e.clientX, y: e.clientY }, box = el.getBoundingClientRect();
    let ghost = null, over = null;
    const drag = (ev) => {
      if (!ghost) {
        if (Math.hypot(ev.clientX - start.x, ev.clientY - start.y) < 5) return;
        ghost = el.cloneNode(true);
        ghost.classList.add('is-ghost');
        ghost.style.width = `${box.width}px`;
        document.body.append(ghost);
        el.classList.add('is-gone');
      }
      ghost.style.left = `${box.left + ev.clientX - start.x}px`;
      ghost.style.top = `${box.top + ev.clientY - start.y}px`;
      const cell = document.elementFromPoint(ev.clientX, ev.clientY)?.closest('[data-day]');
      if (cell !== over) { over?.classList.remove('is-over'); cell?.classList.add('is-over'); over = cell; }
    };
    const end = (ev) => {
      removeEventListener('pointermove', drag); removeEventListener('pointerup', end); removeEventListener('pointercancel', end);
      if (!ghost) return;
      ghost.remove();
      el.classList.remove('is-gone');
      over?.classList.remove('is-over');
      // The click that follows is not meant as one.
      addEventListener('click', (c) => { c.preventDefault(); c.stopPropagation(); }, { capture: true, once: true });
      setTimeout(() => el.blur());
      if (ev.type === 'pointerup' && over) move(n, over.dataset.day);
    };
    addEventListener('pointermove', drag); addEventListener('pointerup', end); addEventListener('pointercancel', end);
  });
  return el;
}

export async function calendarPage() {
  const q = new URLSearchParams(location.search);
  const view = q.has('woche') ? 'woche' : q.has('monat') ? 'monat' : choice.view;
  const month = /^\d{4}-(0[1-9]|1[0-2])$/.test(q.get('monat') || '') ? q.get('monat') : today().slice(0, 7);
  const weekly = view === 'woche', first = weekly ? monday(isDay(q.get('woche')) ? q.get('woche') : today()) : `${month}-01`;
  const next = weekly ? plus(first, 7) : `${plus(first, 31).slice(0, 7)}-01`, before = weekly ? plus(first, -7) : `${plus(first, -1).slice(0, 7)}-01`;
  const from = weekly ? first : monday(first), to = weekly ? plus(first, 6) : plus(monday(plus(next, -1)), 6);
  const link = (day, v = view) => (v === 'woche' ? `/kalender?woche=${day}` : `/kalender?monat=${day.slice(0, 7)}`);
  if (choice.board && !app.boards.some((b) => b.id === choice.board)) keep({ board: '' });
  const here = location.pathname + location.search;
  const { notes } = await api('calendar', { from, to, mine: choice.mine, ...(choice.board ? { board: choice.board } : {}) });
  // Somebody was faster with another page.
  if (here !== location.pathname + location.search) return;
  again = () => (location.pathname === '/kalender' ? calendarPage() : Promise.resolve());
  const title = weekly ? T`${say(from, { day: 'numeric', month: 'long' })} bis ${say(to, { day: 'numeric', month: 'long', year: 'numeric' })}` : say(first, { month: 'long', year: 'numeric' });
  const show = (v) => { keep({ view: v }); const inside = today() >= from && today() <= to; go(link(inside ? today() : first, v)); };
  const pick = (v, text) => h('input', { type: 'radio', class: 'btn btn-sm join-item', name: 'plan-view', 'aria-label': text, checked: view === v, onchange: () => show(v) });
  const bar = h('div', { class: 'pb-plan-bar' },
    h('a', { class: 'btn btn-square btn-sm', href: link(before), 'aria-label': weekly ? T`Woche davor` : T`Monat davor` }, icon('chevron-left')), h('a', { class: 'btn btn-square btn-sm', href: link(next), 'aria-label': weekly ? T`Woche danach` : T`Monat danach` }, icon('chevron-right')),
    h('a', { class: 'btn btn-sm', href: link(today()) }, T`Heute`), h('h2', { 'aria-live': 'polite' }, title, weekly ? h('small', {}, T`Woche ${week(from)}`) : null),
    h('label', { class: 'pb-filter-row' }, h('input', { type: 'checkbox', class: 'checkbox checkbox-sm', checked: choice.mine, onchange: (e) => { keep({ mine: e.target.checked }); again(); } }), h('span', {}, T`Nur meine`)),
    h('select', { class: 'select select-sm', 'aria-label': T`Board`, onchange: (e) => { keep({ board: e.target.value }); again(); } }, h('option', { value: '' }, T`Alle Boards`), app.boards.filter((b) => !b.template).map((b) => h('option', { value: b.id, selected: b.id === choice.board }, b.title))),
    h('div', { class: 'join', role: 'group', 'aria-label': T`Ansicht` }, pick('monat', T`Monat`), pick('woche', T`Woche`)),
    h('button', { type: 'button', class: 'btn btn-sm', onclick: () => feedsDialog(choice.board) }, icon('calendar-clock'), T`Abonnieren`));
  const on = Map.groupBy ? Map.groupBy(notes, (n) => n.due) : notes.reduce((m, n) => m.set(n.due, [...(m.get(n.due) || []), n]), new Map());
  const add = (day) => (writable().length ? h('button', { type: 'button', class: 'pb-day-add', 'aria-label': T`Zettel am ${say(day, { day: 'numeric', month: 'long' })} anlegen`, onclick: () => addOn(day) }, icon('plus', 'size-3.5')) : null);
  const days = [];
  for (let d = from; d <= to; d = plus(d, 1)) days.push(d);
  let body;
  if (narrow.matches) {
    // A list of days: a month does not fit on a phone.
    const some = days.filter((d) => (weekly || d.slice(0, 7) === month) && (on.has(d) || d === today()));
    body = h('div', { class: 'pb-agenda' }, some.map((d) => h('section', { 'data-day': d, class: d === today() ? 'is-today' : '' }, h('h3', {}, say(d, { weekday: 'long', day: 'numeric', month: 'long' }), add(d)),
      on.has(d) ? on.get(d).map((n) => chip(n, true)) : h('p', { class: 'pb-hint' }, T`Nichts fällig.`))), some.length ? null : h('p', { class: 'pb-hint' }, T`In diesem Zeitraum hat kein Zettel ein Datum.`));
  } else {
    body = h('div', { class: `pb-month${weekly ? ' is-week' : ''}` }, NAMES.map((n) => h('div', { class: 'pb-month-name', 'aria-hidden': 'true' }, n)),
      days.map((d) => h('section', { class: `pb-day${d === today() ? ' is-today' : ''}${!weekly && d.slice(0, 7) !== month ? ' is-other' : ''}`, 'data-day': d, 'aria-label': say(d, { weekday: 'long', day: 'numeric', month: 'long' }), ondblclick: (e) => { if (e.target.closest('a, button') || !writable().length) return; addOn(d); } },
        h('header', {}, h('span', { class: 'pb-day-number' }, Number(d.slice(8)), d.slice(8) === '01' ? `${LANG === 'en' ? '' : '.'} ${say(d, { month: 'short' })}` : ''), add(d)), (on.get(d) || []).map((n) => chip(n, weekly)))));
  }
  widePage([{ text: T`Kalender`, icon: 'calendar-days' }], bar, body);
  if (focusNote) document.querySelector(`.pb-chip[data-note="${focusNote}"]`)?.focus({ preventScroll: true });
  focusNote = null;
}
narrow.addEventListener('change', () => { if (location.pathname === '/kalender') calendarPage(); });
document.addEventListener('visibilitychange', () => { if (!document.hidden && !document.querySelector('.is-ghost, dialog[open]')) again().catch(() => {}); });

// ---- the look back
const PARTS = [['done', T`Erledigt`, T`In dieser Woche ist nichts fertig geworden.`], ['overdue', T`Überfällig`], ['next', T`In den nächsten sieben Tagen`], ['quiet', T`Seit über 30 Tagen unverändert`], ['created', T`Neu dazugekommen`]];

/** As Markdown, for a mail or the minutes. */
function asText(r, parts, range) {
  const line = (n, key) => `- ${n.title} (${n.board}${key !== 'done' && key !== 'created' && n.due ? `, ${dateText(n.due)}` : ''}${n.assignee ? `, ${n.assignee}` : ''})`;
  return [T`# Rückblick ${range}`, ...parts.filter(([key]) => r[key].total).map(([key, title]) => `## ${title} (${r[key].total})\n\n${r[key].notes.map((n) => line(n, key)).join('\n')}`)].join('\n\n') + '\n';
}

export async function reviewPage() {
  const q = new URLSearchParams(location.search), now = monday(today());
  const from = monday(isDay(q.get('woche')) ? q.get('woche') : at(today()).getDay() === 1 ? plus(now, -7) : today()), to = plus(from, 6), here = location.pathname + location.search;
  const mine = Boolean(choice.reviewMine);
  const r = await api('review', { from, to, today: today(), utc_offset: -at(from).getTimezoneOffset(), mine });
  if (here !== location.pathname + location.search) return;
  const range = T`${say(from, { day: 'numeric', month: 'long' })} bis ${say(to, { day: 'numeric', month: 'long', year: 'numeric' })}`;
  // What is late or comes next is about today and says nothing about an old week.
  const parts = PARTS.filter(([key]) => ['done', 'created'].includes(key) || from >= plus(now, -7));
  const bar = h('div', { class: 'pb-plan-bar' },
    h('a', { class: 'btn btn-square btn-sm', href: `/rueckblick?woche=${plus(from, -7)}`, 'aria-label': T`Woche davor` }, icon('chevron-left')),
    from < now ? h('a', { class: 'btn btn-square btn-sm', href: `/rueckblick?woche=${plus(from, 7)}`, 'aria-label': T`Woche danach` }, icon('chevron-right')) : h('button', { type: 'button', class: 'btn btn-square btn-sm', disabled: true, 'aria-label': T`Woche danach` }, icon('chevron-right')),
    h('h2', { 'aria-live': 'polite' }, range, h('small', {}, T`Woche ${week(from)}${from === now ? T`, läuft noch` : ''}`)),
    h('label', { class: 'pb-filter-row' }, h('input', { type: 'checkbox', class: 'checkbox checkbox-sm', checked: mine, onchange: (e) => { keep({ reviewMine: e.target.checked }); reviewPage(); } }), h('span', {}, T`Nur meine`)),
    h('button', { type: 'button', class: 'btn btn-sm', onclick: async () => {
      const text = asText(r, parts, range);
      try { await navigator.clipboard.writeText(text); toast(T`Als Text kopiert`); } catch { dialog(T`Rückblick als Text`, h('textarea', { class: 'textarea w-full pb-area', readonly: 'readonly', 'aria-label': T`Rückblick` }, text)); }
    } }, icon('copy'), T`Als Text kopieren`));
  const row = (n, key) => h('div', { class: 'pb-row px-5' }, n.icon ? noteIcon(n.icon, 'size-5') : null,
    h('a', { class: 'pb-row-link', href: `/board/${n.board_id}?zettel=${n.id}` }, n.title, h('small', {}, [n.board, n.assignee].filter(Boolean).join(', '))),
    h('span', { class: key === 'overdue' ? 'text-error font-medium' : 'pb-hint' }, key === 'done' ? say(iso(new Date(n.done_at)), { weekday: 'short' }) : key === 'quiet' ? T`seit ${dateText(iso(new Date(n.updated_at)))}` : n.due ? dateText(n.due) : ''));
  const numbers = h('dl', { class: 'pb-numbers' }, parts.map(([key, title]) => h('div', { class: key === 'overdue' && r[key].total ? 'is-late' : '' }, h('dt', {}, title), h('dd', {}, r[key].total))));
  const cards = parts.filter(([key]) => r[key].total || key === 'done').map(([key, title, none]) => h('section', { class: 'admin-card' }, h('div', { class: 'admin-card-head' }, h('h2', { class: 'pb-card-title' }, `${title} (${r[key].total})`)),
    r[key].total ? r[key].notes.map((n) => row(n, key)) : h('p', { class: 'pb-hint p-5' }, none),
    r[key].total > r[key].notes.length ? h('p', { class: 'pb-hint px-5 pb-4' }, T`Und ${r[key].total - r[key].notes.length} weitere.`) : null));
  page([{ text: T`Rückblick`, icon: 'chart-column' }], h('div', { class: 'pb-cards' }, bar, numbers, cards,
    h('p', { class: 'pb-hint' }, T`Montags kommt der Rückblick auf Wunsch per Mail: `, h('a', { class: 'pb-link', href: '/einstellungen/benachrichtigungen' }, 'einstellen'), '.')));
}
export const refreshPlan = () => (location.pathname === '/kalender' ? calendarPage() : location.pathname === '/rueckblick' ? reviewPage() : loadBoards());
