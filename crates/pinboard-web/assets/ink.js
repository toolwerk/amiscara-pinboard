// Drawing by hand on the free surface: pens, a marker and a rubber.
import { T } from './i18n.js';
import { h, icon, api, toast } from './ui.js';
import { zoom, boardPoint } from './view.js';

const SVG = 'http://www.w3.org/2000/svg';
const COLORS = { ink: T`Schwarz`, red: T`Rot`, blue: T`Blau`, green: T`Grün`, orange: T`Orange` };
const WIDTHS = [[2.5, T`Dünn`], [5, T`Mittel`], [10, T`Dick`]];
const KEY = 'pinboard.ink';
let pen = { tool: 'pen', color: 'ink', width: 2.5 };
try { pen = { ...pen, ...JSON.parse(localStorage.getItem(KEY)) }; } catch { /* starts with a thin pen */ }
if (!(pen.color in COLORS)) pen.color = 'ink';

const stage = document.getElementById('stage');
const surface = () => stage.querySelector('.pb-surface');
const canvas = () => stage.querySelector('.pb-world > .pb-canvas');

// ---- a stroke in the page
const make = (tag) => document.createElementNS(SVG, tag);
/** A smooth line: each point bends it, and it runs through the middles. */
function pathOf(p) {
  const r = (v) => Math.round(v * 10) / 10;
  if (p.length < 6) return `M${p[0]} ${p[1]} L${p[p.length - 2] + (p.length === 2 ? 0.01 : 0)} ${p[p.length - 1]}`;
  let d = `M${p[0]} ${p[1]} L${r((p[0] + p[2]) / 2)} ${r((p[1] + p[3]) / 2)}`;
  for (let i = 2; i < p.length - 2; i += 2) d += ` Q${p[i]} ${p[i + 1]} ${r((p[i] + p[i + 2]) / 2)} ${r((p[i + 1] + p[i + 3]) / 2)}`;
  return `${d} L${p[p.length - 2]} ${p[p.length - 1]}`;
}
function elementOf(s) {
  const el = h('div', { class: `pb-stroke${s.marker ? ' is-marker' : ''}`, 'data-stroke': s.id, 'data-ink': s.color, 'aria-hidden': 'true' }), svg = make('svg'), path = make('path');
  svg.setAttribute('width', 1); svg.setAttribute('height', 1);
  path.setAttribute('d', pathOf(s.points)); path.setAttribute('stroke-width', s.width);
  svg.append(path);
  el.append(svg);
  Object.assign(el.style, { left: `${s.x}px`, top: `${s.y}px`, width: `${Math.max(1, s.w)}px`, height: `${Math.max(1, s.h)}px` });
  return el;
}
/** Id → its element. A stroke never changes its form, it only moves. */
const made = new Map();
/** Drawn here and still on the way to the server. */
let fresh = [];
/** All of a board, for its surface. */
export function strokeEls(board) {
  const ids = new Set(board.strokes.map((s) => s.id));
  for (const id of made.keys()) if (!ids.has(id)) made.delete(id);
  fresh = fresh.filter((f) => f.board === board.id && !ids.has(f.id));
  const own = board.strokes.map((s) => {
    const key = `${s.x} ${s.y}`, had = made.get(s.id);
    if (had?.key === key && !had.el.matches('.is-gone')) return had.el;
    const el = elementOf(s);
    made.set(s.id, { key, el });
    return el;
  });
  return [...own, ...fresh.map((f) => f.el)];
}

// ---- drawing
let on = false, board = null, run = null, busy = null;
export const inkMode = () => on;
/** A pen or finger is down right now. */
export const isInking = () => busy !== null;
export function useInk(next, actions) { board = next; run = actions; }

export function startInk() {
  if (on) return;
  on = true;
  run.redraw();
}
export function stopInk(redraw = true) {
  if (!on) return;
  on = false;
  busy = null;
  if (redraw) run.redraw();
}

/** Leaves out the points that a straight line would pass as well. */
function simpler(p, off) {
  const n = p.length / 2, keep = new Uint8Array(n), todo = [[0, n - 1]];
  keep[0] = keep[n - 1] = 1;
  while (todo.length) {
    const [a, b] = todo.pop(), ax = p[2 * a], ay = p[2 * a + 1], dx = p[2 * b] - ax, dy = p[2 * b + 1] - ay, len = Math.hypot(dx, dy);
    let far = off, at = 0;
    for (let i = a + 1; i < b; i++) {
      const x = p[2 * i] - ax, y = p[2 * i + 1] - ay, d = len ? Math.abs(dx * y - dy * x) / len : Math.hypot(x, y);
      if (d > far) { far = d; at = i; }
    }
    if (at) { keep[at] = 1; todo.push([a, at], [at, b]); }
  }
  return p.filter((_, i) => keep[i >> 1]);
}

let sending = Promise.resolve(), open = 0;
/** One after the other, and the truth of the server when all are there. */
function send(work) {
  open++;
  sending = sending.then(work).catch((e) => toast(e.message, true)).then(() => { if (!--open) return run?.reload(); });
}

function line(e) {
  const first = boardPoint(e.clientX, e.clientY), marker = pen.tool === 'marker', width = marker ? 18 : pen.width, home = board.id;
  let points = [first.x, first.y];
  const el = elementOf({ x: 0, y: 0, w: 1, h: 1, points, color: pen.color, width, marker, id: 'neu' }), path = el.querySelector('path');
  canvas().append(el);
  return {
    move(ev) {
      for (const c of ev.getCoalescedEvents?.().length ? ev.getCoalescedEvents() : [ev]) {
        const p = boardPoint(c.clientX, c.clientY), n = points.length;
        if (Math.hypot(p.x - points[n - 2], p.y - points[n - 1]) * zoom() >= 1.2) points.push(p.x, p.y);
      }
      path.setAttribute('d', pathOf(points));
    },
    end() {
      points = simpler(points, 0.6 / zoom()).map((v) => Math.round(v * 10) / 10);
      // A hand that does not let go for minutes: what is too much is thinned.
      for (let off = 1; points.length > 6000; off *= 2) points = simpler(points, off / zoom());
      path.setAttribute('d', pathOf(points));
      const mine = { el, board: home, id: null };
      fresh.push(mine);
      send(async () => {
        try { mine.id = (await api('stroke_create', { board: home, points, color: pen.color, width, marker })).id; } catch (x) { fresh = fresh.filter((f) => f !== mine); el.remove(); throw x; }
      });
    },
    drop() { el.remove(); },
  };
}

/** Everything the rubber touches goes, when it is lifted. */
function rubber(e) {
  const gone = new Set(), home = board.id;
  let last = boardPoint(e.clientX, e.clientY);
  const near = (p, ax, ay, bx, by) => { const dx = bx - ax, dy = by - ay, t = Math.max(0, Math.min(1, ((p.x - ax) * dx + (p.y - ay) * dy) / (dx * dx + dy * dy || 1))); return Math.hypot(p.x - ax - t * dx, p.y - ay - t * dy); };
  const at = (p) => {
    for (const s of board.strokes) {
      const reach = s.width / 2 + 8 / zoom();
      if (gone.has(s.id) || p.x < s.x - reach || p.x > s.x + s.w + reach || p.y < s.y - reach || p.y > s.y + s.h + reach) continue;
      const q = s.points, here = { x: p.x - s.x, y: p.y - s.y };
      for (let i = 0; i < q.length; i += 2) {
        if (near(here, q[i], q[i + 1], q[i + 2] ?? q[i], q[i + 3] ?? q[i + 1]) <= reach) { gone.add(s.id); made.get(s.id)?.el.classList.add('is-gone'); break; }
      }
    }
  };
  at(last);
  return {
    move(ev) {
      // A quick hand jumps: look along the way as well.
      const p = boardPoint(ev.clientX, ev.clientY), steps = Math.ceil(Math.hypot(p.x - last.x, p.y - last.y) * zoom() / 6);
      for (let i = 1; i <= steps; i++) at({ x: last.x + (p.x - last.x) * i / steps, y: last.y + (p.y - last.y) * i / steps });
      last = p;
    },
    end() { if (gone.size) send(() => api('stroke_delete', { board: home, strokes: [...gone] })); },
    drop() { gone.forEach((id) => made.get(id)?.el.classList.remove('is-gone')); },
  };
}

/** Fingers that are down: two push the board. With a pen in use one is
    enough, and the ball of the hand draws nothing. */
const fingers = new Map();
let penSeen = false;
stage.addEventListener('pointerdown', (e) => {
  if (!on || e.button || !e.target.closest('.pb-surface')) return;
  e.preventDefault();
  e.stopPropagation();
  document.activeElement?.blur?.();
  if (e.pointerType === 'pen') penSeen = true;
  if (e.pointerType === 'touch') {
    fingers.set(e.pointerId, [e.clientX, e.clientY]);
    if (penSeen || fingers.size > 1) {
      busy?.work.drop();
      busy = null;
      return;
    }
  }
  if (busy) return;
  busy = { id: e.pointerId, work: pen.tool === 'rubber' ? rubber(e) : line(e) };
}, true);
addEventListener('pointermove', (e) => {
  if (!on) return;
  const was = fingers.get(e.pointerId);
  if (busy?.id === e.pointerId) busy.work.move(e);
  else if (was && (penSeen || fingers.size > 1)) surface()?.scrollBy((was[0] - e.clientX) / fingers.size, (was[1] - e.clientY) / fingers.size);
  if (was) fingers.set(e.pointerId, [e.clientX, e.clientY]);
});
for (const kind of ['pointerup', 'pointercancel']) {
  addEventListener(kind, (e) => {
    fingers.delete(e.pointerId);
    if (busy?.id !== e.pointerId) return;
    const { work } = busy;
    busy = null;
    if (kind === 'pointerup') work.end(); else work.drop();
  });
}
// Nothing on the board opens or is made while somebody draws on it.
for (const kind of ['click', 'dblclick']) stage.addEventListener(kind, (e) => { if (on && e.target.closest('.pb-surface')) { e.stopPropagation(); e.preventDefault(); } }, true);
addEventListener('keydown', (e) => {
  if (!on || document.querySelector('dialog[open], .pb-menu')) return;
  if (e.key === 'Escape') { e.preventDefault(); e.stopImmediatePropagation(); stopInk(); }
  if (e.key.toLowerCase() === 'z' && (e.ctrlKey || e.metaKey) && !e.target.closest('input, textarea')) { e.preventDefault(); sending.then(() => run.undo()); }
}, true);

/** Takes the place of the tools while drawing. */
export function inkBar(extra) {
  const set = (change) => { pen = { ...pen, ...change }; try { localStorage.setItem(KEY, JSON.stringify(pen)); } catch { /* lasts for this page */ } run.redraw(); };
  const tool = (name, text, what) => h('button', { type: 'button', class: `btn btn-ghost btn-square btn-sm${pen.tool === what ? ' is-on' : ''}`, 'aria-label': text, title: text, 'aria-pressed': String(pen.tool === what), onclick: () => set({ tool: what }) }, icon(name));
  return h('div', { class: 'pb-tools pb-ink-bar', role: 'toolbar', 'aria-label': T`Zeichnen` },
    tool('pencil', T`Stift`, 'pen'), tool('highlighter', T`Textmarker`, 'marker'), h('button', { type: 'button', class: `btn btn-ghost btn-sm${pen.tool === 'rubber' ? ' is-on' : ''}`, 'aria-pressed': String(pen.tool === 'rubber'), onclick: () => set({ tool: 'rubber' }) }, T`Radierer`),
    h('span', { class: 'pb-tools-line', 'aria-hidden': 'true' }),
    Object.entries(COLORS).map(([c, text]) => h('button', { type: 'button', class: 'pb-ink-color', 'data-ink': c, 'aria-label': text, title: text, 'aria-pressed': String(pen.tool !== 'rubber' && pen.color === c), onclick: () => set({ color: c, ...(pen.tool === 'rubber' ? { tool: 'pen' } : {}) }) })),
    h('span', { class: 'pb-tools-line', 'aria-hidden': 'true' }),
    WIDTHS.map(([w, text], i) => h('button', { type: 'button', class: `btn btn-ghost btn-square btn-sm pb-ink-width${pen.tool === 'pen' && pen.width === w ? ' is-on' : ''}`, 'data-size': i, 'aria-label': text, title: text, disabled: pen.tool !== 'pen', 'aria-pressed': String(pen.tool === 'pen' && pen.width === w), onclick: () => set({ width: w }) }, h('i'))),
    h('span', { class: 'pb-tools-line', 'aria-hidden': 'true' }),
    h('button', { type: 'button', class: 'btn btn-ghost btn-square btn-sm', 'aria-label': T`Rückgängig`, title: T`Rückgängig`, onclick: () => sending.then(() => run.undo()) }, icon('undo-2')), extra,
    h('button', { type: 'button', class: 'btn btn-primary btn-sm', onclick: () => stopInk() }, icon('check'), T`Fertig`));
}
