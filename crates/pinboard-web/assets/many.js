// For boards with many notes: choosing several, filtering, tags, notes that
// come again, templates and the archive.
import { T, LANG } from './i18n.js';
import { ways } from './tidy.js';
import { importDialog } from './import.js';
import { h, icon, noteIcon, api, toast, menu, closeMenu, dialog, ask, face, dateText, timeText, COLORS } from './ui.js';
import { boardPoint } from './view.js';
import { app } from './app.js';

// ---- filter: only for this page, and for one board at a time
const empty = () => ({ tags: new Set(), who: new Set(), colors: new Set(), open: false });
let filter = empty(), filtered = null;

/** Another board starts without a filter. */
export function useBoard(id) {
  if (filtered === id) return;
  filtered = id;
  filter = empty();
  picked.clear();
}
const isFiltering = () => filter.open || filter.tags.size + filter.who.size + filter.colors.size > 0;
/** Within a group one match is enough, between the groups all must match. */
export const passes = (n) => (!filter.open || !n.done)
  && (!filter.tags.size || n.tags.some((t) => filter.tags.has(t)))
  && (!filter.who.size || (filter.who.has('') && !n.assignee) || [n.assignee, ...n.helpers].some((p) => p && filter.who.has(p.id)))
  && (!filter.colors.size || filter.colors.has(n.color));

const sorted = (all) => [...all].sort((a, b) => a.localeCompare(b, LANG));
export const boardTags = (board) => sorted(new Set(board.notes.flatMap((n) => n.tags)));

export function filterButton(board, redraw) {
  const run = (e) => {
    const box = (text, set, key, front) => h('label', { class: 'pb-filter-row' }, h('input', { type: 'checkbox', class: 'checkbox checkbox-sm', checked: set.has(key), onchange: (x) => { if (x.target.checked) set.add(key); else set.delete(key); redraw(); } }), front, h('span', {}, text));
    const tags = boardTags(board), people = new Map(board.notes.flatMap((n) => [n.assignee, ...n.helpers]).filter((p) => p?.id).map((p) => [p.id, p])), colors = Object.entries(COLORS).filter(([c]) => board.notes.some((n) => n.color === c));
    menu(e.currentTarget, [{ node: h('div', { class: 'pb-filter' },
      h('label', { class: 'pb-filter-row' }, h('input', { type: 'checkbox', class: 'checkbox checkbox-sm', checked: filter.open, onchange: (x) => { filter.open = x.target.checked; redraw(); } }), h('span', {}, T`Nur offene`)),
      tags.length ? [h('div', { class: 'pb-menu-title' }, T`Schlagworte`), tags.map((t) => box(t, filter.tags, t))] : null,
      people.size ? [h('div', { class: 'pb-menu-title' }, T`Zuständig oder Helfer`), [...people.values()].map((p) => box(p.name, filter.who, p.id, face(p, true))), box(T`Niemand`, filter.who, '')] : null,
      colors.length > 1 ? [h('div', { class: 'pb-menu-title' }, T`Farbe`), colors.map(([c, t]) => box(t, filter.colors, c, h('i', { class: 'pb-dot', 'data-swatch': c, 'aria-hidden': 'true' })))] : null) }]);
  };
  return h('button', { type: 'button', class: `btn btn-sm${isFiltering() ? ' pb-on' : ''}`, 'aria-haspopup': 'menu', 'data-menu': 'filter', onclick: run }, icon('filter'), T`Filtern`);
}
/** What is hidden right now, and the way back. */
export function filterChip(board, redraw) {
  if (!isFiltering()) return null;
  return h('button', { type: 'button', class: 'btn btn-sm pb-on', title: T`Filter aufheben`, onclick: () => { filter = empty(); redraw(); } }, T`${board.notes.filter(passes).length} von ${board.notes.length} Zetteln`, icon('x'));
}

// ---- deleting
/** Deletes notes. If there are boards behind them, it asks what becomes of
    those: without their note they would stand about without a place.
    `act` runs an operation with what to say afterwards. */
export async function deleteNotes(notes, word, act) {
  const mine = notes.filter((n) => n.child?.accessible && app.boards.find((b) => b.id === n.child.id)?.role === 'manage');
  const run = (boards) => (notes.length === 1 ? act('note_delete', { note: notes[0].id, with_board: boards }, T`${word} gelöscht`) : act('notes_delete', { notes: notes.map((n) => n.id), with_boards: boards }, T`${word} gelöscht`));
  if (!mine.length) return run(false);
  const one = mine.length === 1 ? mine[0].child : null, sum = one?.total;
  const text = one ? T`Hinter ${notes.length === 1 ? T`diesem Zettel` : T`„${one.title}“`} liegt ein Board${sum ? T` mit ${sum === 1 ? T`einem Zettel` : T`${sum} Zetteln`}` : ''}.` : T`Hinter ${mine.length} davon liegen Boards.`;
  const d = dialog(T`${word} löschen`, h('p', {}, text, ' ', one ? T`Soll es mit in den Papierkorb? Sonst bleibt es ohne Platz in der Seitenleiste stehen.` : T`Sollen sie mit in den Papierkorb? Sonst bleiben sie ohne Platz in der Seitenleiste stehen.`),
    h('div', { class: 'pb-actions mt-4' }, h('button', { type: 'button', class: 'btn', onclick: () => d.close() }, T`Abbrechen`), h('span', { class: 'flex-1' }),
      h('button', { type: 'button', class: 'btn', onclick: async () => { d.close(); await run(false); } }, notes.length === 1 ? T`Nur den Zettel` : T`Nur die Zettel`),
      h('button', { type: 'button', class: 'btn btn-error', onclick: async () => { d.close(); await run(true); } }, one ? T`Mit Board löschen` : T`Mit Boards löschen`)));
}

// ---- several notes at once
export const picked = new Set();
export const isPicked = (id) => picked.has(id);

/** Forgets what is not there or not visible any more. */
export function keepPicked(board) {
  for (const id of picked) if (!board.notes.some((n) => n.id === id && passes(n))) picked.delete(id);
}
export function pick(id, redraw) {
  if (!picked.delete(id)) picked.add(id);
  redraw();
}

/** The bar that takes the place of the tools while notes are chosen. */
export function pickBar(board, { act, redraw, swatches, pickBoard, frame, tidy }) {
  const notes = board.notes.filter((n) => picked.has(n.id)), ids = notes.map((n) => n.id), n = ids.length;
  const word = n === 1 ? T`Ein Zettel` : T`${n} Zettel`;
  const change = (args, text, keep = true) => { closeMenu(); if (!keep) picked.clear(); return act('notes_change', { notes: ids, ...args }, `${word}: ${text}`); };
  const done = notes.every((x) => x.done);
  const button = (name, text, run, extra = {}) => h('button', { type: 'button', class: 'btn btn-ghost btn-sm', 'aria-label': text, onclick: run, ...extra }, icon(name), h('span', { class: 'pb-pick-word' }, text));
  const opens = { 'aria-haspopup': 'menu' };
  const more = (e) => menu(e.currentTarget, [
    { icon: 'folder', text: T`Auf ein anderes Board`, run: () => pickBoard(word, (b) => change({ board: b.id }, T`jetzt auf „${b.title}“`, false)) },
    frame && board.arrangement !== 'columns' && notes.some((x) => board.arrangement === 'free' || !x.column_id) ? { icon: 'layout-grid', text: T`Bereich darum legen`, run: () => frame(notes.filter((x) => board.arrangement === 'free' || !x.column_id).map((x) => x.id)) } : null,
    ...(tidy && board.arrangement !== 'columns' && n > 1 && notes.every((x) => board.arrangement === 'free' || !x.column_id) ? [{ line: true }, ...ways(board, act, { notes: ids }), { line: true }] : []),
    done ? { icon: 'archive', text: T`Ins Archiv`, run: () => change({ archived: true }, T`im Archiv`, false) } : null,
    { icon: 'list-checks', text: T`Alle auswählen`, run: () => { board.notes.filter(passes).forEach((x) => picked.add(x.id)); redraw(); } },
    { line: true },
    { icon: 'trash-2', text: T`Löschen`, run: () => deleteNotes(notes, word, (...a) => { picked.clear(); return act(...a); }) },
  ]);
  return h('div', { class: 'pb-tools pb-pick-bar', role: 'toolbar', 'aria-label': T`${word} ausgewählt` },
    h('strong', { class: 'pb-pick-count', role: 'status' }, T`${n} ausgewählt`),
    button(done ? 'rotate-ccw' : 'check', done ? T`Wieder öffnen` : T`Erledigt`, () => change({ done: !done }, done ? T`wieder offen` : T`erledigt`)),
    board.arrangement === 'free' || !board.columns.length ? null : button('arrow-right', T`Spalte`, (e) => menu(e.currentTarget, board.columns.map((c) => ({ icon: 'arrow-right', text: c.title, run: () => change({ column: c.id }, T`in „${c.title}“`) }))), opens),
    button('palette', T`Farbe`, (e) => menu(e.currentTarget, [{ node: swatches(null, (color) => change({ color }, T`neue Farbe`)) }]), opens),
    button('tag', T`Schlagwort`, () => tagDialog(board, notes, change)),
    button('user', T`Zuständig`, (e) => menu(e.currentTarget, [...board.members.map((m) => ({ icon: 'user', text: m.name, run: () => change({ assignee: m.id }, m.name) })), { line: true }, { icon: 'x', text: T`Niemand`, run: () => change({ assignee: '' }, T`niemand zuständig`) }]), opens),
    button('calendar', T`Fällig`, () => {
      const input = h('input', { type: 'date', class: 'input w-full', id: 'many-due' });
      const d = dialog(T`Fällig`, h('form', { class: 'pb-cards', onsubmit: async (e) => { e.preventDefault(); await change({ due: input.value }, input.value ? T`fällig ${dateText(input.value)}` : T`ohne Datum`); d.close(); } },
        h('div', { class: 'fieldset' }, h('label', { class: 'fieldset-legend', for: 'many-due' }, T`Datum für ${word}`), input, h('p', { class: 'label' }, T`Leer nimmt das Datum weg.`)),
        h('div', { class: 'pb-actions' }, h('span', { class: 'flex-1' }), h('button', { type: 'submit', class: 'btn btn-primary' }, T`Übernehmen`))));
    }),
    h('button', { type: 'button', class: 'btn btn-ghost btn-square btn-sm', 'aria-label': T`Weitere Aktionen`, 'aria-haspopup': 'menu', onclick: more }, icon('ellipsis')),
    h('button', { type: 'button', class: 'btn btn-ghost btn-square btn-sm', 'aria-label': T`Auswahl aufheben`, title: T`Auswahl aufheben (Esc)`, onclick: () => { picked.clear(); redraw(); } }, icon('x')));
}

function tagDialog(board, notes, change) {
  const all = new Map(boardTags(board).map((t) => [t, notes.filter((n) => n.tags.includes(t)).length]));
  const add = new Set(), gone = new Set();
  const input = h('input', { class: 'input w-full', id: 'many-tag', maxlength: 40, autocomplete: 'off', placeholder: T`Neues Schlagwort` });
  const row = (t, count) => {
    const box = h('input', { type: 'checkbox', class: 'checkbox checkbox-sm', checked: count === notes.length, onchange: () => { add.delete(t); gone.delete(t); (box.checked ? add : gone).add(t); } });
    // Some have it and some not: it stays so until somebody decides.
    box.indeterminate = count > 0 && count < notes.length;
    return h('label', { class: 'pb-filter-row' }, box, h('span', {}, t));
  };
  const d = dialog(T`Schlagworte`, h('form', { class: 'pb-cards', onsubmit: async (e) => {
    e.preventDefault();
    input.value.split(',').map((t) => t.trim()).filter(Boolean).forEach((t) => add.add(t));
    if (add.size || gone.size) await change({ add_tags: [...add], remove_tags: [...gone] }, T`Schlagworte geändert`);
    d.close();
  } }, h('div', {}, [...all].map(([t, count]) => row(t, count))), h('label', { class: 'sr-only', for: 'many-tag' }, T`Neues Schlagwort`), input,
  h('div', { class: 'pb-actions' }, h('span', { class: 'flex-1' }), h('button', { type: 'submit', class: 'btn btn-primary' }, T`Übernehmen`))));
  input.focus();
}

/** Shift and a drag over the background: all notes the frame touches. */
export function lasso(surface, redraw) {
  surface.addEventListener('pointerdown', (e) => {
    if (!e.shiftKey || e.button || e.pointerType === 'touch' || e.target.closest('.pb-note, button, a')) return;
    e.preventDefault();
    e.stopImmediatePropagation();
    const frame = h('div', { class: 'pb-lasso', 'aria-hidden': 'true' });
    document.body.append(frame);
    const area = (ev) => ({ left: Math.min(e.clientX, ev.clientX), top: Math.min(e.clientY, ev.clientY), right: Math.max(e.clientX, ev.clientX), bottom: Math.max(e.clientY, ev.clientY) });
    const inside = (r) => [...surface.querySelectorAll('.pb-note')].filter((el) => { const b = el.getBoundingClientRect(); return b.left < r.right && b.right > r.left && b.top < r.bottom && b.bottom > r.top; });
    const move = (ev) => {
      const r = area(ev);
      Object.assign(frame.style, { left: `${r.left}px`, top: `${r.top}px`, width: `${r.right - r.left}px`, height: `${r.bottom - r.top}px` });
      const hit = new Set(inside(r));
      surface.querySelectorAll('.pb-note').forEach((el) => el.classList.toggle('is-picked', hit.has(el) || picked.has(Number(el.dataset.id))));
    };
    const end = (ev) => {
      removeEventListener('pointermove', move);
      removeEventListener('pointerup', end);
      removeEventListener('pointercancel', end);
      frame.remove();
      if (ev.type === 'pointerup') inside(area(ev)).forEach((el) => picked.add(Number(el.dataset.id)));
      redraw();
    };
    addEventListener('pointermove', move);
    addEventListener('pointerup', end);
    addEventListener('pointercancel', end);
  }, { capture: true });
}

/** Where the chosen notes land when one of them is dropped: they keep their
    places to each other. */
export function placesAround(id, spot) {
  const place = (el) => { el.style.transform = 'none'; const r = el.getBoundingClientRect(); el.style.transform = ''; return boardPoint(r.left, r.top); };
  const all = [...document.querySelectorAll('.pb-note')].filter((el) => picked.has(Number(el.dataset.id)) && Number(el.dataset.id) !== id);
  return (from) => [{ note: id, ...round(spot()) }, ...all.map((el) => { const p = place(el), s = spot(); return { note: Number(el.dataset.id), ...round({ x: p.x + s.x - from.x, y: p.y + s.y - from.y }) }; })];
}
const round = (p) => ({ x: Math.round(p.x), y: Math.round(p.y) });

// ---- one note: tags and when it comes again
export const tagChips = (n) => (n.tags.length ? h('div', { class: 'pb-tags' }, n.tags.map((t) => h('span', { class: 'pb-tag' }, t))) : null);

export function tagEditor(note, board, change) {
  const input = h('input', { class: 'input input-sm pb-tag-input', list: 'pb-tags', maxlength: 40, 'aria-label': T`Schlagwort hinzufügen`, placeholder: T`Hinzufügen`, autocomplete: 'off' });
  const add = async () => {
    const more = input.value.split(',').map((t) => t.trim()).filter(Boolean);
    if (!more.length) return;
    input.value = '';
    await change({ tags: [...note.tags, ...more] });
    document.querySelector('.pb-tag-input')?.focus();
  };
  input.addEventListener('keydown', (e) => { if (e.key === 'Enter' || e.key === ',') { e.preventDefault(); add(); } });
  input.addEventListener('change', add);
  return h('div', { class: 'pb-tag-editor' }, note.tags.map((t) => h('span', { class: 'pb-tag' }, t,
    h('button', { type: 'button', 'aria-label': T`Schlagwort „${t}“ entfernen`, onclick: () => change({ tags: note.tags.filter((x) => x !== t) }) }, icon('x', 'size-3')))), input,
  h('datalist', { id: 'pb-tags' }, (board ? boardTags(board) : []).filter((t) => !note.tags.includes(t)).map((t) => h('option', { value: t }))));
}

const RULES = { '': T`Nicht`, day: T`Jeden Tag`, weekday: T`Montag bis Freitag`, week: T`Jede Woche`, '2 week': T`Alle 2 Wochen`, month: T`Jeden Monat`, '3 month': T`Alle 3 Monate`, year: T`Jedes Jahr` };
const PLURAL = { day: T`Tage`, week: T`Wochen`, month: T`Monate`, year: T`Jahre` };
export const ruleText = (rule) => RULES[rule] || rule.replace(/^(\d+) (\w+)$/, (_, n, unit) => T`Alle ${n} ${PLURAL[unit]}`);
export const repeatSelect = (note, change) => h('select', { class: 'select w-auto', 'aria-label': T`Wiederholen`, onchange: (e) => change({ repeat: e.target.value }) },
  [...new Set([...Object.keys(RULES), note.repeat || ''])].map((r) => h('option', { value: r, selected: r === (note.repeat || '') }, ruleText(r))));

// ---- a reminder before the time
const REMIND = [[-1, T`Nicht`], [0, T`Zur Uhrzeit`], [5, T`5 Minuten vorher`], [15, T`15 Minuten vorher`], [30, T`30 Minuten vorher`], [60, T`1 Stunde vorher`], [120, T`2 Stunden vorher`], [1440, T`1 Tag vorher`], [10080, T`1 Woche vorher`]];
export const remindText = (m) => REMIND.find(([v]) => v === m)?.[1] || T`${m} Minuten vorher`;
export const remindSelect = (note, change) => { const now = note.remind ?? -1; return h('select', { class: 'select w-auto', 'aria-label': T`Erinnern`, onchange: (e) => change({ remind: Number(e.target.value) }) },
  [...new Set([...REMIND.map(([v]) => v), now])].map((m) => h('option', { value: m, selected: m === now }, remindText(m)))); };

// ---- templates
/** Asks for a new board, empty or from a template. `parent`: a note for it
    lies there afterwards. */
export function newBoardDialog(boards, parent, made, spot = {}) {
  const title = h('input', { class: 'input w-full', id: 'nb-title', required: true, maxlength: 120 });
  const templates = boards.filter((b) => b.template);
  const kinds = [['mixed', T`Gemischt`, T`Spalten und freie Zettel`], ['columns', T`Nur Spalten`, T`Jeder Zettel liegt in einer Spalte`], ['free', T`Nur frei`, T`Tafel ohne Spalten`]];
  const order = h('fieldset', { class: 'pb-cards' }, h('legend', { class: 'pb-side-title' }, T`Anordnung`), kinds.map(([v, t, s], i) =>
    h('label', { class: 'flex gap-3' }, h('input', { type: 'radio', class: 'radio radio-sm', name: 'kind', value: v, checked: i === 0 }), h('span', {}, t, h('small', { class: 'pb-hint block' }, s)))));
  const from = h('select', { class: 'select w-full', id: 'nb-from', onchange: () => { order.hidden = Boolean(from.value); } }, h('option', { value: '' }, T`Leeres Board`), templates.map((b) => h('option', { value: b.id }, b.title)));
  const d = dialog(T`Board anlegen`, h('form', { class: 'pb-cards', onsubmit: async (e) => {
    e.preventDefault();
    const to = parent ? { parent, ...spot } : {};
    const board = from.value ? await api('board_copy', { board: from.value, title: title.value, ...to }) : await api('board_create', { title: title.value, arrangement: new FormData(e.target).get('kind'), ...to });
    d.close();
    await made(board);
  } },
  h('div', { class: 'fieldset' }, h('label', { class: 'fieldset-legend', for: 'nb-title' }, T`Titel`), title),
  templates.length ? h('div', { class: 'fieldset' }, h('label', { class: 'fieldset-legend', for: 'nb-from' }, T`Vorlage`), from) : null, order,
  h('div', { class: 'pb-actions' }, h('button', { type: 'button', class: 'btn btn-ghost', onclick: () => { d.close(); importDialog(parent, made); } }, icon('upload'), T`Aus Datei importieren`), h('span', { class: 'flex-1' }), h('button', { type: 'submit', class: 'btn btn-primary' }, T`Board anlegen`))));
  title.focus();
}
export const copyBoard = (board, parent, made) => ask(board.template ? T`Neues Board aus der Vorlage` : T`Board kopieren`, T`Titel`, board.template ? '' : T`${board.title} (Kopie)`.slice(0, 120), T`Anlegen`, async (title) => made(await api('board_copy', { board: board.id, title, ...(parent ? { parent } : {}) })));

// ---- the archive
export function archiveDialog(board, edit, open, again) {
  const list = h('div', {}), now = { after: board.archive_after };
  let turn = 0;
  const fill = async () => {
    const mine = ++turn, { notes } = await api('archive_list', { board: board.id, query: find.value });
    if (mine !== turn) return;
    list.replaceChildren(...(notes.length ? notes.map((n) => h('div', { class: 'pb-row' }, h('i', { class: 'pb-dot', 'data-swatch': n.color, 'aria-hidden': 'true' }),
      h('div', {}, h('button', { type: 'button', class: 'pb-link', onclick: () => { d.close(); open(n.id); } }, n.title), h('small', {}, [T`erledigt ${timeText(n.done_at)}`, ...n.tags].join(', '))),
      edit ? h('button', { type: 'button', class: 'btn btn-sm', onclick: async () => { await api('notes_change', { notes: [n.id], archived: false }); await fill(); again(); } }, T`Zurückholen`) : null))
      : [h('p', { class: 'pb-hint' }, find.value ? T`Nichts gefunden.` : T`Das Archiv ist leer.`)]));
  };
  const find = h('input', { type: 'search', class: 'input w-full', placeholder: T`Im Archiv suchen`, 'aria-label': T`Im Archiv suchen`, oninput: fill });
  const days = [[0, T`Nicht von selbst`], [1, T`Nach einem Tag`], [7, T`Nach 7 Tagen`], [14, T`Nach 14 Tagen`], [30, T`Nach 30 Tagen`], [90, T`Nach 90 Tagen`]];
  if (!days.some(([v]) => v === now.after)) days.push([now.after, T`Nach ${now.after} Tagen`]);
  const d = dialog(T`Archiv von „${board.title}“`, h('div', { class: 'pb-cards' },
    edit ? h('div', { class: 'pb-row' }, h('div', {}, T`Erledigtes wegräumen`, h('small', {}, T`Nachts. Es zählt weiter zum Fortschritt.`)),
      h('select', { class: 'select w-auto', 'aria-label': T`Erledigtes wegräumen`, onchange: async (e) => { await api('board_update', { board: board.id, archive_after: Number(e.target.value) }); toast(T`Gespeichert`); again(); } }, days.map(([v, t]) => h('option', { value: v, selected: v === now.after }, t)))) : null,
    find, list));
  fill();
}
