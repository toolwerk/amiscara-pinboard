// What lies between and around the notes: arrows and areas.
import { T } from './i18n.js';
import { ways } from './tidy.js';
import { h, icon, api, menu, closeMenu, ask } from './ui.js';
import { zoom, boardPoint } from './view.js';

const SVG = 'http://www.w3.org/2000/svg';
const svg = (tag, props) => { const el = document.createElementNS(SVG, tag); for (const [k, v] of Object.entries(props)) el.setAttribute(k, v); return el; };
const canvas = () => document.querySelector('.pb-world > .pb-canvas');

let board = null, edit = false, act = null;
/** The arrow that is being drawn: its note and where the mouse is. */
let line = null;
export const isDrawing = () => line !== null;

// ---- arrows
/** Place and size in lengths of the board, without tilt and zoom. */
function box(el) {
  let x = 0, y = 0;
  for (let e = el; e && !e.classList.contains('pb-canvas'); e = e.offsetParent) { x += e.offsetLeft; y += e.offsetTop; }
  return { x, y, w: el.offsetWidth, h: el.offsetHeight, cx: x + el.offsetWidth / 2, cy: y + el.offsetHeight / 2 };
}
/** Where the line from the middle of a box towards a point leaves it. */
function edge(b, to, gap = 6) {
  const dx = to.x - b.cx, dy = to.y - b.cy;
  if (!dx && !dy) return { x: b.cx, y: b.cy };
  const t = Math.min((b.w / 2 + gap) / Math.abs(dx || 1e-6), (b.h / 2 + gap) / Math.abs(dy || 1e-6), 1);
  return { x: b.cx + dx * t, y: b.cy + dy * t };
}
/** Id → note on the surface; looking for each one in the page takes long. */
let places = new Map();
const noteAt = (id) => places.get(id);

const grown = new ResizeObserver(() => drawLines());
export function useDrawing(next, may, run) {
  board = next; edit = may; act = run;
  grown.disconnect();
  places = new Map([...canvas()?.querySelectorAll('.pb-note') ?? []].map((e) => [Number(e.dataset.id), e]));
  titles = new Map(board.notes.map((n) => [n.id, n.title]));
  for (const id of new Set(board.arrows.flatMap((a) => [a.from, a.to]))) { const el = noteAt(id); if (el) grown.observe(el); }
  // On a large board notes get their real height when they come into view,
  // and those below them in the column move.
  if (board.arrows.length) canvas()?.querySelectorAll('.pb-list').forEach((el) => grown.observe(el));
  drawLines();
}

/** Draws all arrows anew; cheap enough for every move of the mouse. */
export function drawLines() {
  const ground = canvas();
  if (!ground || !board) return;
  let layer = ground.querySelector('.pb-lines');
  if (!board.arrows.length && !line) { layer?.remove(); strokes.forEach((s) => s.remove()); strokes.clear(); return; }
  if (!layer) {
    layer = svg('svg', { class: 'pb-lines', width: 1, height: 1, 'aria-hidden': 'true' });
    const head = svg('marker', { id: 'pb-head', viewBox: '0 0 10 10', refX: 9, refY: 5, markerWidth: 6, markerHeight: 6, orient: 'auto-start-reverse' });
    head.append(svg('path', { d: 'M0 0 L10 5 L0 10 Z' }));
    layer.append(head);
    ground.append(layer);
  }
  // First everything is measured, then everything is written. Taking turns
  // would make the browser lay out the whole board once per arrow.
  const boxes = new Map(), boxOf = (id) => { if (!boxes.has(id)) boxes.set(id, box(noteAt(id))); return boxes.get(id); };
  const shown = board.arrows.filter((a) => noteAt(a.from) && noteAt(a.to)), pairs = new Set(shown.map((a) => `${a.from} ${a.to}`));
  const start = line && noteAt(line.from) && line.x !== undefined ? edge(boxOf(line.from), line) : null;
  const lines = shown.map((a) => {
    const f = boxOf(a.from), t = boxOf(a.to);
    // Two arrows between the same notes lie side by side.
    const twin = pairs.has(`${a.to} ${a.from}`), len = Math.hypot(t.cx - f.cx, t.cy - f.cy) || 1;
    const side = twin ? { x: -(t.cy - f.cy) / len * 12, y: (t.cx - f.cx) / len * 12 } : { x: 0, y: 0 };
    const p = edge(f, { x: t.cx, y: t.cy }), q = edge(t, { x: f.cx, y: f.cy });
    for (const o of [p, q]) { o.x += side.x; o.y += side.y; }
    return { a, p, q, twin };
  });
  // What is there already only moves, and only if its notes have.
  const gone = new Map(strokes);
  for (const l of lines) {
    const { a, p, q } = l, d = `M${p.x} ${p.y} L${q.x} ${q.y}`;
    let s = strokes.get(a.id);
    gone.delete(a.id);
    // After every change the board is a new object, mostly with the same in it.
    if (s && s.a !== a && s.key === strokeKey(a)) s.a = a;
    if (!s || s.a !== a || s.dot.parentElement !== ground) {
      s?.remove();
      strokes.set(a.id, s = stroke(a));
      layer.append(s.path, s.hit);
      ground.append(s.dot);
    }
    l.s = s;
    l.moved = s.d !== d;
    if (!l.moved) continue;
    s.d = d;
    s.path.setAttribute('d', d); s.hit.setAttribute('d', d);
  }
  for (const [id, s] of gone) { s.remove(); strokes.delete(id); }
  let pulled = layer.querySelector('.is-new');
  if (!start) pulled?.remove();
  else {
    if (!pulled) layer.append(pulled = svg('path', { class: 'pb-line is-new', 'marker-end': 'url(#pb-head)' }));
    pulled.setAttribute('d', `M${start.x} ${start.y} L${line.x} ${line.y}`);
  }
  const moved = lines.filter((l) => l.moved);
  for (const l of moved) if (l.a.label) l.size = { w: l.s.dot.offsetWidth, h: l.s.dot.offsetHeight };
  for (const { p, q, twin, s: { dot }, size } of moved) {
    // A label that would hide a short arrow moves beside it, away from a twin.
    let mx = (p.x + q.x) / 2, my = (p.y + q.y) / 2;
    const along = Math.hypot(q.x - p.x, q.y - p.y), ux = (q.x - p.x) / (along || 1), uy = (q.y - p.y) / (along || 1);
    if (size && Math.abs(ux) * size.w + Math.abs(uy) * size.h > along - 28) {
      const off = Math.abs(uy) * size.w / 2 + Math.abs(ux) * size.h / 2 + 7, side = twin || ux < 0 ? -1 : 1;
      mx += (twin ? -uy : uy * side) * off; my += (twin ? ux : -ux * side) * off;
    }
    dot.style.left = `${mx}px`; dot.style.top = `${my}px`;
  }
}
/** Arrow → its line, the wider one under the mouse, and its button. */
const strokes = new Map();
const strokeKey = (a) => JSON.stringify([a, edit, title(a.from), title(a.to)]);
function stroke(a) {
  const path = svg('path', { class: 'pb-line', 'marker-end': 'url(#pb-head)' }), hit = svg('path', { class: 'pb-line-hit' });
  const say = T`Pfeil von „${title(a.from)}“ zu „${title(a.to)}“${a.label ? `, ${a.label}` : ''}`;
  const dot = h('button', { type: 'button', class: `pb-arrow${a.label ? ' has-label' : ''}`, 'data-arrow': a.id, 'aria-label': say, title: edit ? T`Pfeil ändern` : null, disabled: !edit, onpointerdown: (e) => e.stopPropagation(), onclick: () => arrowMenu(dot, a) }, a.label);
  if (edit) {
    hit.addEventListener('pointerdown', (e) => e.stopPropagation());
    hit.addEventListener('click', () => arrowMenu(dot, a));
    hit.addEventListener('pointerenter', () => dot.classList.add('is-near'));
    hit.addEventListener('pointerleave', () => dot.classList.remove('is-near'));
  }
  return { a, key: strokeKey(a), path, hit, dot, d: null, remove: () => [path, hit, dot].forEach((e) => e.remove()) };
}
let titles = new Map();
const title = (id) => titles.get(id) || '';

function arrowMenu(anchor, a) {
  menu(anchor, [
    { title: `${title(a.from)} → ${title(a.to)}` },
    { icon: 'pencil', text: a.label ? T`Beschriftung ändern` : T`Beschriften`, run: () => labelDialog(a) },
    { icon: 'refresh-cw', text: T`Richtung umdrehen`, run: () => act('arrow_update', { arrow: a.id, flip: true }) },
    { icon: 'trash-2', text: T`Pfeil löschen`, run: () => act('arrow_delete', { arrow: a.id }, T`Pfeil gelöscht`) },
  ]);
}
function labelDialog(a) {
  ask(T`Pfeil beschriften`, T`Beschriftung, leer nimmt sie weg`, a.label, T`Speichern`, (label) => act('arrow_update', { arrow: a.id, label }));
  const input = document.getElementById('ask');
  input.required = false; input.maxLength = 60;
}

const stage = document.getElementById('stage');
function stop() {
  line = null;
  stage.classList.remove('is-drawing');
  document.querySelector('.pb-draw-hint')?.remove();
  removeEventListener('pointermove', follow);
  removeEventListener('pointerup', release, true);
  removeEventListener('pointerdown', press, true);
  removeEventListener('keydown', escape, true);
  drawLines();
}
export const stopDrawing = () => { if (line) stop(); };
const target = (e) => Number(document.elementFromPoint(e.clientX, e.clientY)?.closest('.pb-note')?.dataset.id) || null;
function follow(e) {
  if (Math.hypot(e.clientX - line.sx, e.clientY - line.sy) > 8) line.moved = true;
  Object.assign(line, boardPoint(e.clientX, e.clientY));
  drawLines();
}
function release(e) {
  // Pulled to a note and let go. Without a pull, the next click decides.
  if (!line.held) return;
  line.held = false;
  const to = target(e);
  if (to && to !== line.from) finish(to);
  else if (line.moved) stop();
}
function press(e) {
  if (line.held || e.button) return;
  e.preventDefault();
  e.stopImmediatePropagation();
  const to = target(e);
  if (to && to !== line.from) finish(to); else stop();
}
function escape(e) { if (e.key === 'Escape') { e.preventDefault(); e.stopImmediatePropagation(); stop(); } }
export async function finish(to) {
  const { from } = line;
  stop();
  if (from !== to) await act('arrow_create', { from, to });
}
/** From the small circle at a note (held) or from its menu. */
export function startArrow(id, e) {
  closeMenu();
  stopDrawing();
  line = { from: id, held: Boolean(e), moved: false, sx: e?.clientX ?? 0, sy: e?.clientY ?? 0 };
  stage.classList.add('is-drawing');
  stage.querySelector('.pb-page').append(h('p', { class: 'pb-draw-hint', role: 'status' }, T`Auf welchen Zettel soll der Pfeil zeigen? Esc bricht ab.`));
  addEventListener('pointermove', follow);
  addEventListener('pointerup', release, true);
  addEventListener('pointerdown', press, true);
  addEventListener('keydown', escape, true);
}
export const port = (id) => h('button', { type: 'button', class: 'pb-port', tabindex: -1, 'aria-label': T`Pfeil zeichnen`, title: T`Pfeil zu einem anderen Zettel ziehen`, onpointerdown: (e) => { if (e.button) return; e.preventDefault(); e.stopPropagation(); startArrow(id, e); } });

/** In the open note: the arrows as a list, also for small screens. */
export function arrowRows(note, may, go, again) {
  if (!board) return [];
  return board.arrows.filter((a) => a.from === note || a.to === note).map((a) => {
    const other = a.from === note ? a.to : a.from;
    return h('div', { class: 'pb-row' }, icon(a.from === note ? 'arrow-right' : 'arrow-left'), h('div', {}, h('button', { type: 'button', class: 'pb-link', onclick: () => go(other) }, title(other)), h('small', {}, [a.from === note ? T`zeigt dorthin` : T`zeigt hierher`, a.label].filter(Boolean).join(', '))),
      may ? h('button', { type: 'button', class: 'btn btn-ghost btn-square btn-sm', 'aria-label': T`Pfeil zwischen diesem Zettel und „${title(other)}“ löschen`, onclick: async () => { await api('arrow_delete', { arrow: a.id }); await again(); } }, icon('x')) : null);
  });
}

// ---- areas
const MIN_W = 160, MIN_H = 120;
/** One area. `swatches` is the row of colours of the board. */
export function zoneEl(a, { board, edit: may, act: run, swatches }) {
  const el = h('section', { class: 'pb-zone', 'data-zone': a.id, 'data-swatch': a.color, 'aria-label': T`Bereich ${a.title}` });
  Object.assign(el.style, { left: `${a.x}px`, top: `${a.y}px`, width: `${a.w}px`, height: `${a.h}px` });
  const change = (args, text) => run('area_update', { area: a.id, ...args }, text);
  const head = h('header', { class: 'pb-zone-head' }, h('h2', {}, a.title), may ? h('button', { type: 'button', class: 'pb-more', 'aria-label': T`Bereich „${a.title}“`, 'aria-haspopup': 'menu', onclick: (e) => menu(e.currentTarget, [
    { icon: 'pencil', text: T`Umbenennen`, run: () => ask(T`Bereich umbenennen`, T`Titel`, a.title, T`Speichern`, (title) => change({ title })) },
    { node: swatches(a.color, (color) => { closeMenu(); change({ color }); }) }, { line: true },
    { title: T`Zettel darin aufräumen` }, ...ways(board, run, { area: a.id }), { line: true },
    { icon: 'trash-2', text: T`Bereich löschen`, sub: T`Was darin liegt, bleibt`, run: () => run('area_delete', { area: a.id }, T`Bereich „${a.title}“ gelöscht`) },
  ]) }, icon('ellipsis')) : null);
  el.append(head);
  if (!may) return el;
  head.addEventListener('pointerdown', (e) => { if (!e.target.closest('button')) pull(e, el, a, () => inside(a, el), (dx, dy) => change({ x: a.x + dx, y: a.y + dy, with_content: true })); });
  const grip = h('div', { class: 'pb-zone-grip', 'aria-hidden': 'true' });
  grip.addEventListener('pointerdown', (e) => pull(e, null, a, () => [], (dx, dy) => change({ w: Math.max(MIN_W, a.w + dx), h: Math.max(MIN_H, a.h + dy) }), (dx, dy) => { el.style.width = `${Math.max(MIN_W, a.w + dx)}px`; el.style.height = `${Math.max(MIN_H, a.h + dy)}px`; }));
  el.append(grip);
  return el;
}
/** What the server takes along, so that it moves here as well. */
function inside(a, own) {
  const within = (x, y) => x >= a.x && x < a.x + a.w && y >= a.y && y < a.y + a.h;
  const middle = (e) => within(parseFloat(e.style.left) + parseFloat(e.style.width) / 2, parseFloat(e.style.top) + parseFloat(e.style.height) / 2);
  return [...canvas().children].filter((e) => e.matches('.pb-stroke') ? middle(e) : e !== own && (e.matches('.pb-note, .pb-col') || (e.matches('.pb-zone') && e.offsetWidth * e.offsetHeight < a.w * a.h)) && within(parseFloat(e.style.left), parseFloat(e.style.top)));
}
let pulling = false;
export const isPulling = () => pulling;
function pull(e, el, a, content, done, show) {
  if (e.button) return;
  e.preventDefault();
  e.stopPropagation();
  const all = [el, ...content()].filter(Boolean).map((x) => [x, parseFloat(x.style.left), parseFloat(x.style.top)]);
  let dx = 0, dy = 0;
  pulling = true;
  const move = (ev) => {
    if (ev.pointerId !== e.pointerId) return;
    dx = Math.round((ev.clientX - e.clientX) / zoom()); dy = Math.round((ev.clientY - e.clientY) / zoom());
    for (const [x, left, top] of all) { x.style.left = `${left + dx}px`; x.style.top = `${top + dy}px`; }
    show?.(dx, dy);
    drawLines();
  };
  const end = (ev) => {
    if (ev.pointerId !== e.pointerId) return;
    removeEventListener('pointermove', move);
    removeEventListener('pointerup', end);
    removeEventListener('pointercancel', end);
    pulling = false;
    if (dx || dy) done(dx, dy);
  };
  addEventListener('pointermove', move);
  addEventListener('pointerup', end);
  addEventListener('pointercancel', end);
}

/** A frame around notes, with room for the title. */
export function around(ids) {
  const all = ids.map(noteAt).filter(Boolean).map(box);
  const x = Math.min(...all.map((b) => b.x)) - 24, y = Math.min(...all.map((b) => b.y)) - 60;
  return { x: Math.round(x), y: Math.round(y), w: Math.round(Math.max(...all.map((b) => b.x + b.w)) - x + 24), h: Math.round(Math.max(...all.map((b) => b.y + b.h)) - y + 24) };
}
