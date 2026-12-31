// Zoom of the surface, 25 to 200 percent. It belongs to the screen, not to
// the board: kept in this browser, the same for all boards.
import { h, icon, menu } from './ui.js';

const MIN = 25, MAX = 200, KEY = 'pinboard.zoom';
const STEPS = [25, 33, 50, 67, 75, 90, 100, 110, 125, 150, 175, 200];
const clamp = (p) => Math.min(MAX, Math.max(MIN, Math.round(p)));

let percent = 100;
try { percent = clamp(Number(localStorage.getItem(KEY)) || 100); } catch { /* starts at 100 */ }

/** The factor, for turning lengths on the screen into places on the board. */
export const zoom = () => percent / 100;

let label = null;

function apply(surface) {
  // A transform and not the property zoom: browsers agree on its measures.
  const { style } = surface.firstElementChild;
  style.transform = `scale(${zoom()})`;
  style.minWidth = style.minHeight = `${100 / zoom()}%`;
  if (label) label.textContent = `${percent} %`;
}

/** Sets the zoom; the point at (x, y) of the window stays where it is. */
function set(surface, value, x, y) {
  const before = zoom(), r = surface.getBoundingClientRect();
  const px = (x ?? r.left + r.width / 2) - r.left, py = (y ?? r.top + r.height / 2) - r.top;
  const at = [(surface.scrollLeft + px) / before, (surface.scrollTop + py) / before];
  percent = clamp(value);
  try { localStorage.setItem(KEY, percent); } catch { /* lasts for this page */ }
  apply(surface);
  surface.scrollTo(at[0] * zoom() - px, at[1] * zoom() - py);
}

/** As large as possible with every column and note in view. */
function fit(surface) {
  const items = [...surface.firstElementChild.children].map((e) => e.getBoundingClientRect());
  if (!items.length) return set(surface, 100);
  const o = surface.firstElementChild.getBoundingClientRect(), z = zoom();
  const w = Math.max(...items.map((i) => i.right - o.left)) / z + 24, height = Math.max(...items.map((i) => i.bottom - o.top)) / z + 24;
  // Below stays room for the tool bar.
  set(surface, Math.floor(100 * Math.min(surface.clientWidth / w, (surface.clientHeight - 80) / height)));
  surface.scrollTo(0, 0);
}

export function zoomTools(surface) {
  const step = (name, text, next) => h('button', { type: 'button', class: 'btn btn-ghost btn-square btn-sm', 'aria-label': text, title: text, onclick: () => set(surface, next()) }, icon(name));
  label = h('span', {}, `${percent} %`);
  return [
    step('zoom-out', 'Verkleinern', () => STEPS.findLast((s) => s < percent) ?? MIN),
    h('button', { type: 'button', class: 'btn btn-ghost btn-sm pb-zoom', 'aria-label': 'Zoom wählen', 'aria-haspopup': 'menu', onclick: (e) => menu(e.currentTarget, [
      { icon: 'maximize-2', text: 'Alles zeigen', run: () => fit(surface) }, { line: true },
      ...[25, 50, 75, 100, 125, 150, 200].map((p) => ({ text: `${p} %`, checked: p === percent, run: () => set(surface, p) })),
    ]) }, label),
    step('zoom-in', 'Vergrößern', () => STEPS.find((s) => s > percent) ?? MAX),
  ];
}

/** Ctrl or Cmd with the wheel; a pinch on a track pad arrives the same way. */
export function bindZoom(surface) {
  apply(surface);
  surface.addEventListener('wheel', (e) => {
    if (!e.ctrlKey && !e.metaKey) return;
    e.preventDefault();
    // One notch of a wheel is far more than one event of a pinch.
    const by = Math.max(-25, Math.min(25, e.deltaY * (e.deltaMode === 1 ? 16 : 1)));
    set(surface, percent - by * percent / 200 - Math.sign(by) * 0.5, e.clientX, e.clientY);
  }, { passive: false });
}
