// For boards with many notes: choosing several, filtering, tags, notes that
// come again, templates and the archive.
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

const sorted = (all) => [...all].sort((a, b) => a.localeCompare(b, 'de'));
export const boardTags = (board) => sorted(new Set(board.notes.flatMap((n) => n.tags)));

export function filterButton(board, redraw) {
  const run = (e) => {
    const box = (text, set, key, front) => h('label', { class: 'pb-filter-row' }, h('input', { type: 'checkbox', class: 'checkbox checkbox-sm', checked: set.has(key), onchange: (x) => { if (x.target.checked) set.add(key); else set.delete(key); redraw(); } }), front, h('span', {}, text));
    const tags = boardTags(board), people = new Map(board.notes.flatMap((n) => [n.assignee, ...n.helpers]).filter((p) => p?.id).map((p) => [p.id, p])), colors = Object.entries(COLORS).filter(([c]) => board.notes.some((n) => n.color === c));
    menu(e.currentTarget, [{ node: h('div', { class: 'pb-filter' },
      h('label', { class: 'pb-filter-row' }, h('input', { type: 'checkbox', class: 'checkbox checkbox-sm', checked: filter.open, onchange: (x) => { filter.open = x.target.checked; redraw(); } }), h('span', {}, 'Nur offene')),
      tags.length ? [h('div', { class: 'pb-menu-title' }, 'Schlagworte'), tags.map((t) => box(t, filter.tags, t))] : null,
      people.size ? [h('div', { class: 'pb-menu-title' }, 'Zuständig oder Helfer'), [...people.values()].map((p) => box(p.name, filter.who, p.id, face(p, true))), box('Niemand', filter.who, '')] : null,
      colors.length > 1 ? [h('div', { class: 'pb-menu-title' }, 'Farbe'), colors.map(([c, t]) => box(t, filter.colors, c, h('i', { class: 'pb-dot', 'data-swatch': c, 'aria-hidden': 'true' })))] : null) }]);
  };
  return h('button', { type: 'button', class: `btn btn-sm${isFiltering() ? ' pb-on' : ''}`, 'aria-haspopup': 'menu', 'data-menu': 'filter', onclick: run }, icon('filter'), 'Filtern');
}
/** What is hidden right now, and the way back. */
export function filterChip(board, redraw) {
  if (!isFiltering()) return null;
  return h('button', { type: 'button', class: 'btn btn-sm pb-on', title: 'Filter aufheben', onclick: () => { filter = empty(); redraw(); } }, `${board.notes.filter(passes).length} von ${board.notes.length} Zetteln`, icon('x'));
}

// ---- deleting
/** Deletes notes. If there are boards behind them, it asks what becomes of
    those: without their note they would stand about without a place.
    `act` runs an operation with what to say afterwards. */
export async function deleteNotes(notes, word, act) {
  const mine = notes.filter((n) => n.child?.accessible && app.boards.find((b) => b.id === n.child.id)?.role === 'manage');
  const run = (boards) => (notes.length === 1 ? act('note_delete', { note: notes[0].id, with_board: boards }, `${word} gelöscht`) : act('notes_delete', { notes: notes.map((n) => n.id), with_boards: boards }, `${word} gelöscht`));
  if (!mine.length) return run(false);
  const one = mine.length === 1 ? mine[0].child : null, sum = one?.total;
  const text = one ? `Hinter ${notes.length === 1 ? 'diesem Zettel' : `„${one.title}“`} liegt ein Board${sum ? ` mit ${sum === 1 ? 'einem Zettel' : `${sum} Zetteln`}` : ''}.` : `Hinter ${mine.length} davon liegen Boards.`;
  const d = dialog(`${word} löschen`, h('p', {}, text, ' ', one ? 'Soll es mit in den Papierkorb? Sonst bleibt es ohne Platz in der Seitenleiste stehen.' : 'Sollen sie mit in den Papierkorb? Sonst bleiben sie ohne Platz in der Seitenleiste stehen.'),
    h('div', { class: 'pb-actions mt-4' }, h('button', { type: 'button', class: 'btn', onclick: () => d.close() }, 'Abbrechen'), h('span', { class: 'flex-1' }),
      h('button', { type: 'button', class: 'btn', onclick: async () => { d.close(); await run(false); } }, notes.length === 1 ? 'Nur den Zettel' : 'Nur die Zettel'),
      h('button', { type: 'button', class: 'btn btn-error', onclick: async () => { d.close(); await run(true); } }, one ? 'Mit Board löschen' : 'Mit Boards löschen')));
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
  const word = n === 1 ? 'Ein Zettel' : `${n} Zettel`;
  const change = (args, text, keep = true) => { closeMenu(); if (!keep) picked.clear(); return act('notes_change', { notes: ids, ...args }, `${word}: ${text}`); };
  const done = notes.every((x) => x.done);
  const button = (name, text, run, extra = {}) => h('button', { type: 'button', class: 'btn btn-ghost btn-sm', 'aria-label': text, onclick: run, ...extra }, icon(name), h('span', { class: 'pb-pick-word' }, text));
  const opens = { 'aria-haspopup': 'menu' };
  const more = (e) => menu(e.currentTarget, [
    { icon: 'folder', text: 'Auf ein anderes Board', run: () => pickBoard(word, (b) => change({ board: b.id }, `jetzt auf „${b.title}“`, false)) },
    frame && board.arrangement !== 'columns' && notes.some((x) => board.arrangement === 'free' || !x.column_id) ? { icon: 'layout-grid', text: 'Bereich darum legen', run: () => frame(notes.filter((x) => board.arrangement === 'free' || !x.column_id).map((x) => x.id)) } : null,
    ...(tidy && board.arrangement !== 'columns' && n > 1 && notes.every((x) => board.arrangement === 'free' || !x.column_id) ? [{ line: true }, ...ways(board, act, { notes: ids }), { line: true }] : []),
    done ? { icon: 'archive', text: 'Ins Archiv', run: () => change({ archived: true }, 'im Archiv', false) } : null,
    { icon: 'list-checks', text: 'Alle auswählen', run: () => { board.notes.filter(passes).forEach((x) => picked.add(x.id)); redraw(); } },
    { line: true },
    { icon: 'trash-2', text: 'Löschen', run: () => deleteNotes(notes, word, (...a) => { picked.clear(); return act(...a); }) },
  ]);
  return h('div', { class: 'pb-tools pb-pick-bar', role: 'toolbar', 'aria-label': `${word} ausgewählt` },
    h('strong', { class: 'pb-pick-count', role: 'status' }, `${n} ausgewählt`),
    button(done ? 'rotate-ccw' : 'check', done ? 'Wieder öffnen' : 'Erledigt', () => change({ done: !done }, done ? 'wieder offen' : 'erledigt')),
    board.arrangement === 'free' || !board.columns.length ? null : button('arrow-right', 'Spalte', (e) => menu(e.currentTarget, board.columns.map((c) => ({ icon: 'arrow-right', text: c.title, run: () => change({ column: c.id }, `in „${c.title}“`) }))), opens),
    button('palette', 'Farbe', (e) => menu(e.currentTarget, [{ node: swatches(null, (color) => change({ color }, 'neue Farbe')) }]), opens),
    button('tag', 'Schlagwort', () => tagDialog(board, notes, change)),
    button('user', 'Zuständig', (e) => menu(e.currentTarget, [...board.members.map((m) => ({ icon: 'user', text: m.name, run: () => change({ assignee: m.id }, m.name) })), { line: true }, { icon: 'x', text: 'Niemand', run: () => change({ assignee: '' }, 'niemand zuständig') }]), opens),
    button('calendar', 'Fällig', () => {
      const input = h('input', { type: 'date', class: 'input w-full', id: 'many-due' });
      const d = dialog('Fällig', h('form', { class: 'pb-cards', onsubmit: async (e) => { e.preventDefault(); await change({ due: input.value }, input.value ? `fällig ${dateText(input.value)}` : 'ohne Datum'); d.close(); } },
        h('div', { class: 'fieldset' }, h('label', { class: 'fieldset-legend', for: 'many-due' }, `Datum für ${word}`), input, h('p', { class: 'label' }, 'Leer nimmt das Datum weg.')),
        h('div', { class: 'pb-actions' }, h('span', { class: 'flex-1' }), h('button', { type: 'submit', class: 'btn btn-primary' }, 'Übernehmen'))));
    }),
    h('button', { type: 'button', class: 'btn btn-ghost btn-square btn-sm', 'aria-label': 'Weitere Aktionen', 'aria-haspopup': 'menu', onclick: more }, icon('ellipsis')),
    h('button', { type: 'button', class: 'btn btn-ghost btn-square btn-sm', 'aria-label': 'Auswahl aufheben', title: 'Auswahl aufheben (Esc)', onclick: () => { picked.clear(); redraw(); } }, icon('x')));
}

function tagDialog(board, notes, change) {
  const all = new Map(boardTags(board).map((t) => [t, notes.filter((n) => n.tags.includes(t)).length]));
  const add = new Set(), gone = new Set();
  const input = h('input', { class: 'input w-full', id: 'many-tag', maxlength: 40, autocomplete: 'off', placeholder: 'Neues Schlagwort' });
  const row = (t, count) => {
    const box = h('input', { type: 'checkbox', class: 'checkbox checkbox-sm', checked: count === notes.length, onchange: () => { add.delete(t); gone.delete(t); (box.checked ? add : gone).add(t); } });
    // Some have it and some not: it stays so until somebody decides.
    box.indeterminate = count > 0 && count < notes.length;
    return h('label', { class: 'pb-filter-row' }, box, h('span', {}, t));
  };
  const d = dialog('Schlagworte', h('form', { class: 'pb-cards', onsubmit: async (e) => {
    e.preventDefault();
    input.value.split(',').map((t) => t.trim()).filter(Boolean).forEach((t) => add.add(t));
    if (add.size || gone.size) await change({ add_tags: [...add], remove_tags: [...gone] }, 'Schlagworte geändert');
    d.close();
  } }, h('div', {}, [...all].map(([t, count]) => row(t, count))), h('label', { class: 'sr-only', for: 'many-tag' }, 'Neues Schlagwort'), input,
  h('div', { class: 'pb-actions' }, h('span', { class: 'flex-1' }), h('button', { type: 'submit', class: 'btn btn-primary' }, 'Übernehmen'))));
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
  const input = h('input', { class: 'input input-sm pb-tag-input', list: 'pb-tags', maxlength: 40, 'aria-label': 'Schlagwort hinzufügen', placeholder: 'Hinzufügen', autocomplete: 'off' });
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
    h('button', { type: 'button', 'aria-label': `Schlagwort „${t}“ entfernen`, onclick: () => change({ tags: note.tags.filter((x) => x !== t) }) }, icon('x', 'size-3')))), input,
  h('datalist', { id: 'pb-tags' }, (board ? boardTags(board) : []).filter((t) => !note.tags.includes(t)).map((t) => h('option', { value: t }))));
}

const RULES = { '': 'Nicht', day: 'Jeden Tag', weekday: 'Montag bis Freitag', week: 'Jede Woche', '2 week': 'Alle 2 Wochen', month: 'Jeden Monat', '3 month': 'Alle 3 Monate', year: 'Jedes Jahr' };
const PLURAL = { day: 'Tage', week: 'Wochen', month: 'Monate', year: 'Jahre' };
export const ruleText = (rule) => RULES[rule] || rule.replace(/^(\d+) (\w+)$/, (_, n, unit) => `Alle ${n} ${PLURAL[unit]}`);
export const repeatSelect = (note, change) => h('select', { class: 'select w-auto', 'aria-label': 'Wiederholen', onchange: (e) => change({ repeat: e.target.value }) },
  [...new Set([...Object.keys(RULES), note.repeat || ''])].map((r) => h('option', { value: r, selected: r === (note.repeat || '') }, ruleText(r))));

// ---- a reminder before the time
const REMIND = [[-1, 'Nicht'], [0, 'Zur Uhrzeit'], [5, '5 Minuten vorher'], [15, '15 Minuten vorher'], [30, '30 Minuten vorher'], [60, '1 Stunde vorher'], [120, '2 Stunden vorher'], [1440, '1 Tag vorher'], [10080, '1 Woche vorher']];
export const remindText = (m) => REMIND.find(([v]) => v === m)?.[1] || `${m} Minuten vorher`;
export const remindSelect = (note, change) => { const now = note.remind ?? -1; return h('select', { class: 'select w-auto', 'aria-label': 'Erinnern', onchange: (e) => change({ remind: Number(e.target.value) }) },
  [...new Set([...REMIND.map(([v]) => v), now])].map((m) => h('option', { value: m, selected: m === now }, remindText(m)))); };

// ---- templates
/** Asks for a new board, empty or from a template. `parent`: a note for it
    lies there afterwards. */
export function newBoardDialog(boards, parent, made, spot = {}) {
  const title = h('input', { class: 'input w-full', id: 'nb-title', required: true, maxlength: 120 });
  const templates = boards.filter((b) => b.template);
  const kinds = [['mixed', 'Gemischt', 'Spalten und freie Zettel'], ['columns', 'Nur Spalten', 'Jeder Zettel liegt in einer Spalte'], ['free', 'Nur frei', 'Tafel ohne Spalten']];
  const order = h('fieldset', { class: 'pb-cards' }, h('legend', { class: 'pb-side-title' }, 'Anordnung'), kinds.map(([v, t, s], i) =>
    h('label', { class: 'flex gap-3' }, h('input', { type: 'radio', class: 'radio radio-sm', name: 'kind', value: v, checked: i === 0 }), h('span', {}, t, h('small', { class: 'pb-hint block' }, s)))));
  const from = h('select', { class: 'select w-full', id: 'nb-from', onchange: () => { order.hidden = Boolean(from.value); } }, h('option', { value: '' }, 'Leeres Board'), templates.map((b) => h('option', { value: b.id }, b.title)));
  const d = dialog('Board anlegen', h('form', { class: 'pb-cards', onsubmit: async (e) => {
    e.preventDefault();
    const to = parent ? { parent, ...spot } : {};
    const board = from.value ? await api('board_copy', { board: from.value, title: title.value, ...to }) : await api('board_create', { title: title.value, arrangement: new FormData(e.target).get('kind'), ...to });
    d.close();
    await made(board);
  } },
  h('div', { class: 'fieldset' }, h('label', { class: 'fieldset-legend', for: 'nb-title' }, 'Titel'), title),
  templates.length ? h('div', { class: 'fieldset' }, h('label', { class: 'fieldset-legend', for: 'nb-from' }, 'Vorlage'), from) : null, order,
  h('div', { class: 'pb-actions' }, h('button', { type: 'button', class: 'btn btn-ghost', onclick: () => { d.close(); importDialog(parent, made); } }, icon('upload'), 'Aus Datei importieren'), h('span', { class: 'flex-1' }), h('button', { type: 'submit', class: 'btn btn-primary' }, 'Board anlegen'))));
  title.focus();
}
export const copyBoard = (board, parent, made) => ask(board.template ? 'Neues Board aus der Vorlage' : 'Board kopieren', 'Titel', board.template ? '' : `${board.title} (Kopie)`.slice(0, 120), 'Anlegen', async (title) => made(await api('board_copy', { board: board.id, title, ...(parent ? { parent } : {}) })));

// ---- the archive
export function archiveDialog(board, edit, open, again) {
  const list = h('div', {}), now = { after: board.archive_after };
  let turn = 0;
  const fill = async () => {
    const mine = ++turn, { notes } = await api('archive_list', { board: board.id, query: find.value });
    if (mine !== turn) return;
    list.replaceChildren(...(notes.length ? notes.map((n) => h('div', { class: 'pb-row' }, h('i', { class: 'pb-dot', 'data-swatch': n.color, 'aria-hidden': 'true' }),
      h('div', {}, h('button', { type: 'button', class: 'pb-link', onclick: () => { d.close(); open(n.id); } }, n.title), h('small', {}, [`erledigt ${timeText(n.done_at)}`, ...n.tags].join(', '))),
      edit ? h('button', { type: 'button', class: 'btn btn-sm', onclick: async () => { await api('notes_change', { notes: [n.id], archived: false }); await fill(); again(); } }, 'Zurückholen') : null))
      : [h('p', { class: 'pb-hint' }, find.value ? 'Nichts gefunden.' : 'Das Archiv ist leer.')]));
  };
  const find = h('input', { type: 'search', class: 'input w-full', placeholder: 'Im Archiv suchen', 'aria-label': 'Im Archiv suchen', oninput: fill });
  const days = [[0, 'Nicht von selbst'], [1, 'Nach einem Tag'], [7, 'Nach 7 Tagen'], [14, 'Nach 14 Tagen'], [30, 'Nach 30 Tagen'], [90, 'Nach 90 Tagen']];
  if (!days.some(([v]) => v === now.after)) days.push([now.after, `Nach ${now.after} Tagen`]);
  const d = dialog(`Archiv von „${board.title}“`, h('div', { class: 'pb-cards' },
    edit ? h('div', { class: 'pb-row' }, h('div', {}, 'Erledigtes wegräumen', h('small', {}, 'Nachts. Es zählt weiter zum Fortschritt.')),
      h('select', { class: 'select w-auto', 'aria-label': 'Erledigtes wegräumen', onchange: async (e) => { await api('board_update', { board: board.id, archive_after: Number(e.target.value) }); toast('Gespeichert'); again(); } }, days.map(([v, t]) => h('option', { value: v, selected: v === now.after }, t)))) : null,
    find, list));
  fill();
}
