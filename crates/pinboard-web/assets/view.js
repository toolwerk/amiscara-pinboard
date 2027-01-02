// What one sees of the board: zoom (25 to 200 percent) and the part in view.
//
// The surface scrolls over a „world“ that is larger than the notes by nearly
// one screen on every side, so the board can be pushed in all directions and
// never gets lost. The canvas in it has its corner at the point (0, 0) of the
// board; places left of and above it are negative.
import { T } from './i18n.js';
import { h, icon, menu, closeMenu } from './ui.js';

const MIN = 25, MAX = 200, KEY = 'pinboard.zoom';
const STEPS = [25, 33, 50, 67, 75, 90, 100, 110, 125, 150, 175, 200];
/** So much of the notes stays in view, however far the board is pushed. */
const KEEP = 140;
const clamp = (p) => Math.min(MAX, Math.max(MIN, Math.round(p)));

// The zoom belongs to the screen: one for all boards, kept in this browser.
let percent = 100;
try { percent = clamp(Number(localStorage.getItem(KEY)) || 100); } catch { /* starts at 100 */ }

/** Board and arrangement → the point at the upper left corner of the window. */
const places = new Map();

let surface = null, world, canvas, origin, label, fullButton, panning = false;

/** The part that fills the window while presenting, and its factor. */
let framed = null, factor = 1;

/** The factor, for turning lengths on the screen into places on the board. */
export const zoom = () => (framed ? factor : percent / 100);
export const isPanning = () => panning;

/** The place on the board under a point of the window. */
export function boardPoint(x, y) {
  const o = canvas.getBoundingClientRect();
  return { x: (x - o.left) / zoom(), y: (y - o.top) / zoom() };
}

/** Not the mice of others, and not the arrows. */
const solid = (e) => !e.matches('.pb-cursor, .pb-lines, .pb-arrow');
/** Room for a new note, with air around it. */
const ROOM = { width: 232, height: 84, air: 16 };
/** A place in view where nothing lies, row by row. If the view is full, one
    a little different each time; for another size than a note's: null. */
export function placeInView(size = ROOM) {
  const r = surface.getBoundingClientRect(), some = () => 60 + Math.random() * 60;
  // The buttons at the bottom cover the board.
  const from = boardPoint(r.left + 24, r.top + 24), to = boardPoint(r.right - 24, r.bottom - 90);
  const taken = [...canvas.children].filter((e) => solid(e) && !e.matches('.pb-stroke') && (size !== ROOM || !e.matches('.pb-zone'))).map((e) => ({ left: e.offsetLeft - ROOM.air, top: e.offsetTop - ROOM.air, right: e.offsetLeft + e.offsetWidth + ROOM.air, bottom: e.offsetTop + e.offsetHeight + ROOM.air }));
  for (let y = from.y; y + size.height <= to.y; y += 24) {
    for (let x = from.x; x + size.width <= to.x; x += 24) {
      if (!taken.some((t) => x < t.right && x + size.width > t.left && y < t.bottom && y + size.height > t.top)) return { x: Math.round(x), y: Math.round(y) };
    }
  }
  if (size !== ROOM) return null;
  return boardPoint(r.left + some() + Math.random() * Math.max(0, r.width - 400), r.top + some() + Math.random() * Math.max(0, r.height - 320));
}

/** The rectangle around all notes and columns, in lengths of the board. */
function bounds() {
  if (canvas.classList.contains('is-row')) return { left: 0, top: 0, right: canvas.offsetWidth, bottom: canvas.offsetHeight };
  const all = [...canvas.children].filter(solid);
  if (!all.length) return { left: 0, top: 0, right: 0, bottom: 0 };
  return {
    left: Math.min(...all.map((e) => e.offsetLeft)), top: Math.min(...all.map((e) => e.offsetTop)),
    right: Math.max(...all.map((e) => e.offsetLeft + e.offsetWidth)), bottom: Math.max(...all.map((e) => e.offsetTop + e.offsetHeight)),
  };
}

function layout() {
  if (framed) return layFrame();
  const z = zoom(), b = bounds();
  const px = Math.max(0, surface.clientWidth - KEEP), py = Math.max(0, surface.clientHeight - KEEP);
  origin = { x: Math.round(px - b.left * z), y: Math.round(py - b.top * z) };
  world.style.width = `${Math.ceil(2 * px + (b.right - b.left) * z)}px`;
  world.style.height = `${Math.ceil(2 * py + (b.bottom - b.top) * z)}px`;
  canvas.style.left = `${origin.x}px`;
  canvas.style.top = `${origin.y}px`;
  // A transform and not the property zoom: browsers agree on its measures.
  canvas.style.transform = `scale(${z})`;
  if (label) label.textContent = T`${percent} %`;
  return b;
}

/** One part as large as it goes, in the middle, without anything to scroll.
    Above stays some room, below more for the bar. */
function layFrame() {
  const w = surface.clientWidth, height = surface.clientHeight, side = Math.min(48, w * 0.04), below = 84;
  factor = Math.min(2, (w - 2 * side) / framed.w, (height - side - below) / framed.h);
  origin = { x: (w - framed.w * factor) / 2 - framed.x * factor, y: side + (height - side - below - framed.h * factor) / 2 - framed.y * factor };
  world.style.width = world.style.height = '100%';
  canvas.style.left = canvas.style.top = '0px';
  canvas.style.transform = `translate(${origin.x}px, ${origin.y}px) scale(${factor})`;
  return null;
}
/** Shows a rectangle of the board, or the usual view again with null. */
export function frame(rect) {
  if (!surface?.isConnected) return;
  framed = rect && { ...rect, w: Math.max(1, rect.w), h: Math.max(1, rect.h) };
  layout();
  if (framed) { surface.scrollTo(0, 0); pattern(); } else look(places.get(surface.dataset.view) || { x: 0, y: 0 });
}

/** The pattern moves and grows with the board, but never gets too dense. */
function pattern() {
  let grow = zoom();
  while (grow < 0.7) grow *= 2;
  const { style } = surface.closest('.admin-stage') || surface;
  const s = surface.getBoundingClientRect(), g = (surface.closest('.admin-stage') || surface).getBoundingClientRect();
  style.setProperty('--pb-grow', grow);
  style.setProperty('--pb-x', `${origin.x - surface.scrollLeft + s.left - g.left}px`);
  style.setProperty('--pb-y', `${origin.y - surface.scrollTop + s.top - g.top}px`);
}

function look(at) {
  if (framed) return pattern();
  surface.scrollTo(origin.x + at.x * zoom(), origin.y + at.y * zoom());
  remember();
}

function remember() {
  if (!surface?.isConnected || framed) return;
  places.set(surface.dataset.view, { x: (surface.scrollLeft - origin.x) / zoom(), y: (surface.scrollTop - origin.y) / zoom() });
  pattern();
}

/** Sets the zoom; the point at (x, y) of the window stays where it is. */
function setZoom(value, x, y) {
  const r = surface.getBoundingClientRect();
  const mx = x ?? r.left + r.width / 2, my = y ?? r.top + r.height / 2, point = boardPoint(mx, my);
  percent = clamp(value);
  try { localStorage.setItem(KEY, percent); } catch { /* lasts for this page */ }
  layout();
  look({ x: point.x - (mx - r.left) / zoom(), y: point.y - (my - r.top) / zoom() });
}

/** Every column and note in view, as large as possible and in the middle. */
function fit() {
  const b = bounds(), w = b.right - b.left, height = b.bottom - b.top;
  // Below stays room for the tool bar.
  const room = { w: surface.clientWidth, h: surface.clientHeight - 70 };
  if (w && height) percent = clamp(Math.floor(100 * Math.min((room.w - 40) / w, (room.h - 40) / height)));
  try { localStorage.setItem(KEY, percent); } catch { /* lasts for this page */ }
  layout();
  // What is too large even so begins at its upper left corner.
  const gap = (free, size) => Math.max(20, free - size * zoom()) / 2 / zoom();
  look({ x: b.left - gap(room.w, w), y: b.top - gap(room.h, height) });
}

// ---- full screen: only the board, without menu and top bar
const root = document.documentElement;
export const isFull = () => 'full' in root.dataset;

function showFull(on) {
  if (on) root.dataset.full = '';
  else delete root.dataset.full;
  nameFull();
}

function nameFull() {
  if (!fullButton) return;
  const text = isFull() ? T`Vollbild verlassen` : T`Vollbild`;
  fullButton.setAttribute('aria-label', text);
  fullButton.title = text;
  fullButton.replaceChildren(icon(isFull() ? 'minimize-2' : 'maximize-2'));
}

export function setFull(on) {
  if (on === isFull()) return;
  showFull(on);
  // Where the browser gives no full screen, the board still fills the page.
  if (on) root.requestFullscreen?.().catch(() => {});
  else if (document.fullscreenElement) document.exitFullscreen().catch(() => {});
}
// Escape and the browser's own ways out.
document.addEventListener('fullscreenchange', () => { if (!document.fullscreenElement) showFull(false); });
addEventListener('keydown', (e) => {
  if (e.key === 'Escape' && isFull() && !document.fullscreenElement && !document.querySelector('dialog[open], .pb-menu')) setFull(false);
});

export function viewTools() {
  const step = (name, text, next) => h('button', { type: 'button', class: 'btn btn-ghost btn-square btn-sm', 'aria-label': text, title: text, onclick: () => setZoom(next()) }, icon(name));
  label = h('span', {}, T`${percent} %`);
  return [
    step('zoom-out', T`Verkleinern`, () => STEPS.findLast((s) => s < percent) ?? MIN),
    h('button', { type: 'button', class: 'btn btn-ghost btn-sm pb-zoom', 'aria-label': T`Zoom wählen`, 'aria-haspopup': 'menu', onclick: (e) => menu(e.currentTarget, [
      { icon: 'layout-grid', text: T`Alles zeigen`, run: fit }, { line: true },
      ...[25, 50, 75, 100, 125, 150, 200].map((p) => ({ text: T`${p} %`, checked: p === percent, run: () => setZoom(p) })),
    ]) }, label),
    step('zoom-in', T`Vergrößern`, () => STEPS.find((s) => s > percent) ?? MAX),
    fullButton = h('button', { type: 'button', class: 'btn btn-ghost btn-square btn-sm', onclick: () => setFull(!isFull()) }, icon(isFull() ? 'minimize-2' : 'maximize-2')),
  ];
}

/** Grabs the background: the board follows the mouse. */
function pan(e) {
  const middle = e.button === 1;
  if (framed) return;
  if (e.pointerType === 'touch' || (e.button && !middle)) return;
  if (!middle && e.target.closest('.pb-note, .pb-col, button')) return;
  e.preventDefault();
  document.activeElement?.blur?.();
  closeMenu();
  const own = surface, from = { x: e.clientX + own.scrollLeft, y: e.clientY + own.scrollTop };
  panning = true;
  own.classList.add('is-panning');
  own.setPointerCapture(e.pointerId);
  const move = (ev) => {
    if (ev.pointerId !== e.pointerId) return;
    if (!ev.buttons) return end(ev);
    own.scrollTo(from.x - ev.clientX, from.y - ev.clientY);
  };
  const end = (ev) => {
    if (ev.pointerId !== e.pointerId) return;
    panning = false;
    own.classList.remove('is-panning');
    removeEventListener('pointermove', move);
    removeEventListener('pointerup', end);
    removeEventListener('pointercancel', end);
  };
  addEventListener('pointermove', move);
  addEventListener('pointerup', end);
  addEventListener('pointercancel', end);
}

/** Takes over a surface that is in the page, and shows the same part again. */
export function openView(next) {
  if (next === surface) {
    const at = places.get(surface.dataset.view);
    nameFull();
    layout();
    if (framed || !at) pattern(); else look(at);
    return;
  }
  resized.disconnect();
  surface = next;
  world = surface.firstElementChild;
  canvas = world.firstElementChild;
  listen();
  nameFull();
  const b = layout();
  if (framed) { pattern(); return; }
  // First time: the corner of the board, or the notes if they lie elsewhere.
  const start = (low, size) => (low < 0 || low * zoom() > size / 2 ? low - 24 : 0);
  look(places.get(surface.dataset.view) || { x: start(b.left, surface.clientWidth), y: start(b.top, surface.clientHeight) });
}

function listen() {
  resized.observe(surface);
  surface.addEventListener('scroll', remember, { passive: true });
  surface.addEventListener('pointerdown', pan);
  // Ctrl or Cmd with the wheel; a pinch on a track pad arrives the same way.
  surface.addEventListener('wheel', (e) => {
    if (!e.ctrlKey && !e.metaKey) return;
    e.preventDefault();
    if (framed) return;
    const by = Math.max(-25, Math.min(25, e.deltaY * (e.deltaMode === 1 ? 16 : 1)));
    setZoom(percent - by * percent / 200 - Math.sign(by) * 0.5, e.clientX, e.clientY);
  }, { passive: false });
}

export function closeView() {
  const stage = surface?.closest('.admin-stage');
  for (const name of ['--pb-grow', '--pb-x', '--pb-y']) stage?.style.removeProperty(name);
  resized.disconnect();
  surface = null;
  framed = null;
  panning = false;
}

const resized = new ResizeObserver(() => {
  if (!surface?.isConnected) return;
  const at = places.get(surface.dataset.view);
  layout();
  look(at);
});
