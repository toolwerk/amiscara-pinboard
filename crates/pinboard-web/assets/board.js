// The board: surface with columns and loose notes, dragging, menus.
import { T } from './i18n.js';
import { h, icon, noteIcon, api, toast, menu, closeMenu, dialog, confirmDialog, ask, face, dueText, isLate, today, timeText, roleSelect, ROLES, CHANNELS, COLORS, guest, mayEdit } from './ui.js';
import { app, crumbs, go, home, loadBoards } from './app.js';
import { openNote } from './note.js';
import { facePicker } from './face.js';
import { boardPicker } from './tree.js';
import { linkMarks, boardRepo } from './links.js';
import { quickNote, keys } from './quick.js';
import { canDictate } from './speech.js';
import { useBoard, passes, filterButton, filterChip, picked, isPicked, keepPicked, pick, pickBar, lasso, placesAround, tagChips, ruleText, newBoardDialog, copyBoard, archiveDialog, deleteNotes } from './many.js';
import { useDrawing, drawLines, isDrawing, stopDrawing, startArrow, finish, port, zoneEl, isPulling, around } from './draw.js';
import { readLinks } from './share.js';
import { joinLinks, inboxDialog } from './entries.js';
import { strokeEls, useInk, inkMode, isInking, startInk, stopInk, inkBar } from './ink.js';
import { follow, unfollow, others, isHere, writers, drawMice } from './live.js';
import { rulesDialog } from './rules.js';
import { hooksDialog } from './hooks.js';
import { aiDialog, canAsk, splitDialog } from './ai.js';
import { mailAddress } from './mail.js';
import { tidyMenu } from './tidy.js';
import { fieldLine, columnSums, boardSums, fieldsDialog } from './fields.js';
import { workshopDialog, workshopBar } from './workshop.js';
import { openPrint, closePrint } from './print.js';
import { pollDialog, pollBar, voteRow } from './poll.js';
import { present, presentAgain, stopPresenting, isPresenting } from './present.js';
import { zoom, boardPoint, placeInView, viewTools, openView, closeView, isPanning } from './view.js';

let board = null, drag = null, tab = null, late = false;
/** The dialog of a note, while it is open. */
let opened = null;
export const setOpened = (dialog) => { opened = dialog; };
const narrow = matchMedia('(max-width: 767px)');
const stage = document.getElementById('stage');
const canEdit = () => mayEdit(board);
const free = () => board.arrangement === 'free';
export const current = () => board;

export async function boardPage(id, note) {
  board = await api('board_get', { board: id });
  useBoard(board.id);
  tab = null;
  render();
  if (!guest) follow(board.id, { change: changed, people: showPeople, again: () => refreshBoard().catch(() => {}) });
  if (note) openNote(note, { reload });
  if (new URLSearchParams(location.search).has('eingang') && canEdit()) inbox();
}
export function leaveBoard() { stopPresenting(); closePrint(); stopInk(false); stopDrawing(); board = null; drag = null; unfollow(); closeView(); drawn = null; made.clear(); cols.clear(); }

/** Somebody has changed something, here or on a board that shows this one. */
async function changed(e) {
  if (!board) return;
  await refreshBoard().catch(() => {});
  if (e.channel === 'sync') opened?.changed(e);
  if (e.account === app.me.id && e.channel === 'web') return;
  if (e.note) {
    opened?.changed(e);
    const el = stage.querySelector(`.pb-note[data-id="${e.note}"]`);
    el?.classList.add('is-touched');
    setTimeout(() => stage.querySelector(`.pb-note[data-id="${e.note}"]`)?.classList.remove('is-touched'), 1800);
  }
}

/** Faces and hints change without drawing the board anew. */
function showPeople() {
  if (!board) return;
  stage.querySelector('.pb-faces')?.replaceWith(facesEl());
  stage.querySelectorAll('.pb-note').forEach((el) => {
    el.querySelector('.pb-writing')?.remove();
    const names = writers(Number(el.dataset.id));
    if (names.length) el.querySelector('.pb-meta')?.append(writingEl(names));
  });
  opened?.people();
}
const writingEl = (names) => h('span', { class: 'pb-writing' }, icon('pencil', 'size-3.5'), T`${names.join(', ')} schreibt`);
/** All with access; who has the board open comes first and has a ring. */
function facesEl() {
  const all = [...board.members].sort((a, b) => isHere(b.id) - isHere(a.id)), here = [...new Set(others().map((p) => p.name))];
  return h('div', { class: 'pb-faces', role: 'img', 'aria-label': T`${board.members.length} mit Zugriff${here.length ? T`, gerade hier: ${here.join(', ')}` : ''}`, title: here.length ? T`Gerade hier: ${here.join(', ')}` : null },
    all.slice(0, 4).map((m) => { const el = face(m); el.classList.add(isHere(m.id) ? 'is-here' : 'is-away'); if (isHere(m.id)) el.title = T`${m.name}, gerade hier`; return el; }),
    all.length > 4 ? h('span', { class: 'pb-face' }, `+${all.length - 4}`) : null);
}

export async function reload() {
  if (!board) return;
  const id = board.id;
  const fresh = await api('board_get', { board: id });
  if (board?.id !== id) return;
  board = fresh;
  render();
  loadBoards();
}
let asking = false, askAgain = false;
/** One question at a time: on a large board the answer may take longer than
    the next change. */
export async function refreshBoard() {
  if (asking) { askAgain = true; return; }
  asking = true;
  try {
    do { askAgain = false; await catchUp(); } while (askAgain);
  } finally { asking = false; }
}
async function catchUp() {
  if (!board) return;
  // While something is held, the board stays; it catches up afterwards.
  if (drag || isPanning() || isPulling() || isDrawing() || isInking()) {
    if (!late) { late = true; addEventListener('pointerup', () => setTimeout(() => { late = false; refreshBoard().catch(() => {}); }, 300), { once: true }); }
    return;
  }
  const id = board.id;
  const fresh = await api('board_get', { board: id, known_version: board.version });
  if (fresh.unchanged || board?.id !== id || drag || isPanning() || isPulling() || isDrawing() || isInking()) return;
  board = fresh;
  render();
  loadBoards();
  if (waits?.open) waits.fill();
}
narrow.addEventListener('change', () => { if (board) render(); });

/** Runs an operation; whatever happens, the page shows the truth after it. */
async function act(op, args, text) {
  const id = board.id;
  try {
    const out = await api(op, args);
    if (text) toast(text, false, { text: T`Rückgängig`, run: () => undo(id) });
    return out;
  } finally {
    await reload();
  }
}
async function undo(id = board.id, change) {
  try { toast(T`Zurückgenommen: ${(await api('undo', { board: id, change })).undone}`); } finally { await reload(); }
}

function parents() {
  const steps = [], seen = new Set([board.id]);
  let b = app.boards.find((x) => x.id === board.id);
  while (b?.parent_id && !seen.has(b.parent_id)) {
    seen.add(b.parent_id);
    b = app.boards.find((x) => x.id === b.parent_id);
    if (b) steps.unshift({ text: b.title, href: `/board/${b.id}` });
  }
  return steps;
}

// ---- drawing it again
// A change concerns few notes. The others stay in the page as they are: to
// build and place thousands of them anew takes seconds.
/** What is in the page: for which board and view, and its surface. */
let drawn = null;
/** How many notes looked overdue the last time. */
let lates = null;
/** Note and column → its element, and for notes what it was made from. */
const made = new Map(), cols = new Map();

/** Makes these the children, in this order, and moves as few as possible. */
function arrange(parent, wanted) {
  const stay = new Set(wanted);
  // Arrows and the mice of the others lie behind them and look after themselves.
  for (const e of [...parent.children]) if (!stay.has(e) && !e.matches('.pb-lines, .pb-arrow, .pb-cursor')) e.remove();
  let at = parent.firstElementChild;
  for (const e of wanted) {
    if (e === at) at = at.nextElementSibling;
    // The one before it has moved further down and gets its turn there.
    else if (at && at.nextElementSibling === e) at = e.nextElementSibling;
    else parent.insertBefore(e, at);
  }
}

/** From so many notes on, the browser leaves out those that are not in view. */
const MANY = 250;
/** How high a note will be, without its padding. Until it comes into view
    this stands for the real height, so near is good enough. */
function likelyHeight(n) {
  const lines = (text, width) => text.split('\n').reduce((sum, l) => sum + Math.max(1, Math.ceil(l.length / width)), 0);
  const text = excerpt(n.body), parts = [Math.max(lines(n.title, n.icon ? 19 : 23) * 20, n.icon ? 30 : 0), 20];
  if (text) parts.push(lines(text, 31) * 18);
  if (n.cover) parts.push(108);
  if (n.tags.length) parts.push(Math.ceil(n.tags.join('').length / 24 + n.tags.length / 8) * 22);
  if (n.child?.accessible) parts.push(36, 6, 24);
  return parts.reduce((a, b) => a + b + 8, -6);
}

function render() {
  const old = stage.querySelector('.pb-surface');
  const place = narrow.matches && old?.dataset.board === board.id ? old.scrollTop : 0;
  const focus = document.activeElement?.closest?.('.pb-note')?.dataset.id;
  document.title = T`${board.title} · Pinboard`;
  if (narrow.matches || !canEdit() || board.arrangement === 'columns') stopInk(false);
  useInk(board, { redraw: () => board && render(), reload, undo });
  stage.className = `admin-stage is-board${inkMode() ? ' is-inking' : ''}`;
  const edit = canEdit();
  keepPicked(board);
  const view = [board.id, board.arrangement, edit, board.role, narrow.matches, board.notes.length > MANY, today()].join(' ');
  const same = drawn?.view === view && drawn.surface === old && !narrow.matches;
  if (drawn?.view !== view) made.clear();
  if (!same) cols.clear();
  const ids = new Set(board.notes.map((n) => n.id));
  for (const id of made.keys()) if (!ids.has(id)) made.delete(id);
  const canvas = same ? old.querySelector('.pb-canvas') : h('div', { class: `pb-canvas${board.notes.length > MANY ? ' is-large' : ''}` });
  const surface = same ? old : h('div', { class: 'pb-surface', 'data-board': board.id, 'data-view': `${board.id} ${board.arrangement}` }, narrow.matches ? canvas : h('div', { class: 'pb-world' }, canvas));
  const above = parents();
  const head = h('div', { class: `pb-head${above.length ? ' is-nested' : ''}` }, crumbs([...above, { text: board.title }]), h('h1', { class: 'sr-only' }, board.title),
    h('div', { class: 'pb-head-info' }, h('span', {}, T`${board.done} von ${board.total} erledigt${edit ? '' : board.role === 'comment' ? T`, nur kommentieren` : T`, nur lesen`}`), board.repo ? h('span', { class: board.repo.error ? 'text-error' : '', title: board.repo.error }, board.repo.error ? T`GitHub: ${board.repo.repo}, Abgleich gestört` : T`GitHub: ${board.repo.repo}`) : null,
      board.template ? h('span', {}, T`Vorlage`) : null, boardSums(board), filterChip(board, render),
      board.entries ? h('button', { type: 'button', class: 'btn btn-sm pb-waiting', onclick: inbox }, icon('inbox'), board.entries === 1 ? T`Ein Beitrag wartet` : T`${board.entries} Beiträge warten`) : null,
      board.archived ? h('button', { type: 'button', class: 'btn btn-sm', onclick: archive }, icon('archive'), T`${board.archived} im Archiv`) : null),
    h('div', { class: 'pb-head-actions' },
      guest || (narrow.matches && !others().length) ? null : facesEl(),
      board.notes.length ? filterButton(board, render) : null,
      board.template ? h('button', { type: 'button', class: 'btn btn-sm', onclick: copy }, icon('layout-template'), T`Board daraus anlegen`) : null,
      guest ? null : h('button', { type: 'button', class: 'btn btn-sm', onclick: share }, icon('users'), T`Teilen`),
      edit && !narrow.matches ? h('button', { type: 'button', class: 'btn btn-primary btn-sm', onclick: () => addNote() }, icon('plus'), T`Zettel anlegen`) : null,
      guest && board.notes.length ? h('button', { type: 'button', class: 'btn btn-square btn-sm', 'aria-label': T`Drucken`, title: T`Drucken`, onclick: paper }, icon('printer')) : null,
      guest ? null : h('button', { type: 'button', class: 'btn btn-square btn-sm', 'aria-label': T`Board-Optionen`, 'aria-haspopup': 'menu', onclick: (e) => options(e.currentTarget) }, icon('ellipsis'))));
  const round = workshopBar(board, edit, act), poll = pollBar(board, edit, act);
  const page = same ? old.parentElement : h('div', { class: `pb-page${edit ? ' can-edit' : ''}${narrow.matches ? ' is-narrow' : ''}` });
  if (same) for (const e of [...page.children]) if (e !== surface) e.remove();
  page.prepend(...[head, round, poll].filter(Boolean));
  if (narrow.matches) list(page, canvas);
  else if (board.arrangement === 'columns') row(canvas);
  else surfaceNotes(canvas);
  if (!same) page.append(surface);
  drawn = { view, surface };
  lates = lateOnes();
  if (!board.total && !board.strokes.length && !inkMode() && (free() || !board.columns.length)) {
    page.append(h('div', { class: 'pb-empty' }, h('div', {}, h('h2', {}, T`Noch keine Zettel`), h('p', {}, edit ? T`Doppelklick auf die Tafel legt einen Zettel genau dort an.` : T`Hier hängt noch nichts.`))));
  }
  const tools = h('div', { class: 'pb-tools', role: 'toolbar', 'aria-label': T`Werkzeuge` });
  if (edit) {
    if (narrow.matches) page.append(h('button', { type: 'button', class: 'btn btn-primary pb-mobile-add', onclick: () => addNote(typeof tab === 'string' ? tab : null) }, icon('plus'), T`Zettel anlegen`),
      canDictate ? h('button', { type: 'button', class: 'btn btn-square pb-mobile-mic', 'aria-label': T`Zettel diktieren`, onclick: () => quick(true) }, noteIcon('mic', 'size-5')) : '');
    else {
      tools.append(tool('sticky-note', T`Zettel`, () => addNote()), ...(canDictate ? [h('button', { type: 'button', class: 'btn btn-ghost btn-square btn-sm', 'aria-label': T`Zettel diktieren`, title: T`Zettel diktieren (D)`, onclick: () => quick(true) }, noteIcon('mic', 'size-4'))] : []), ...(free() ? [] : [tool('table-2', T`Spalte`, addColumn)]), tool('square-kanban', T`Board`, addBoard), ...(board.arrangement === 'columns' ? [] : [tool('sticky-note', T`Bereich`, addZone, 'layout-grid'), tool('pencil', T`Zeichnen`, () => { picked.clear(); startInk(); }), ...(loose().length > 1 ? [h('button', { type: 'button', class: 'btn btn-ghost btn-sm', 'aria-label': T`Aufräumen`, title: T`Aufräumen`, 'aria-haspopup': 'menu', 'data-menu': 'tidy', onclick: (e) => tidyMenu(e.currentTarget, board, act) }, icon('blocks'), h('span', { class: 'pb-tool-word' }, T`Aufräumen`))] : [])]), tool('undo-2', T`Rückgängig`, () => undo()), tool('history', T`Verlauf`, showHistory), h('span', { class: 'pb-tools-line', 'aria-hidden': 'true' }));
      if (!same) surface.addEventListener('dblclick', (e) => {
        if (e.target.closest('.pb-note, .pb-col') || board.arrangement === 'columns') return;
        addNote(null, boardPoint(e.clientX, e.clientY));
      });
    }
  }
  if (!narrow.matches) {
    tools.append(...viewTools(), board.notes.length || board.areas.length || board.strokes.length ? h('button', { type: 'button', class: 'btn btn-ghost btn-square btn-sm', 'aria-label': T`Präsentieren`, title: T`Präsentieren`, onclick: show }, icon('play')) : '');
    page.append(inkMode() ? inkBar(viewTools().slice(0, 3)) : picked.size && edit ? pickBar(board, { act, redraw: render, swatches, pickBoard: pickFor, frame: addZone, tidy: true }) : tools);
    if (edit && !same) lasso(surface, render);
  } else if (picked.size && edit) {
    page.querySelectorAll('.pb-mobile-add, .pb-mobile-mic').forEach((el) => el.remove());
    page.append(pickBar(board, { act, redraw: render, swatches, pickBoard: pickFor }));
  }
  if (!same) stage.replaceChildren(page);
  if (narrow.matches) surface.scrollTo(0, place);
  else { openView(surface); drawMice(); }
  useDrawing(board, edit, act);
  if (narrow.matches) stopPresenting(); else presentAgain(board.title);
  if (focus) stage.querySelector(`.pb-note[data-id="${focus}"]`)?.focus({ preventScroll: true });
}
const show = () => { picked.clear(); render(); present(board.title); };
const tool = (name, text, run, other) => h('button', { type: 'button', class: 'btn btn-ghost btn-sm', 'aria-label': text, title: text, onclick: run }, icon(other || name), h('span', { class: 'pb-tool-word' }, text));

// ---- layouts
const inColumn = (id) => board.notes.filter((n) => n.column_id === id && passes(n));
const loose = () => board.notes.filter((n) => (free() || !n.column_id) && passes(n));

/** How full a column is: what a filter hides counts as well. */
const full = (c) => { const n = board.notes.filter((x) => x.column_id === c.id).length; return c.max_notes ? { text: T`${n} von ${c.max_notes}`, over: n > c.max_notes } : null; };
function countEl(c, notes) {
  const f = c.id && full(c);
  return h('span', { class: `pb-count${f?.over ? ' is-over' : ''}`, title: f ? (f.over ? T`Mehr Zettel, als die Spalte haben soll` : T`Zettel und Höchstzahl`) : null }, f ? f.text : notes.length, f?.over ? h('span', { class: 'sr-only' }, T`, zu viele`) : null);
}
function columnEl(c, notes) {
  const key = c.id || '', had = cols.get(key), list = had?.list || h('div', { class: 'pb-list' });
  const el = had?.el || h('section', { class: 'pb-col', 'data-col': key });
  cols.set(key, { el, list });
  el.classList.remove('is-over');
  arrange(list, notes.map(noteEl));
  const sums = c.id ? columnSums(board, c.id) : null;
  const head = h('div', { class: `pb-col-head${sums ? ' has-sums' : ''}`, onpointerdown: c.id && !(board.arrangement === 'columns') && canEdit() ? (e) => dragColumn(e, c) : null },
      h('h2', {}, c.title), countEl(c, notes), h('span', { class: 'flex-1' }),
      canEdit() && c.id ? [h('button', { type: 'button', class: 'btn btn-ghost btn-square btn-sm', 'aria-label': T`Zettel in „${c.title}“ anlegen`, onclick: () => addNote(c.id) }, icon('plus')),
        h('button', { type: 'button', class: 'btn btn-ghost btn-square btn-sm', 'aria-label': T`Spalte „${c.title}“`, 'aria-haspopup': 'menu', onclick: (e) => columnMenu(e.currentTarget, c) }, icon('ellipsis'))] : null, sums);
  if (had) el.firstElementChild.replaceWith(head); else el.append(head, list);
  return el;
}

function row(canvas) {
  canvas.classList.add('is-row');
  const all = board.columns.map((c) => columnEl(c, inColumn(c.id)));
  if (loose().length || !board.columns.length) all.push(columnEl({ title: T`Ohne Spalte` }, loose()));
  arrange(canvas, all);
}

function surfaceNotes(canvas) {
  const all = board.areas.map((a) => zoneEl(a, { board, edit: canEdit(), act, swatches }));
  if (!free()) {
    for (const c of board.columns) {
      const el = columnEl(c, inColumn(c.id));
      el.style.left = `${c.x}px`; el.style.top = `${c.y}px`;
      all.push(el);
    }
  }
  for (const n of loose()) {
    const el = noteEl(n);
    el.classList.add('is-loose');
    el.style.left = `${n.x}px`; el.style.top = `${n.y}px`;
    all.push(el);
  }
  all.push(...strokeEls(board));
  arrange(canvas, all);
}

function list(page, canvas) {
  const tabs = free() ? [] : board.columns.map((c) => [c.id, c.title, inColumn(c.id), full(c)]);
  if (loose().length || !tabs.length) tabs.push([null, free() ? T`Tafel` : board.arrangement === 'columns' ? T`Ohne Spalte` : T`Frei`, loose()]);
  if (tab === null || !tabs.some(([id]) => id === tab)) tab = (tabs.find(([, , notes]) => notes.length) || tabs[0])[0];
  if (tabs.length > 1) {
    page.append(h('div', { class: 'pb-tabs', role: 'group', 'aria-label': T`Spalten` }, tabs.map(([id, title, notes, f]) =>
      h('button', { type: 'button', class: `btn btn-sm${id === tab ? ' btn-primary' : ''}`, 'aria-pressed': String(id === tab), onclick: () => { tab = id ?? undefined; render(); } }, `${title} ${f ? f.text : notes.length}`, f?.over ? icon('triangle-alert', 'size-4') : null))));
  }
  canvas.classList.add('is-list');
  canvas.append(...(tabs.find(([id]) => id === tab) || tabs.at(-1))[2].map(noteEl));
}

// ---- a note
/** First lines as plain text; the checklist and images have their own place. */
function excerpt(body) {
  const text = body.replace(/!\[[^\]]*\]\([^)]*\)/g, '').replace(/^\s*[-*] \[[ xX]\].*$/gm, '').replace(/\[([^\]]*)\]\([^)]*\)/g, '$1').replace(/[*_`#>~]/g, '').replace(/\n\s*\n/g, '\n\n').trim();
  const words = text.split(/\s+/);
  return words.length > 24 ? T`${words.slice(0, 24).join(' ')} (mehr)` : text;
}

/** Who looks after it in front, behind it who helps. */
function whoEl(n) {
  const all = [...(n.assignee ? [n.assignee] : []), ...n.helpers];
  if (!all.length) return null;
  const text = [n.assignee ? T`Zuständig: ${n.assignee.name}` : null, n.helpers.length ? T`Helfer: ${n.helpers.map((p) => p.name).join(', ')}` : null].filter(Boolean).join('. ');
  return h('span', { class: 'pb-who', title: text }, all.slice(0, 3).map((p) => { const el = face(p, true); if (p !== n.assignee) el.classList.add('is-helper'); return el; }), all.length > 3 ? h('span', { class: 'pb-face is-single' }, `+${all.length - 3}`) : null, h('span', { class: 'sr-only' }, text));
}

/** The element of a note: the one from before, if it would look the same. */
function noteEl(n) {
  const key = JSON.stringify([n, board.fields, isPicked(n.id), writers(n.id), board.poll, isLate(n), ageOf(n)]), had = made.get(n.id);
  if (had?.key === key) return had.el;
  const el = buildNote(n);
  made.set(n.id, { key, el });
  return el;
}
/** How long nothing has happened, in steps of the days the board has chosen:
    1 to 3. Days of the calendar, so that it changes at midnight. What has a
    date ahead, is done or stands for a board has its own sign of life. */
export function idleDays(n) {
  const d = new Date(n.touched_at);
  return Math.round((new Date(`${today()}T12:00:00`) - new Date(d.getFullYear(), d.getMonth(), d.getDate(), 12)) / 864e5);
}
export function ageOf(n) {
  if (!board.fade_after || !n.touched_at || n.done || n.child || n.due >= today()) return 0;
  return Math.min(3, Math.floor(idleDays(n) / board.fade_after));
}
/** A time of day passes while nobody changes anything. */
const lateOnes = () => board.notes.filter(isLate).length;
setInterval(() => { if (board && lates !== null && !document.hidden && !drag && !isPanning() && !isPulling() && !isDrawing() && !isInking() && lates !== lateOnes()) render(); }, 20000);

function buildNote(n) {
  const edit = canEdit(), age = ageOf(n), child = n.child?.accessible ? n.child : null;
  const el = h('article', { class: `pb-note${n.done ? ' is-done' : ''}${n.child ? ' is-board' : ''}${isPicked(n.id) ? ' is-picked' : ''}${n.veiled ? ` is-veiled is-${n.veiled}` : ''}`, 'data-id': n.id, 'data-lean': n.id % 3, 'data-color': n.color, 'data-age': age || null, title: age ? T`Seit ${idleDays(n)} Tagen nichts passiert` : null, tabindex: 0, 'aria-label': T`Zettel ${n.title}${n.done ? T`, erledigt` : ''}${isPicked(n.id) ? T`, ausgewählt` : ''}` },
    n.cover ? h('img', { class: 'pb-cover', src: `${guest}/bilder/${n.cover}`, alt: '', draggable: 'false' }) : null,
    h('div', { class: 'pb-note-top' }, n.icon ? h('span', { class: 'pb-icon' }, noteIcon(n.icon, 'size-5')) : null, h('h3', {}, n.title), edit && n.veiled !== 'other' ? h('button', { type: 'button', class: 'pb-more', 'aria-label': T`Aktionen für „${n.title}“`, 'aria-haspopup': 'menu', onclick: (e) => noteMenu(e.currentTarget, n) }, icon('ellipsis')) : null),
    excerpt(n.body) ? h('p', { class: 'pb-text' }, excerpt(n.body)) : null, fieldLine(board, n), tagChips(n), voteRow(board, n, reload),
    child ? [h('div', { class: 'pb-mini', 'aria-hidden': 'true' }, child.columns.map((k) => h('span', {}, Array.from({ length: Math.min(k, 3) }, () => h('i'))))),
      h('div', { class: 'pb-bar', 'aria-hidden': 'true' }, h('i', { at: { width: `${child.total ? 100 * child.done / child.total : 0}%` } })),
      h('div', { class: 'pb-foot' }, h('span', { class: 'pb-progress' }, T`${child.done} von ${child.total} erledigt`), h('a', { class: 'pb-open', href: `/board/${child.id}` }, T`Öffnen`, icon('arrow-up-right', 'size-3.5')))] : null,
    n.child && !child ? h('p', { class: 'pb-text' }, guest ? T`Dahinter liegt ein eigenes Board.` : T`Zeigt auf ein Board, auf das du keinen Zugriff hast.`) : null,
    h('div', { class: 'pb-foot' }, h('div', { class: 'pb-meta' },
      n.due ? h('span', { class: isLate(n) ? 'is-late' : '' }, icon(n.remind === null || n.remind === undefined || n.done ? 'calendar' : 'bell', 'size-3.5'), isLate(n) ? T`überfällig, ${dueText(n)}` : dueText(n)) : null,
      n.veiled === 'mine' ? h('span', {}, icon('eye-off', 'size-3.5'), T`siehst nur du`) : null,
      n.also?.length ? h('span', { title: T`Hängt auch auf ${n.also.map((b) => T`„${b.board}“`).join(', ')}` }, icon('pin', 'size-3.5'), h('span', { class: 'sr-only' }, T`Hängt auch auf `), n.also.length === 1 ? n.also[0].board : T`${n.also.length} Boards`) : null,
      n.repeat ? h('span', { title: ruleText(n.repeat) }, icon('repeat', 'size-3.5'), h('span', { class: 'sr-only' }, ruleText(n.repeat))) : null,
      n.checklist ? h('span', {}, icon('list-checks', 'size-3.5'), T`${n.checklist.done} von ${n.checklist.total}`) : null,
      n.files ? h('span', { title: n.files === 1 ? T`Eine Datei` : T`${n.files} Dateien` }, icon('paperclip', 'size-3.5'), n.files) : null,
      n.comments ? h('span', { title: n.comments === 1 ? T`Ein Kommentar` : T`${n.comments} Kommentare` }, icon('messages-square', 'size-3.5'), n.comments) : null, linkMarks(n),
      writers(n.id).length ? writingEl(writers(n.id)) : null),
    whoEl(n),
    h('button', { type: 'button', class: 'pb-check', disabled: !edit, hidden: Boolean(n.veiled), 'aria-pressed': String(n.done), 'aria-label': n.done ? T`„${n.title}“ wieder öffnen` : T`„${n.title}“ auf erledigt setzen`, onclick: () => act('note_done', { note: n.id, done: !n.done }) }, h('span', {}, n.done ? icon('check', 'size-3') : null))));
  if (board.notes.length > MANY) el.style.containIntrinsicBlockSize = `auto ${likelyHeight(n)}px`;
  if (edit && !narrow.matches && !n.veiled) el.append(port(n.id));
  const covered = () => toast(T`Der Zettel ist noch verdeckt.`);
  const show = (e) => (n.veiled === 'other' ? covered() : isDrawing() ? finish(n.id) : edit && (picked.size || e?.shiftKey || e?.ctrlKey || e?.metaKey) ? pick(n.id, render) : openNote(n.id, { reload }));
  el.addEventListener('keydown', (e) => { if (e.target !== el) return; if (e.key === 'Enter') show(e); if (e.key === ' ' && edit) { e.preventDefault(); pick(n.id, render); } });
  if (edit && !narrow.matches && n.veiled !== 'other') el.addEventListener('pointerdown', (e) => dragNote(e, n, el, show));
  else el.addEventListener('click', (e) => { if (!e.target.closest('button,a')) show(e); });
  return el;
}

function dragNote(e, n, el, show) {
  if (isPresenting() || e.button || e.target.closest('button,a')) return;
  // Measured without the tilt, or the note would creep with every move.
  el.style.transform = 'none';
  const start = { x: e.clientX, y: e.clientY }, box = el.getBoundingClientRect();
  el.style.transform = '';
  const canvas = stage.querySelector('.pb-canvas'), slot = h('div', { class: 'pb-slot' });
  let target = null, last = e, others = null;
  // One of several: the others come along.
  const group = isPicked(n.id) && picked.size > 1, from = boardPoint(box.left, box.top);
  let due = 0;
  const move = (ev) => {
    if (ev.pointerId !== e.pointerId) return;
    // Released where no event reached us, such as outside the window.
    if (!ev.buttons) return end(ev);
    last = ev;
    if (!drag) {
      if (Math.hypot(ev.clientX - start.x, ev.clientY - start.y) < 5) return;
      drag = n;
      // They look different now, so they are built anew afterwards.
      for (const id of group ? picked : [n.id]) made.delete(id);
      closeMenu();
      slot.style.height = `${el.offsetHeight}px`;
      if (group) {
        others = placesAround(n.id, () => boardPoint(box.left + last.clientX - start.x, box.top + last.clientY - start.y));
        canvas.querySelectorAll('.pb-note.is-picked').forEach((o) => o !== el && o.classList.add('is-along'));
        el.append(h('span', { class: 'pb-along' }, picked.size));
      }
      el.classList.add('is-drag');
      canvas.append(el);
      el.setPointerCapture(e.pointerId);
    }
    // The mouse reports more often than the screen shows anything.
    due ||= requestAnimationFrame(step);
  };
  const step = () => {
    due = 0;
    const ev = last, o = canvas.getBoundingClientRect();
    el.style.left = `${(box.left + ev.clientX - start.x - o.left) / zoom()}px`;
    el.style.top = `${(box.top + ev.clientY - start.y - o.top) / zoom()}px`;
    drawLines();
    const under = free() ? null : document.elementFromPoint(ev.clientX, ev.clientY)?.closest('.pb-col');
    if (target?.el !== under) {
      target?.el.classList.remove('is-over');
      under?.classList.add('is-over');
    }
    target = under ? { el: under, column: under.dataset.col, before: null } : null;
    if (under) {
      const next = [...under.querySelectorAll('.pb-note:not(.is-drag)')].find((o) => { const r = o.getBoundingClientRect(); return ev.clientY < r.top + r.height / 2; });
      target.before = next ? Number(next.dataset.id) : null;
      const list = under.querySelector('.pb-list');
      if (slot.parentElement !== list || slot.nextElementSibling !== (next || null)) list.insertBefore(slot, next || null);
    } else slot.remove();
    // Near the edge the surface follows.
    const s = canvas.closest('.pb-surface'), r = s.getBoundingClientRect(), pull = (p, a, b) => (p < a + 40 ? -12 : p > b - 40 ? 12 : 0);
    s.scrollBy(pull(ev.clientX, r.left, r.right), pull(ev.clientY, r.top, r.bottom));
  };
  const end = async (ev) => {
    if (ev.pointerId !== e.pointerId) return;
    removeEventListener('pointermove', move);
    removeEventListener('pointerup', end);
    removeEventListener('pointercancel', end);
    if (!drag) { if (ev.type === 'pointerup') show(ev); return; }
    if (due) { cancelAnimationFrame(due); step(); }
    drag = null;
    if (ev.type === 'pointercancel') return render();
    const spot = boardPoint(box.left + last.clientX - start.x, box.top + last.clientY - start.y);
    if (group && target?.column) await act('notes_change', { notes: [...picked], column: target.column }, T`${picked.size} Zettel verschoben`);
    else if (group && !(board.arrangement === 'columns')) await act('notes_change', { notes: [...picked], places: others(from) }, T`${picked.size} Zettel verschoben`);
    else if (target?.column) await act('note_move', { note: n.id, column: target.column, before: target.before ?? undefined });
    else if (board.arrangement === 'columns' && !target) render();
    else await act('note_move', { note: n.id, ...spot });
  };
  // On the window: a quick move leaves the note before the first event.
  addEventListener('pointermove', move);
  addEventListener('pointerup', end);
  addEventListener('pointercancel', end);
}

function dragColumn(e, c) {
  if (isPresenting() || e.button || e.target.closest('button')) return;
  const el = e.currentTarget.closest('.pb-col'), start = { x: e.clientX, y: e.clientY };
  let at = null;
  el.setPointerCapture(e.pointerId);
  const move = (ev) => {
    if (!at && Math.hypot(ev.clientX - start.x, ev.clientY - start.y) < 5) return;
    drag = c;
    at = { x: c.x + (ev.clientX - start.x) / zoom(), y: c.y + (ev.clientY - start.y) / zoom() };
    el.style.left = `${at.x}px`; el.style.top = `${at.y}px`;
    drawLines();
  };
  const end = () => {
    el.removeEventListener('pointermove', move);
    drag = null;
    if (at) act('column_update', { column: c.id, ...at });
  };
  el.addEventListener('pointermove', move);
  el.addEventListener('pointerup', end, { once: true });
  el.addEventListener('pointercancel', end, { once: true });
}

// ---- actions
async function makeNote(title, column, spot) {
  const at = column ? {} : spot || (narrow.matches ? {} : placeInView());
  const target = column || (board.arrangement === 'columns' ? board.columns[0]?.id : undefined);
  const made = await act('note_create', { board: board.id, title, ...(target ? { column: target } : at) });
  return made.id;
}
async function addNote(column, spot) {
  openNote(await makeNote(T`Neuer Zettel`, column, spot), { reload, fresh: true });
}
/** Only the title, typed or said. False: not possible here. */
function quick(speak) {
  if (!board || !canEdit()) return false;
  const column = narrow.matches && typeof tab === 'string' ? tab : null;
  quickNote({ speak, make: (title) => makeNote(title, column), open: (id) => openNote(id, { reload }) });
  return true;
}
keys({ z: () => { if (!board || !canEdit() || narrow.matches || board.arrangement === 'columns' || inkMode()) return false; picked.clear(); startInk(); return true; }, n: () => quick(false), ...(canDictate ? { d: () => quick(true) } : {}) });
const addColumn = () => ask(T`Spalte anlegen`, T`Titel`, '', T`Spalte anlegen`, (title) => act('column_create', { board: board.id, title }));
const addBoard = () => newBoardDialog(app.boards, board.id, reload, narrow.matches || board.arrangement === 'columns' ? {} : placeInView());
/** An empty area in view, or one around notes. */
function addZone(ids) {
  // As large as the free room in view allows, so that it covers nothing.
  const room = () => { for (const [w, h] of [[560, 360], [440, 280], [320, 200]]) { const at = placeInView({ width: w, height: h }); if (at) return { ...at, w, h }; } return { ...placeInView(), w: 560, h: 360 }; };
  const place = Array.isArray(ids) ? around(ids) : room();
  ask(T`Bereich anlegen`, T`Titel`, '', T`Anlegen`, (title) => act('area_create', { board: board.id, title, ...place }));
}
const archive = () => archiveDialog(board, canEdit(), (id) => openNote(id, { reload }), reload);
/** Next to the original, if there is a board above it that may be changed. */
const copy = () => { const up = app.boards.find((b) => b.id === app.boards.find((x) => x.id === board.id)?.parent_id); copyBoard(board, mayEdit(up) ? up.id : null, async (made) => { await loadBoards(); go(`/board/${made.id}`); }); };
const pickFor = (word, run) => pickBoard(T`${word} auf ein anderes Board`, { button: T`Hierhin`, none: T`Es gibt kein anderes Board, das du bearbeiten darfst.`, allowed: (b) => b.id !== board.id && mayEdit(b), pick: run });
addEventListener('keydown', (e) => { if (e.key === 'Escape' && picked.size && board && !document.querySelector('dialog[open], .pb-menu')) { picked.clear(); render(); } });

export const swatches = (value, pick) => h('div', { class: 'pb-swatches', role: 'group', 'aria-label': T`Farbe` }, Object.entries(COLORS).map(([c, t]) =>
  h('button', { type: 'button', 'data-swatch': c, 'aria-label': t, title: t, 'aria-pressed': String(c === value), onclick: () => pick(c) })));

function noteMenu(anchor, n) {
  const others = free() ? [] : board.columns.filter((c) => c.id !== n.column_id);
  if (n.veiled) return menu(anchor, [...others.map((c) => ({ icon: 'arrow-right', text: T`Nach „${c.title}“`, run: () => act('note_move', { note: n.id, column: c.id }) })),
    { node: swatches(n.color, (color) => { closeMenu(); act('note_update', { note: n.id, color }); }) }, { icon: 'trash-2', text: T`Löschen`, run: () => act('note_delete', { note: n.id }, T`Verdeckter Zettel gelöscht`) }]);
  menu(anchor, [
    { icon: n.done ? 'rotate-ccw' : 'check', text: n.done ? T`Wieder öffnen` : T`Auf erledigt setzen`, run: () => act('note_done', { note: n.id, done: !n.done }) },
    n.assignee?.id === app.me.id ? { icon: 'user', text: T`Nicht mehr zuständig sein`, run: () => act('note_update', { note: n.id, assignee: '' }) }
      : { icon: 'user-plus', text: T`Selbst übernehmen`, sub: n.assignee ? T`Bisher: ${n.assignee.name}` : null, run: () => act('note_update', { note: n.id, assignee: app.me.id }) },
    n.assignee?.id === app.me.id ? null : n.helpers.some((p) => p.id === app.me.id) ? { icon: 'users', text: T`Nicht mehr mithelfen`, run: () => act('notes_change', { notes: [n.id], remove_helpers: [app.me.id] }) }
      : { icon: 'users', text: T`Mithelfen`, run: () => act('notes_change', { notes: [n.id], add_helpers: [app.me.id] }) },
    n.child ? (n.child.accessible ? { icon: 'arrow-up-right', text: T`Board öffnen`, run: () => go(`/board/${n.child.id}`) } : null)
      : { icon: 'square-kanban', text: T`In Board verwandeln`, run: () => act('note_to_board', { note: n.id }, T`„${n.title}“ ist jetzt ein Board`) },
    n.child ? { icon: 'unlink', text: T`Verweis auf das Board lösen`, sub: T`Zettel und Board bleiben`, run: () => act('note_link_board', { note: n.id }, T`Verweis von „${n.title}“ gelöst`) }
      : { icon: 'link', text: T`Mit Board verknüpfen`, run: () => linkBoard(n) },
    others.length || (n.column_id && board.arrangement === 'mixed') ? { line: true } : null,
    ...others.map((c) => ({ icon: 'arrow-right', text: T`Nach „${c.title}“`, run: () => act('note_move', { note: n.id, column: c.id }) })),
    n.column_id && board.arrangement === 'mixed' ? { icon: 'sticky-note', text: T`Frei auf die Tafel`, run: () => { const c = board.columns.find((x) => x.id === n.column_id); return act('note_move', { note: n.id, x: c.x + 290, y: c.y + 60 }); } } : null,
    { icon: 'folder', text: T`Auf ein anderes Board`, run: () => otherBoard(n) },
    { icon: 'pin', text: T`Auch auf ein anderes Board`, sub: n.also.length ? T`Hängt schon auch auf ${n.also.map((b) => T`„${b.board}“`).join(', ')}` : T`Derselbe Zettel an zwei Stellen`, run: () => alsoOn(n) },
    { line: true }, { node: swatches(n.color, (color) => { closeMenu(); act('note_update', { note: n.id, color }); }) },
    canAsk(board) ? { icon: 'sparkles', text: T`In Aufgaben zerlegen`, sub: T`Mit KI, als Vorschlag`, run: () => split(n) } : null,
    { icon: 'image', text: T`Icon oder Bild`, run: () => facePicker(n, reload) },
    narrow.matches ? null : { icon: 'arrow-right', text: T`Pfeil zeichnen`, run: () => startArrow(n.id) },
    { icon: 'copy', text: T`Kopieren`, run: () => act('note_copy', { note: n.id }, T`„${n.title}“ kopiert`) },
    { icon: 'list-checks', text: T`Auswählen`, sub: T`Um mehrere auf einmal zu ändern`, run: () => pick(n.id, render) },
    n.done ? { icon: 'archive', text: T`Ins Archiv`, run: () => act('notes_change', { notes: [n.id], archived: true }, T`„${n.title}“ liegt im Archiv`) } : null, { line: true },
    { icon: 'trash-2', text: n.also.length ? T`Von diesem Board nehmen` : T`Löschen`, sub: n.also.length ? T`Auf den anderen bleibt er hängen` : null, run: () => deleteNotes([n], T`„${n.title}“`, act) },
  ]);
}

function pickBoard(title, args) {
  const d = dialog(title, boardPicker(app.boards, { ...args, pick: async (b) => { d.close(); await args.pick(b); } }));
}
const linkBoard = (n) => pickBoard(T`„${n.title}“ mit einem Board verknüpfen`, { button: T`Verknüpfen`, none: T`Es gibt noch kein anderes Board.`,
  allowed: (b) => b.id !== board.id, pick: (b) => act('note_link_board', { note: n.id, board: b.id }, T`„${n.title}“ zeigt jetzt auf „${b.title}“`) });
const otherBoard = (n) => pickBoard(T`Auf ein anderes Board`, { button: T`Hierhin`, none: T`Es gibt kein anderes Board, das du bearbeiten darfst.`,
  allowed: (b) => b.id !== board.id && mayEdit(b) && b.id !== n.child?.id, pick: (b) => act('note_move', { note: n.id, board: b.id }, T`„${n.title}“ liegt jetzt auf „${b.title}“`) });

/** The same note on one more board. To take that back belongs over there. */
export function alsoOn(n, done) {
  pickBoard(T`„${n.title}“ auch auf ein anderes Board`, { button: T`Hierhin`, none: T`Es gibt kein anderes Board, das du bearbeiten darfst.`,
    allowed: (b) => b.id !== board.id && mayEdit(b) && b.id !== n.child?.id && !n.also.some((x) => x.board_id === b.id), pick: async (b) => {
      const made = await api('note_also', { note: n.id, board: b.id });
      toast(T`„${n.title}“ hängt jetzt auch auf „${b.title}“`, false, { text: T`Rückgängig`, run: async () => { await api('note_delete', { note: made.id }); await reload(); await done?.(); } });
      await reload();
      await done?.();
    } });
}

function limit(c) {
  ask(T`Höchstzahl der Zettel`, T`Höchstens so viele in „${c.title}“, leer hebt sie auf`, c.max_notes ? String(c.max_notes) : '', T`Speichern`, (n) => act('column_update', { column: c.id, max_notes: Number(n) || 0 }));
  const input = document.getElementById('ask');
  Object.assign(input, { type: 'number', min: 1, max: 999, required: false });
}

function columnMenu(anchor, c) {
  menu(anchor, [
    { icon: 'pencil', text: T`Umbenennen`, run: () => ask(T`Spalte umbenennen`, T`Titel`, c.title, T`Speichern`, (title) => act('column_update', { column: c.id, title })) },
    { icon: 'check', text: c.marks_done ? T`Nicht mehr für Erledigtes` : T`Spalte für Erledigtes`, sub: c.marks_done ? null : T`Erledigte Zettel wandern hierher`, run: () => act('column_update', { column: c.id, marks_done: !c.marks_done }) },
    { icon: 'list-checks', text: T`Höchstzahl`, sub: c.max_notes ? T`${c.max_notes} Zettel` : T`Die Spalte warnt, wenn es mehr werden`, run: () => limit(c) },
    c.marks_done ? { icon: 'archive', text: T`Alle ins Archiv`, run: () => act('board_archive', { board: board.id }, T`Erledigtes liegt im Archiv`) } : null,
    { line: true },
    { icon: 'trash-2', text: T`Spalte löschen`, sub: T`Die Zettel bleiben auf der Tafel`, run: () => act('column_delete', { column: c.id }, T`Spalte „${c.title}“ gelöscht`) },
  ]);
}

function fading() {
  const kinds = [[0, T`Nie`], [7, T`Nach 7 Tagen`], [14, T`Nach 14 Tagen`], [30, T`Nach 30 Tagen`], [90, T`Nach 90 Tagen`]];
  if (!kinds.some(([v]) => v === board.fade_after)) kinds.push([board.fade_after, T`Nach ${board.fade_after} Tagen`]);
  dialog(T`Zettel verblassen lassen`, h('div', { class: 'pb-cards' }, h('p', {}, T`Zettel, an denen länger nichts geschieht, verlieren nach und nach ihre Farbe. So siehst du, was liegen bleibt. Jede Änderung und jeder Kommentar frischt sie auf.`),
    h('div', { class: 'pb-row' }, h('div', {}, T`Verblassen`, h('small', {}, T`In drei Stufen, zum Beispiel nach 14, 28 und 42 Tagen`)), h('select', { class: 'select w-auto', 'aria-label': T`Verblassen`, onchange: async (e) => { await act('board_update', { board: board.id, fade_after: Number(e.target.value) }); } }, kinds.map(([v, t]) => h('option', { value: v, selected: v === board.fade_after }, t)))),
    h('p', { class: 'pb-hint' }, T`Zettel mit einer Fälligkeit, die noch kommt, erledigte und Zettel, hinter denen ein Board liegt, verblassen nicht.`)));
}
let waits = null;
const inbox = () => { waits = inboxDialog(board, { after: reload, undo: () => undo() }); };
const rules = () => rulesDialog(board, canEdit(), reload);
const paper = () => openPrint(board, narrow.matches);
const ai = () => aiDialog(board, { act, edit: canEdit(), admin: app.me.is_admin });
const hasAi = () => Boolean(board.ai && (canAsk(board) || (board.role === 'manage' && (board.ai.host || app.me.is_admin))));
export const split = (n) => splitDialog(board, n, act);
const fields = () => fieldsDialog(board, act);
const round = () => workshopDialog(board, act);
const vote = () => pollDialog(board, act);

function options(anchor) {
  const set = (arrangement) => act('board_update', { board: board.id, arrangement });
  const kinds = [['mixed', T`Gemischt`, T`Spalten und freie Zettel`], ['columns', T`Nur Spalten`, T`Jeder Zettel liegt in einer Spalte`], ['free', T`Nur frei`, T`Tafel ohne Spalten`]];
  menu(anchor, [
    ...(canEdit() ? [{ title: T`Anordnung` }, ...kinds.map(([v, text, sub]) => ({ text, sub, checked: board.arrangement === v, run: () => set(v) })), { line: true },
      { icon: 'pencil', text: T`Board umbenennen`, run: () => ask(T`Board umbenennen`, T`Titel`, board.title, T`Speichern`, (title) => act('board_update', { board: board.id, title })) }] : []),
    canEdit() && !board.poll?.running ? { icon: 'circle-check', text: T`Abstimmen`, sub: T`Punkte auf Zettel kleben`, run: vote } : null,
    canEdit() && !board.workshop ? { icon: 'alarm-clock', text: T`Runde mit Uhr`, sub: T`Auch mit verdeckten Zetteln`, run: round } : null,
    canEdit() ? { icon: 'text-cursor-input', text: T`Felder`, sub: board.fields.length ? board.fields.map((f) => f.name).join(', ') : T`Betrag, Stunden, Ort, mit Summe`, run: fields } : null,
    canEdit() || board.rules ? { icon: 'sliders-horizontal', text: T`Regeln`, sub: board.rules ? (board.rules === 1 ? T`Eine Regel` : T`${board.rules} Regeln`) : T`Was von selbst geschieht`, run: rules } : null,
    canEdit() ? { icon: 'palette', text: T`Verblassen`, sub: board.fade_after ? (board.fade_after === 1 ? T`Nach einem Tag ohne Änderung` : T`Nach ${board.fade_after} Tagen ohne Änderung`) : T`Zeigt, was liegen bleibt`, run: fading } : null,
    hasAi() ? { icon: 'sparkles', text: T`KI`, sub: canAsk(board) ? T`Zusammenfassen, aus Text Zettel machen` : T`Ausgeschaltet`, run: ai } : null,
    board.role === 'manage' ? { icon: 'code-xml', text: board.repo ? T`GitHub-Repo` : T`Mit GitHub-Repo verbinden`, sub: board.repo ? (board.repo.error ? T`Der Abgleich klappt gerade nicht` : board.repo.repo) : null, run: () => boardRepo(board, reload) } : null,
    board.role === 'manage' ? { icon: 'send', text: 'Webhooks', sub: T`Meldet Änderungen weiter`, run: () => hooksDialog(board) } : null,
    { icon: 'history', text: T`Verlauf`, run: showHistory },
    { icon: 'archive', text: T`Archiv`, sub: board.archived ? T`${board.archived} Zettel` : null, run: archive },
    board.template ? null : { icon: 'copy', text: T`Board kopieren`, sub: T`Mit allen Zetteln, wieder offen`, run: copy },
    canEdit() ? { icon: 'layout-template', text: board.template ? T`Ist keine Vorlage mehr` : T`Zur Vorlage machen`, sub: board.template ? null : T`Erscheint beim Anlegen neuer Boards`, run: () => act('board_update', { board: board.id, template: !board.template }) } : null,
    { icon: 'printer', text: T`Drucken`, sub: T`Auch als PDF`, run: paper },
    { icon: 'download', text: T`Exportieren`, sub: T`Mit Bildern und Unterboards`, run: () => location.assign(`/export/${board.id}`) },
    board.role === 'manage' ? { icon: 'trash-2', text: T`Board löschen`, run: () => confirmDialog(T`Board löschen`, T`„${board.title}“ kommt in den Papierkorb, mit allen Unterboards, die nur hier einen Platz haben. Dort kannst du es wiederherstellen.`, T`Board löschen`, async () => {
      const parent = parents().at(-1)?.href;
      await api('board_delete', { board: board.id });
      await loadBoards();
      go(parent || (home() ? `/board/${home().id}` : '/'));
    }) } : null,
  ]);
}

export function changeRow(c, after) {
  return h('li', {}, face({ name: c.account, kind: c.account_kind }, true), h('div', {}, c.summary, h('small', {}, `${c.account}, ${CHANNELS[c.channel] || c.channel}, ${timeText(c.at)}`), c.undone ? h('small', {}, T`zurückgenommen`) : null),
    c.undoable && (canEdit() || (board?.role === 'comment' && c.op.startsWith('comment_'))) ? h('button', { type: 'button', class: 'btn btn-xs', onclick: async () => { await undo(board.id, c.id); after?.(); } }, icon('undo-2', 'size-3'), T`Zurück`) : null);
}
async function showHistory() {
  const d = dialog(T`Verlauf`, h('ul', { class: 'pb-changes' }));
  const fill = async () => { const { changes } = await api('history', { board: board.id }); d.querySelector('ul').replaceChildren(...changes.map((c) => changeRow(c, fill))); };
  await fill();
}

async function share() {
  const manage = board.role === 'manage', body = h('div', {}), id = board.id, open = manage ? readLinks(id) : null, join = manage ? joinLinks(board) : null, mail = manage ? mailAddress(id) : null;
  const [accounts, groups] = manage ? await Promise.all([api('account_list').then((r) => r.accounts.filter((a) => !a.disabled)), api('group_list').then((r) => r.groups)]) : [[], []];
  dialog(T`„${board.title}“ teilen`, body, h('p', { class: 'pb-hint mt-4' }, T`Rechte gelten für das ganze Board, bei Person und Gruppe zählt das höhere. Neue Unterboards übernehmen sie, danach haben sie eigene.`), open?.el ?? '', join?.el ?? '', mail?.el ?? '');
  const fill = async () => {
    const shared = await api('member_list', { board: id });
    const after = () => { fill(); reload(); };
    const row = (key, m, picture, sub) => h('div', { class: 'pb-row' }, picture, h('div', {}, m.name, h('small', {}, sub)),
      manage ? [roleSelect(m.role, T`Recht für ${m.name}`, (role) => api('member_set', { board: id, [key]: m.id, role }).finally(after)),
        h('button', { type: 'button', class: 'btn btn-ghost btn-square btn-sm', 'aria-label': T`${m.name} das Recht nehmen`, onclick: () => api('member_remove', { board: id, [key]: m.id }).finally(after) }, icon('x'))]
        : h('span', { class: 'pb-hint' }, ROLES[m.role]));
    const left = { group: groups.filter((g) => !shared.groups.some((s) => s.id === g.id)), account: accounts.filter((a) => !shared.members.some((m) => m.id === a.id)) };
    const add = (title, key, name) => left[key].length ? h('optgroup', { label: title }, left[key].map((x) => h('option', { value: `${key} ${x.id}` }, name(x)))) : null;
    body.replaceChildren(
      ...shared.groups.map((g) => row('group', g, h('span', { class: 'pb-face is-single is-group', 'aria-hidden': 'true' }, icon('users')), g.people.length ? T`Gruppe: ${g.people.map((p) => p.name).join(', ')}` : T`Gruppe, noch ohne Mitglieder`)),
      ...shared.members.map((m) => row('account', m, face(m, true), m.kind === 'service' ? T`Dienst, eigenes Token` : T`Person`)),
      manage && (left.group.length || left.account.length) ? h('div', { class: 'pb-row' }, h('div', {}, h('select', { class: 'select w-full', 'aria-label': T`Person oder Gruppe hinzufügen`, onchange: (e) => { const [key, who] = e.target.value.split(' '); if (who) api('member_set', { board: id, [key]: who, role: 'edit' }).finally(after); } },
        h('option', { value: '' }, T`Person oder Gruppe hinzufügen`), add(T`Gruppen`, 'group', (g) => g.name), add(T`Personen und Dienste`, 'account', (a) => (a.kind === 'service' ? T`${a.name} (Dienst)` : a.name))))) : '');
    if (manage && accounts.length < 2 && !groups.length) body.append(h('p', { class: 'pb-hint' }, T`Personen und Gruppen legt die Verwaltung unter Einstellungen an.`));
  };
  await Promise.all([fill(), open?.fill(), join?.fill(), mail?.fill()]);
}

/** What the search field offers for the board that is open. */
export function boardCommands() {
  if (!board) return [];
  const edit = canEdit(), wide = !narrow.matches;
  return [
    edit ? { icon: 'undo-2', text: T`Rückgängig`, words: T`zurück undo`, run: () => undo() } : null,
    { icon: 'history', text: T`Verlauf`, words: T`änderungen`, run: showHistory },
    { icon: 'users', text: T`Teilen`, words: T`rechte freigeben lese-link mitmach-link qr-code mail`, run: share },
    { icon: 'archive', text: T`Archiv`, words: T`erledigte`, run: archive },
    edit || board.rules ? { icon: 'sliders-horizontal', text: T`Regeln`, words: T`automatik automatisch wenn dann`, run: rules } : null,
    edit ? { icon: 'palette', text: T`Zettel verblassen lassen`, words: T`alt liegen alterung grau`, run: fading } : null,
    edit && !free() ? { icon: 'table-2', text: T`Spalte anlegen`, words: T`neue spalte`, run: addColumn } : null,
    board.entries ? { icon: 'inbox', text: T`Eingang`, words: T`beiträge freigeben mitmachen`, run: inbox } : null,
    edit && wide && board.arrangement !== 'columns' ? { icon: 'pencil', text: T`Zeichnen`, words: T`stift malen freihand marker radierer`, run: () => { picked.clear(); startInk(); } } : null,
    edit && wide && board.arrangement !== 'columns' ? { icon: 'layout-grid', text: T`Bereich anlegen`, words: T`neuer bereich`, run: () => addZone() } : null,
    wide ? { icon: 'play', text: T`Präsentieren`, words: T`präsentation vorführen beamer zeigen`, run: show } : null,
    edit && !board.poll?.running ? { icon: 'circle-check', text: T`Abstimmung beginnen`, words: T`abstimmen punkte voting priorisieren`, run: vote } : null,
    hasAi() ? { icon: 'sparkles', text: T`KI`, words: T`zusammenfassen ki künstliche intelligenz protokoll text claude`, run: ai } : null,
    edit && !board.workshop ? { icon: 'alarm-clock', text: T`Runde mit Uhr beginnen`, words: T`workshop timer uhr verdeckt zeit retro brainstorming`, run: round } : null,
    edit ? { icon: 'text-cursor-input', text: T`Felder`, words: T`eigene felder betrag summe kosten stunden zahl`, run: fields } : null,
    { icon: 'printer', text: T`Board drucken`, words: T`pdf papier ausschneiden liste`, run: paper },
    board.role === 'manage' ? { icon: 'send', text: 'Webhooks', words: T`n8n automatik dienst melden`, run: () => hooksDialog(board) } : null,
    { icon: 'download', text: T`Board exportieren`, words: T`zip markdown json`, run: () => location.assign(`/export/${board.id}`) },
  ].filter(Boolean);
}
