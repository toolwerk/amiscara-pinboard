// Boards as a tree: a board lies below the board that has a note for it.
import { T } from './i18n.js';
import { h, icon, noteIcon } from './ui.js';

const KEY = 'pinboard.closed';
let closed = new Set();
try { closed = new Set(JSON.parse(localStorage.getItem(KEY)) || []); } catch { /* everything open */ }
function keep() {
  try { localStorage.setItem(KEY, JSON.stringify([...closed])); } catch { /* lasts for this page */ }
}

/** Roots with their children. Boards that only point at each other start with the first of them. */
export function forest(boards) {
  const seen = new Set(), ids = new Set(boards.map((b) => b.id));
  const grow = (b) => {
    seen.add(b.id);
    return { board: b, children: boards.filter((c) => c.parent_id === b.id && !seen.has(c.id)).map((c) => (seen.has(c.id) ? null : grow(c))).filter(Boolean) };
  };
  const roots = boards.filter((b) => !b.parent_id || !ids.has(b.parent_id)).map(grow);
  for (const b of boards) if (!seen.has(b.id)) roots.push(grow(b));
  return roots;
}

/** Opens everything above a board, so that it can be seen. */
export function reveal(boards, id) {
  const up = new Set();
  let b = boards.find((x) => x.id === id);
  while (b?.parent_id && !up.has(b.parent_id)) {
    up.add(b.parent_id);
    closed.delete(b.parent_id);
    b = boards.find((x) => x.id === b.parent_id);
  }
  keep();
}

function twist(title, open, flip) {
  return h('button', { type: 'button', class: 'pb-twist', 'aria-expanded': String(open), 'aria-label': T`Unterboards von „${title}“ ${open ? T`zuklappen` : T`aufklappen`}`, onclick: (e) => { e.stopPropagation(); flip(); } }, icon(open ? 'chevron-down' : 'chevron-right', 'size-4'));
}

/** The tree of the navigation. `link` makes the entry of one board. */
export function navTree(nodes, link, redraw) {
  return nodes.map(({ board: b, children }) => {
    const open = !closed.has(b.id);
    const flip = () => { if (open) closed.add(b.id); else closed.delete(b.id); keep(); redraw(b.id); };
    return h('li', { class: 'pb-branch' }, h('div', { class: 'pb-branch-row', 'data-branch': b.id }, children.length ? twist(b.title, open, flip) : h('span', { class: 'pb-twist' }), link(b)),
      children.length && open ? h('ul', {}, navTree(children, link, redraw)) : null);
  });
}

/** Chooses a board. `allowed` says which may be taken; the others only show where these lie. */
export function boardPicker(boards, { allowed, button, pick, none }) {
  if (!boards.some(allowed)) return h('p', { class: 'pb-hint' }, none);
  const list = h('ul', { class: 'pb-pick' }), shut = new Set();
  const has = (n, test) => test(n.board) || n.children.some((c) => has(c, test));
  const draw = (focus) => {
    const words = find.value.trim().toLowerCase();
    const test = (b) => allowed(b) && b.title.toLowerCase().includes(words);
    const rows = (nodes) => nodes.filter((n) => has(n, test)).map((n) => {
      const { board: b } = n, below = n.children.some((c) => has(c, test)), open = Boolean(words) || !shut.has(b.id);
      return h('li', {}, h('div', { class: 'pb-pick-row', 'data-branch': b.id },
        below ? twist(b.title, open, () => { if (open) shut.add(b.id); else shut.delete(b.id); draw(b.id); }) : h('span', { class: 'pb-twist' }),
        b.icon ? noteIcon(b.icon, 'size-4') : icon('square-kanban', 'size-4'),
        h('div', { class: 'pb-pick-text' }, b.title, h('small', {}, T`${b.done} von ${b.total} erledigt`)),
        test(b) ? h('button', { type: 'button', class: 'btn btn-sm', 'aria-label': `${button}: ${b.title}`, onclick: () => pick(b) }, button) : null),
      below && open ? h('ul', {}, rows(n.children)) : null);
    });
    const all = rows(forest(boards));
    list.replaceChildren(...(all.length ? all : [h('li', { class: 'pb-hint' }, T`Kein Board mit diesem Namen.`)]));
    if (focus) list.querySelector(`[data-branch="${focus}"] .pb-twist`)?.focus();
  };
  const find = h('input', { type: 'search', class: 'input w-full', placeholder: T`Boards filtern`, 'aria-label': T`Boards filtern`, autocomplete: 'off', oninput: () => draw() });
  draw();
  return h('div', { class: 'pb-cards' }, boards.length > 7 ? find : null, list);
}
