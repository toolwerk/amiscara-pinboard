// What lies between and around the notes: arrows and areas.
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
const noteAt = (id) => canvas()?.querySelector(`.pb-note[data-id="${id}"]`);

const grown = new ResizeObserver(() => drawLines());
export function useDrawing(next, may, run) {
  board = next; edit = may; act = run;
  grown.disconnect();
  for (const id of new Set(board.arrows.flatMap((a) => [a.from, a.to]))) { const el = noteAt(id); if (el) grown.observe(el); }
  drawLines();
}

/** Draws all arrows anew; cheap enough for every move of the mouse. */
export function drawLines() {
  const ground = canvas();
  if (!ground || !board) return;
  let layer = ground.querySelector('.pb-lines');
  if (!board.arrows.length && !line) { layer?.remove(); ground.querySelectorAll('.pb-arrow').forEach((e) => e.remove()); return; }
  if (!layer) {
    layer = svg('svg', { class: 'pb-lines', width: 1, height: 1, 'aria-hidden': 'true' });
    const head = svg('marker', { id: 'pb-head', viewBox: '0 0 10 10', refX: 9, refY: 5, markerWidth: 6, markerHeight: 6, orient: 'auto-start-reverse' });
    head.append(svg('path', { d: 'M0 0 L10 5 L0 10 Z' }));
    layer.append(head);
    ground.append(layer);
  }
  layer.querySelectorAll(':scope > path').forEach((p) => p.remove());
  const stay = new Set();
  for (const a of board.arrows) {
    const from = noteAt(a.from), to = noteAt(a.to);
    if (!from || !to) continue;
    const f = box(from), t = box(to);
    // Two arrows between the same notes lie side by side.
    const twin = board.arrows.some((o) => o.from === a.to && o.to === a.from), len = Math.hypot(t.cx - f.cx, t.cy - f.cy) || 1;
    const side = twin ? { x: -(t.cy - f.cy) / len * 12, y: (t.cx - f.cx) / len * 12 } : { x: 0, y: 0 };
    const p = edge(f, { x: t.cx, y: t.cy }), q = edge(t, { x: f.cx, y: f.cy });
    for (const o of [p, q]) { o.x += side.x; o.y += side.y; }
    const d = `M${p.x} ${p.y} L${q.x} ${q.y}`;
    const hit = svg('path', { d, class: 'pb-line-hit' });
    layer.append(svg('path', { d, class: 'pb-line', 'marker-end': 'url(#pb-head)' }), hit);
    let dot = ground.querySelector(`.pb-arrow[data-arrow="${a.id}"]`);
    if (!dot) {
      const say = `Pfeil von „${title(a.from)}“ zu „${title(a.to)}“${a.label ? `, ${a.label}` : ''}`;
      dot = h('button', { type: 'button', class: 'pb-arrow', 'data-arrow': a.id, 'aria-label': say, title: edit ? 'Pfeil ändern' : null, disabled: !edit, onpointerdown: (e) => e.stopPropagation(), onclick: () => arrowMenu(dot, a) });
      ground.append(dot);
    }
    dot.textContent = a.label;
    dot.classList.toggle('has-label', Boolean(a.label));
    // A label that would hide a short arrow moves beside it, away from a twin.
    let mx = (p.x + q.x) / 2, my = (p.y + q.y) / 2;
    const along = Math.hypot(q.x - p.x, q.y - p.y), ux = (q.x - p.x) / (along || 1), uy = (q.y - p.y) / (along || 1);
    if (a.label && Math.abs(ux) * dot.offsetWidth + Math.abs(uy) * dot.offsetHeight > along - 28) {
      const off = Math.abs(uy) * dot.offsetWidth / 2 + Math.abs(ux) * dot.offsetHeight / 2 + 7;
      const s = twin || ux < 0 ? -1 : 1;
      mx += (twin ? -uy : uy * s) * off; my += (twin ? ux : -ux * s) * off;
    }
    dot.style.left = `${mx}px`; dot.style.top = `${my}px`;
    if (edit) {
      hit.addEventListener('pointerdown', (e) => e.stopPropagation());
      hit.addEventListener('click', () => arrowMenu(dot, a));
      hit.addEventListener('pointerenter', () => dot.classList.add('is-near'));
      hit.addEventListener('pointerleave', () => dot.classList.remove('is-near'));
    }
    stay.add(dot);
  }
  ground.querySelectorAll('.pb-arrow').forEach((e) => { if (!stay.has(e)) e.remove(); });
  const start = line && noteAt(line.from);
  if (start && line.x !== undefined) {
    const p = edge(box(start), line);
    layer.append(svg('path', { d: `M${p.x} ${p.y} L${line.x} ${line.y}`, class: 'pb-line is-new', 'marker-end': 'url(#pb-head)' }));
  }
}
const title = (id) => board.notes.find((n) => n.id === id)?.title || '';

function arrowMenu(anchor, a) {
  menu(anchor, [
    { title: `${title(a.from)} → ${title(a.to)}` },
    { icon: 'pencil', text: a.label ? 'Beschriftung ändern' : 'Beschriften', run: () => labelDialog(a) },
    { icon: 'refresh-cw', text: 'Richtung umdrehen', run: () => act('arrow_update', { arrow: a.id, flip: true }) },
    { icon: 'trash-2', text: 'Pfeil löschen', run: () => act('arrow_delete', { arrow: a.id }, 'Pfeil gelöscht') },
  ]);
}
function labelDialog(a) {
  ask('Pfeil beschriften', 'Beschriftung, leer nimmt sie weg', a.label, 'Speichern', (label) => act('arrow_update', { arrow: a.id, label }));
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
  stage.querySelector('.pb-page').append(h('p', { class: 'pb-draw-hint', role: 'status' }, 'Auf welchen Zettel soll der Pfeil zeigen? Esc bricht ab.'));
  addEventListener('pointermove', follow);
  addEventListener('pointerup', release, true);
  addEventListener('pointerdown', press, true);
  addEventListener('keydown', escape, true);
}
export const port = (id) => h('button', { type: 'button', class: 'pb-port', tabindex: -1, 'aria-label': 'Pfeil zeichnen', title: 'Pfeil zu einem anderen Zettel ziehen', onpointerdown: (e) => { if (e.button) return; e.preventDefault(); e.stopPropagation(); startArrow(id, e); } });

/** In the open note: the arrows as a list, also for small screens. */
export function arrowRows(note, may, go, again) {
  if (!board) return [];
  return board.arrows.filter((a) => a.from === note || a.to === note).map((a) => {
    const other = a.from === note ? a.to : a.from;
    return h('div', { class: 'pb-row' }, icon(a.from === note ? 'arrow-right' : 'arrow-left'), h('div', {}, h('button', { type: 'button', class: 'pb-link', onclick: () => go(other) }, title(other)), h('small', {}, [a.from === note ? 'zeigt dorthin' : 'zeigt hierher', a.label].filter(Boolean).join(', '))),
      may ? h('button', { type: 'button', class: 'btn btn-ghost btn-square btn-sm', 'aria-label': `Pfeil zwischen diesem Zettel und „${title(other)}“ löschen`, onclick: async () => { await api('arrow_delete', { arrow: a.id }); await again(); } }, icon('x')) : null);
  });
}

// ---- areas
const MIN_W = 160, MIN_H = 120;
/** One area. `swatches` is the row of colours of the board. */
export function zoneEl(a, { edit: may, act: run, swatches }) {
  const el = h('section', { class: 'pb-zone', 'data-zone': a.id, 'data-swatch': a.color, 'aria-label': `Bereich ${a.title}` });
  Object.assign(el.style, { left: `${a.x}px`, top: `${a.y}px`, width: `${a.w}px`, height: `${a.h}px` });
  const change = (args, text) => run('area_update', { area: a.id, ...args }, text);
  const head = h('header', { class: 'pb-zone-head' }, h('h2', {}, a.title), may ? h('button', { type: 'button', class: 'pb-more', 'aria-label': `Bereich „${a.title}“`, 'aria-haspopup': 'menu', onclick: (e) => menu(e.currentTarget, [
    { icon: 'pencil', text: 'Umbenennen', run: () => ask('Bereich umbenennen', 'Titel', a.title, 'Speichern', (title) => change({ title })) },
    { node: swatches(a.color, (color) => { closeMenu(); change({ color }); }) }, { line: true },
    { icon: 'trash-2', text: 'Bereich löschen', sub: 'Was darin liegt, bleibt', run: () => run('area_delete', { area: a.id }, `Bereich „${a.title}“ gelöscht`) },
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
  return [...canvas().children].filter((e) => e !== own && (e.matches('.pb-note, .pb-col') || (e.matches('.pb-zone') && e.offsetWidth * e.offsetHeight < a.w * a.h)) && within(parseFloat(e.style.left), parseFloat(e.style.top)));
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
