// The others on the same board: who is here, where the mice are, who writes
// a text. Changes arrive at once; without a stream the page asks from time
// to time.
import { h } from './ui.js';
import { boardPoint, zoom } from './view.js';

let asleep = false, source = null, key = null, own = null, watched = null, retry, handler = null, writing = null, notice = () => {};
let people = [];
/** Browser tab → its place on the board. */
const mice = new Map();
const TINTS = ['#B3261E', '#0F766E', '#7C3AED', '#B45309', '#1D4ED8', '#BE185D', '#3F6212', '#475569'];
const tint = (account) => TINTS[[...account].reduce((n, c) => (n * 31 + c.charCodeAt(0)) >>> 0, 7) % TINTS.length];

export const connected = () => source?.readyState === EventSource.OPEN;
export const others = () => people.filter((p) => p.id !== own);
export const isHere = (account) => people.some((p) => p.account === account);
export const writers = (note) => [...new Set(others().filter((p) => p.writes === note).map((p) => p.name))];

function send(body) {
  if (!key) return;
  fetch('/api/live', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ key, ...body }) }).catch(() => {});
}
/** Tells the others which text is open for writing; null: none. */
export function write(note) { writing = note; send({ writes: note }); }

/** Runs when there is something new for the signed-in person. */
export const onNotice = (run) => { notice = run; };

/** Follows a board, or with '' only what concerns the person. `on` gets change(event), people() and again() after a gap. */
export function follow(board, on) {
  if (watched === board && source && !asleep) { handler = on; return; }
  unfollow();
  watched = board;
  handler = on;
  open(false);
}

function open(gap) {
  const mine = source = new EventSource(`/api/live?board=${encodeURIComponent(watched)}`);
  const hear = (name, run) => mine.addEventListener(name, (e) => { if (mine === source) run(JSON.parse(e.data)); });
  hear('hello', (d) => { key = d.key; own = d.id; if (writing) send({ writes: writing }); if (gap) handler.again(); });
  hear('people', (list) => {
    people = list;
    for (const id of mice.keys()) if (!list.some((p) => p.id === id)) mice.delete(id);
    drawMice();
    handler.people();
  });
  hear('mouse', (m) => { mice.set(m.id, m); drawMice(); });
  hear('change', (e) => handler.change(e));
  hear('notice', () => notice());
  // The browser would connect again by itself, but not after a refusal.
  mine.addEventListener('error', () => {
    if (mine !== source) return;
    mine.close();
    key = null; people = []; mice.clear();
    drawMice();
    handler.people();
    clearTimeout(retry);
    retry = setTimeout(() => { if (watched !== null) open(true); }, 3000);
  });
}

export function unfollow() {
  clearTimeout(retry);
  source?.close();
  asleep = false;
  source = key = own = watched = handler = writing = null;
  people = []; mice.clear();
}

export function drawMice() {
  const canvas = document.querySelector('.pb-world > .pb-canvas');
  if (!canvas) return;
  const gone = new Set(canvas.querySelectorAll('.pb-cursor'));
  for (const [id, at] of mice) {
    const who = people.find((p) => p.id === id);
    if (!who) continue;
    let el = canvas.querySelector(`.pb-cursor[data-who="${id}"]`);
    if (el) gone.delete(el);
    else canvas.append(el = h('div', { class: 'pb-cursor', 'data-who': id, 'aria-hidden': 'true', at: { '--who': tint(who.account) } }, pointer(), h('span', {}, who.name)));
    el.style.left = `${at.x}px`; el.style.top = `${at.y}px`;
    // The mouse keeps its size, however far the board is zoomed.
    el.style.transform = `scale(${1 / zoom()})`;
  }
  gone.forEach((el) => el.remove());
}

function pointer() {
  const svg = document.createElementNS('http://www.w3.org/2000/svg', 'svg'), path = document.createElementNS('http://www.w3.org/2000/svg', 'path');
  svg.setAttribute('viewBox', '0 0 20 20'); svg.setAttribute('width', 20); svg.setAttribute('height', 20);
  path.setAttribute('d', 'M0 0 L4 17 L8 10 L16 9 Z'); path.setAttribute('stroke', '#fff'); path.setAttribute('stroke-width', '1.5'); path.setAttribute('stroke-linejoin', 'round');
  svg.append(path);
  return svg;
}

let last = 0, later;
document.addEventListener('pointermove', (e) => {
  if (!key || e.pointerType === 'touch' || !others().length || !e.target.closest?.('.pb-world')) return;
  clearTimeout(later);
  const tell = () => { if (!document.querySelector('.pb-world')) return; last = Date.now(); const { x, y } = boardPoint(e.clientX, e.clientY); send({ at: [x, y] }); };
  if (Date.now() - last > 90) tell();
  else later = setTimeout(tell, 90);
});

// A browser holds only six connections to a server without HTTP/2. Tabs in
// the background give theirs back, and their person is not „here“ then.
let sleep;
document.addEventListener('visibilitychange', () => {
  clearTimeout(sleep);
  if (document.hidden) {
    // Who is in the middle of writing stays.
    sleep = setTimeout(() => { if (!source || writing) return; asleep = true; clearTimeout(retry); source.close(); key = null; people = []; mice.clear(); }, 20000);
  } else if (asleep) {
    asleep = false;
    if (watched !== null) open(true);
  }
});
