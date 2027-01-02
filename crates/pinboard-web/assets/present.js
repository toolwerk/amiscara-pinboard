// Presenting: the board fills the screen and goes from part to part.
import { T } from './i18n.js';
import { h, icon } from './ui.js';
import { frame, isFull, setFull } from './view.js';

const stage = document.getElementById('stage');
/** The step that is shown, and whether the page was in full screen before. */
let now = null;
export const isPresenting = () => now !== null;

const canvas = () => stage.querySelector('.pb-world > .pb-canvas');
const box = (el) => ({ x: el.offsetLeft, y: el.offsetTop, w: el.offsetWidth, h: el.offsetHeight });
const centre = (b) => ({ x: b.x + b.w / 2, y: b.y + b.h / 2 });
const holds = (b, p) => p.x >= b.x && p.x < b.x + b.w && p.y >= b.y && p.y < b.y + b.h;
function round(boxes) {
  const x = Math.min(...boxes.map((b) => b.x)), y = Math.min(...boxes.map((b) => b.y));
  return { x, y, w: Math.max(...boxes.map((b) => b.x + b.w)) - x, h: Math.max(...boxes.map((b) => b.y + b.h)) - y };
}
/** Row by row, as one reads; what begins at nearly the same height is a row. */
function inOrder(steps) {
  const left = [...steps].sort((a, b) => a.at.y - b.at.y || a.at.x - b.at.x), out = [];
  while (left.length) {
    const top = left[0].at, row = left.filter((s) => s.at.y < top.y + Math.max(48, Math.min(top.h / 2, 200)));
    out.push(...row.sort((a, b) => a.at.x - b.at.x));
    for (const s of row) left.splice(left.indexOf(s), 1);
  }
  return out;
}

/** What is shown one after the other: the whole board, then its areas; on a
    board without areas its columns, and without these its notes. */
function steps(title) {
  const all = [...canvas().children].filter((e) => e.matches('.pb-note, .pb-col, .pb-zone, .pb-stroke'));
  if (!all.length) return [];
  const kind = (c) => all.filter((e) => e.matches(c)).map((el) => ({ el, at: box(el), title: el.querySelector('h2, h3')?.textContent || '' }));
  const zones = kind('.pb-zone'), cols = kind('.pb-col'), notes = kind('.pb-note');
  const whole = { title, at: round(all.map(box)), shows: null };
  const own = (s) => ({ ...s, shows: (e) => e === s.el || holds(s.at, centre(box(e))) });
  let parts;
  if (zones.length) {
    parts = zones.map(own);
    // Columns outside of every area stay together.
    const rest = cols.filter((c) => !zones.some((z) => holds(z.at, centre(c.at))));
    if (rest.length) parts.push({ title: rest.map((c) => c.title).join(', '), at: round(rest.map((c) => c.at)), shows: (e) => rest.some((c) => c.el === e) });
  } else parts = (cols.length ? cols : notes).map((s) => ({ ...s, shows: (e) => e === s.el }));
  return [whole, ...inOrder(parts)];
}

const button = (name, text, run, more = {}) => h('button', { type: 'button', class: 'btn btn-ghost btn-square btn-sm', 'aria-label': text, title: text, onclick: run, ...more }, icon(name));

/** Shows the step again, after the board was drawn or has changed. */
export function presentAgain(title) {
  if (!now) return;
  if (title !== undefined) now.title = title;
  const all = canvas() ? steps(now.title) : [];
  if (!all.length) return stopPresenting();
  now.count = all.length;
  now.step = Math.min(now.step, all.length - 1);
  const step = all[now.step];
  stage.classList.add('is-presenting');
  for (const e of canvas().children) if (e.matches('.pb-note, .pb-col, .pb-zone, .pb-stroke')) e.classList.toggle('is-aside', Boolean(step.shows) && !step.shows(e));
  frame(step.at);
  const page = stage.querySelector('.pb-page');
  let bar = page.querySelector('.pb-present');
  const say = h('p', { role: 'status' }, h('span', {}, T`${now.step + 1} von ${all.length}`), h('strong', {}, step.title));
  if (bar) bar.querySelector('p').replaceWith(say);
  else {
    bar = h('div', { class: 'pb-present', role: 'toolbar', 'aria-label': T`Präsentation` }, button('chevron-left', T`Zurück`, () => move(-1), { 'data-back': '' }), say, button('chevron-right', T`Weiter`, () => move(1), { 'data-next': '' }), button('x', T`Präsentation beenden`, stopPresenting));
    page.append(bar);
  }
  bar.querySelector('[data-back]').disabled = now.step === 0;
  bar.querySelector('[data-next]').disabled = now.step === all.length - 1;
}
function move(by) {
  const next = Math.max(0, Math.min(now.count - 1, now.step + by));
  if (next === now.step) return;
  now.step = next;
  presentAgain();
}

export function present(title) {
  if (now || !canvas()) return;
  now = { step: 0, count: 0, title, full: isFull() };
  document.activeElement?.blur?.();
  setFull(true);
  presentAgain();
}
export function stopPresenting() {
  if (!now) return;
  const { full } = now;
  now = null;
  stage.classList.remove('is-presenting');
  stage.querySelector('.pb-present')?.remove();
  stage.querySelectorAll('.is-aside').forEach((e) => e.classList.remove('is-aside'));
  frame(null);
  if (!full) setFull(false);
}

const KEYS = { ArrowRight: 1, ArrowDown: 1, PageDown: 1, ' ': 1, Enter: 1, ArrowLeft: -1, ArrowUp: -1, PageUp: -1, Backspace: -1, Home: -Infinity, End: Infinity };
// Before all others, whose keys would change the board now.
addEventListener('keydown', (e) => {
  if (!now || e.ctrlKey || e.metaKey || e.altKey || document.querySelector('dialog[open]')) return;
  const inBar = e.target.closest?.('.pb-present button');
  if (e.key === 'Tab' || (inBar && (e.key === ' ' || e.key === 'Enter'))) return;
  e.stopImmediatePropagation();
  if (e.key === 'Escape') stopPresenting();
  else if (e.key in KEYS) { e.preventDefault(); move(KEYS[e.key]); }
}, true);
// The browser takes Escape for itself when it leaves the full screen.
document.addEventListener('fullscreenchange', () => { if (!document.fullscreenElement) stopPresenting(); });
// A click anywhere goes on, like the button of a remote, and nothing on the
// board is opened or moved by it.
for (const kind of ['pointerdown', 'dblclick', 'click']) {
  stage.addEventListener(kind, (e) => {
    if (!now || e.target.closest('.pb-present')) return;
    e.stopPropagation();
    e.preventDefault();
    if (kind === 'click') move(1);
  }, true);
}
