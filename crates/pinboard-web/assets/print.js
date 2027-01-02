// Printing: the board on one or more sheets, notes to cut out, or a list.
// The sheets on the screen are the ones that come out of the printer, and
// the browser makes a PDF of them as well.
import { T, LOCALE } from './i18n.js';
import { h, icon, noteIcon, dueText, isLate, guest } from './ui.js';
import { passes, picked } from './many.js';

const MM = 96 / 25.4, MARGIN = 12;
const PAPERS = { A4: [210, 297], A3: [297, 420] };
const KINDS = { board: T`Tafel`, cards: T`Zettel zum Ausschneiden`, list: T`Liste` };
/** The choice stays until the page is loaded anew. */
const chosen = { kind: null, paper: 'A4', wide: { board: true, cards: false, list: false }, sheets: 1, part: '', cols: 3, text: true, done: true, color: true, only: false };
let open = null;
export const isPrinting = () => open !== null;

// ---- sheets
function newSheet(all, title) {
  const inner = h('div', { class: 'pb-sheet-inner' }), count = h('span', {});
  const sheet = h('section', { class: 'pb-sheet' }, inner, h('footer', {}, h('span', {}, title), h('span', {}, new Date().toLocaleDateString(LOCALE, { day: 'numeric', month: 'long', year: 'numeric' })), count));
  const [w, hi] = size();
  Object.assign(sheet.style, { width: `${w}mm`, height: `${hi}mm` });
  Object.assign(inner.style, { left: `${MARGIN}mm`, top: `${MARGIN}mm`, width: `${w - 2 * MARGIN}mm`, height: `${hi - 2 * MARGIN}mm` });
  all.append(sheet);
  return inner;
}
const size = () => { const [a, b] = PAPERS[chosen.paper]; return chosen.wide[chosen.kind] ? [b, a] : [a, b]; };

/** Puts blocks on sheets, one below the other. One with `keep` stays with
    the next. What is higher than a sheet is cut in two, if it is text. */
function flow(all, title, blocks, name) {
  let inner = newSheet(all, title);
  inner.classList.add(name);
  const room = () => inner.getBoundingClientRect().bottom + 1, over = (el) => el.getBoundingClientRect().bottom > room();
  const queue = [...blocks];
  while (queue.length) {
    const b = queue.shift();
    inner.append(b);
    if (!over(b)) continue;
    const along = [b];
    while (inner.children.length > along.length && along[0].previousElementSibling?.dataset.keep !== undefined) along.unshift(along[0].previousElementSibling);
    if (inner.children.length > along.length) {
      inner = newSheet(all, title);
      inner.classList.add(name);
      along.pop();
      inner.append(...along);
      queue.unshift(b);
    } else if (b.matches('p') && b.textContent.length > 80) {
      const t = b.textContent, at = t.lastIndexOf(' ', t.length / 2), cut = at > 0 ? at : Math.floor(t.length / 2), rest = b.cloneNode(false);
      rest.textContent = t.slice(cut).trim();
      b.textContent = t.slice(0, cut);
      b.remove();
      queue.unshift(b, rest);
    }
  }
}

// ---- the board as it hangs there
const box = (e) => ({ x: e.offsetLeft, y: e.offsetTop, w: e.offsetWidth, h: e.offsetHeight });
function boardSheets(all, board) {
  const from = document.querySelector('#stage .pb-world > .pb-canvas'), large = from.classList.contains('is-large');
  // On paper nothing is out of view, so everything gets its real size.
  from.classList.remove('is-large');
  const solid = [...from.children].filter((e) => e.matches('.pb-note, .pb-col, .pb-zone, .pb-stroke') || e.matches('.pb-arrow.has-label'));
  const part = board.areas.find((a) => String(a.id) === chosen.part);
  const boxes = part ? [{ x: part.x, y: part.y, w: part.w, h: part.h }] : solid.map(box);
  const copyOf = from.cloneNode(true);
  from.classList.toggle('is-large', large);
  if (!boxes.length) return;
  const AIR = part ? 4 : 16;
  const x = Math.min(...boxes.map((b) => b.x)) - AIR, y = Math.min(...boxes.map((b) => b.y)) - AIR;
  const w = Math.max(...boxes.map((b) => b.x + b.w)) + AIR - x, hi = Math.max(...boxes.map((b) => b.y + b.h)) + AIR - y;
  const [pw, ph] = size().map((mm) => (mm - 2 * MARGIN) * MM);
  // Of all ways to lay the sheets, the one that shows the most.
  const n = chosen.sheets, ways = [1, 2, 3, 4, 9].filter((c) => n % c === 0).map((c) => ({ c, r: n / c, s: Math.min(1.5, c * pw / w, n / c * ph / hi) }));
  const { c, r, s } = ways.sort((a, b) => b.s - a.s || Math.abs(a.c - a.r) - Math.abs(b.c - b.r))[0];
  const dx = (c * pw / s - w) / 2;
  for (let j = 0; j < r; j++) for (let i = 0; i < c; i++) {
    const tile = { x: x - dx + i * pw / s, y: y + j * ph / s, w: pw / s, h: ph / s };
    // Nobody needs an empty sheet.
    if (n > 1 && !boxes.some((b) => b.x < tile.x + tile.w && b.x + b.w > tile.x && b.y < tile.y + tile.h && b.y + b.h > tile.y)) continue;
    const copy = copyOf.cloneNode(true);
    copy.removeAttribute('style');
    copy.querySelectorAll('button:not(.pb-check, .pb-arrow), .pb-cursor, .pb-port, .pb-zone-grip, .pb-arrow:not(.has-label), .pb-line-hit').forEach((e) => e.remove());
    copy.querySelectorAll('[tabindex]').forEach((e) => e.removeAttribute('tabindex'));
    copy.querySelectorAll('.is-picked').forEach((e) => e.classList.remove('is-picked'));
    // The heads of the arrows are found by id, and this page has them already.
    for (const m of copy.querySelectorAll('marker[id]')) {
      const id = `${m.id}-${i}-${j}`;
      for (const l of copy.querySelectorAll(`[marker-end="url(#${m.id})"]`)) l.setAttribute('marker-end', `url(#${id})`);
      m.id = id;
    }
    copy.style.transform = `translate(${-i * pw}px, ${-j * ph}px) scale(${s}) translate(${dx - x}px, ${-y}px)`;
    const inner = newSheet(all, part ? `${board.title}, ${part.title}` : board.title);
    inner.classList.add('is-board');
    if (n > 1) inner.classList.add('is-tile');
    inner.append(copy);
  }
}

// ---- notes one by one
const plain = (body) => body.replace(/!\[[^\]]*\]\([^)]*\)/g, '').replace(/\[([^\]]*)\]\([^)]*\)/g, '$1').replace(/^(\s*)[-*] \[ \] /gm, '$1☐ ').replace(/^(\s*)[-*] \[[xX]\] /gm, '$1☑ ').replace(/^(\s*)[-*] /gm, '$1• ').replace(/^#+ /gm, '').replace(/^\s*```.*$/gm, '').replace(/(\*\*|__|`)/g, '').trim();
const facts = (n) => [n.done ? T`erledigt` : null, n.due ? isLate(n) ? T`überfällig, ${dueText(n)}` : T`bis ${dueText(n)}` : null, n.assignee?.name, n.helpers.length ? T`mit ${n.helpers.map((p) => p.name).join(', ')}` : null, n.checklist ? T`${n.checklist.done} von ${n.checklist.total}` : null, n.tags.length ? n.tags.join(', ') : null].filter(Boolean);
const shown = (board) => board.notes.filter((n) => passes(n) && (chosen.done || !n.done) && (!chosen.only || picked.has(n.id)));

/** The notes in the order and under the headings of the board. */
function groups(board) {
  const notes = shown(board), free = board.arrangement === 'free', out = [];
  if (!free) for (const c of board.columns) out.push({ title: c.title, notes: notes.filter((n) => n.column_id === c.id) });
  const loose = notes.filter((n) => free || !n.column_id).sort((a, b) => (board.arrangement === 'columns' ? 0 : a.y - b.y || a.x - b.x));
  const areas = board.arrangement === 'columns' ? [] : [...board.areas].sort((a, b) => a.w * a.h - b.w * b.h);
  const of = (n) => areas.find((a) => n.x >= a.x && n.x < a.x + a.w && n.y >= a.y && n.y < a.y + a.h);
  for (const a of [...areas].sort((p, q) => p.y - q.y || p.x - q.x)) out.push({ title: a.title, notes: loose.filter((n) => of(n) === a) });
  const rest = loose.filter((n) => !of(n));
  out.push({ title: out.some((g) => g.notes.length) ? T`Ohne Spalte oder Bereich` : '', notes: rest });
  return out.filter((g) => g.notes.length);
}

function cardSheets(all, board) {
  const notes = groups(board).flatMap((g) => g.notes), rows = [];
  for (let i = 0; i < notes.length; i += chosen.cols) {
    const row = h('div', { class: 'pb-cut', at: { '--cols': chosen.cols } }, notes.slice(i, i + chosen.cols).map((n) => {
      const text = chosen.text ? plain(n.body) : '', most = { 2: 420, 3: 240, 4: 140 }[chosen.cols];
      return h('article', { 'data-color': n.color }, n.cover ? h('img', { src: `${guest}/bilder/${n.cover}`, alt: '' }) : null, h('h3', { class: n.done ? 'is-done' : '' }, n.icon ? noteIcon(n.icon, 'size-5') : null, h('span', {}, n.title)),
        text ? h('p', {}, text.length > most ? `${text.slice(0, text.lastIndexOf(' ', most) > 0 ? text.lastIndexOf(' ', most) : most)} …` : text) : null, h('small', {}, facts(n).join(' · ')));
    }));
    rows.push(row);
  }
  flow(all, board.title, rows, 'is-cards');
}

function listSheets(all, board) {
  const blocks = [h('h1', { 'data-keep': '' }, board.title)];
  for (const g of groups(board)) {
    if (g.title) blocks.push(h('h2', { 'data-keep': '' }, `${g.title} (${g.notes.length})`));
    for (const n of g.notes) {
      const text = chosen.text ? plain(n.body).split(/\n{2,}/).filter((t) => t.trim()) : [];
      blocks.push(h('div', { class: 'pb-item', 'data-color': n.color, ...(text.length ? { 'data-keep': '' } : {}) }, h('i', { class: n.done ? 'is-done' : '' }, n.done ? '✓' : ''), h('div', {}, h('strong', {}, n.title), h('small', {}, facts(n).join(' · ')))));
      blocks.push(...text.map((t) => h('p', {}, t)));
    }
  }
  flow(all, board.title, blocks, 'is-list');
}

// ---- the preview
function pageRule() {
  const sheet = [...document.styleSheets].find((s) => s.href?.includes('/board.css'));
  const [w, hi] = size();
  // The browser adds its own lines only where there is a margin.
  const at = sheet.insertRule(`@page { size: ${w}mm ${hi}mm; margin: 0; }`, sheet.cssRules.length);
  return () => sheet.deleteRule(at);
}

export async function openPrint(board, narrow) {
  if (open) return;
  if (!chosen.kind || (narrow && chosen.kind === 'board')) chosen.kind = narrow ? 'list' : 'board';
  chosen.part = '';
  chosen.only = picked.size > 0;
  const before = document.activeElement, sheets = h('div', { class: 'pb-sheets', 'data-theme': 'admin' }), scroll = h('div', { class: 'pb-print-view' }, sheets);
  const bar = h('form', { class: 'pb-print-bar', onsubmit: (e) => { e.preventDefault(); print(); } });
  let gone = pageRule();
  const pick = (label, key, options, set) => h('label', { class: 'pb-print-pick' }, h('span', {}, label), h('select', { class: 'select select-sm', 'data-key': key, onchange: (e) => { set(e.target.value); draw(key); } }, options.map(([v, t, on]) => h('option', { value: v, selected: on }, t))));
  const check = (label, key) => h('label', { class: 'pb-print-check' }, h('input', { type: 'checkbox', class: 'checkbox checkbox-sm', 'data-key': key, checked: chosen[key], onchange: (e) => { chosen[key] = e.target.checked; draw(key); } }), label);
  const say = h('p', { class: 'pb-hint', role: 'status' }), go = h('button', { type: 'submit', class: 'btn btn-primary btn-sm' }, icon('printer'), T`Drucken oder als PDF sichern`);
  const fit = () => { const [w] = size(); sheets.style.zoom = Math.min(1, (scroll.clientWidth - 32) / (w * MM)); };
  function draw(key) {
    const k = chosen.kind;
    bar.replaceChildren(
      pick(T`Was`, 'kind', Object.entries(KINDS).filter(([v]) => !narrow || v !== 'board').map(([v, t]) => [v, t, v === k]), (v) => { chosen.kind = v; }),
      k === 'board' && board.areas.length ? pick(T`Ausschnitt`, 'part', [['', T`Ganze Tafel`, !chosen.part], ...board.areas.map((a) => [a.id, a.title, String(a.id) === chosen.part])], (v) => { chosen.part = v; }) : '',
      k === 'board' ? pick(T`Blätter`, 'sheets', [1, 2, 4, 9].map((n) => [n, n === 1 ? T`Ein Blatt` : T`${n} Blätter`, n === chosen.sheets]), (v) => { chosen.sheets = Number(v); }) : '',
      k === 'cards' ? pick(T`Größe`, 'cols', [[2, T`Groß`, chosen.cols === 2], [3, T`Mittel`, chosen.cols === 3], [4, T`Klein`, chosen.cols === 4]], (v) => { chosen.cols = Number(v); }) : '',
      pick(T`Papier`, 'paper', Object.keys(PAPERS).map((p) => [p, p, p === chosen.paper]), (v) => { chosen.paper = v; }),
      pick(T`Lage`, 'wide', [['', T`Hoch`, !chosen.wide[k]], ['1', T`Quer`, chosen.wide[k]]], (v) => { chosen.wide[k] = Boolean(v); }),
      k === 'board' ? '' : check(T`Text`, 'text'), k === 'board' ? '' : check(T`Erledigte`, 'done'), k !== 'board' && picked.size ? check(T`Nur ausgewählte (${picked.size})`, 'only') : '', check(T`Farben`, 'color'),
      h('span', { class: 'flex-1' }), go, h('button', { type: 'button', class: 'btn btn-sm', onclick: close }, T`Schließen`));
    gone(); gone = pageRule();
    sheets.replaceChildren();
    sheets.classList.toggle('is-plain', !chosen.color);
    fit();
    ({ board: boardSheets, cards: cardSheets, list: listSheets })[k](sheets, board);
    const all = [...sheets.children].filter((s) => s.querySelector('.pb-sheet-inner').childElementCount);
    sheets.replaceChildren(...all);
    all.forEach((s, i) => { s.querySelector('footer').lastChild.textContent = all.length > 1 ? T`Blatt ${i + 1} von ${all.length}` : ''; });
    const hidden = board.notes.some((n) => !passes(n));
    say.textContent = all.length ? [all.length === 1 ? T`Ein Blatt.` : T`${all.length} Blätter.`, hidden ? T`Der Filter gilt auch hier.` : null, k === 'board' && all.length > 1 ? T`Den Rand abschneiden und die Blätter aneinanderkleben.` : null].filter(Boolean).join(' ') : T`Hier gibt es nichts zu drucken.`;
    go.disabled = !all.length;
    if (key) bar.querySelector(`[data-key="${key}"]`)?.focus({ preventScroll: true });
  }
  const el = h('div', { class: 'pb-print', role: 'dialog', 'aria-modal': 'true', 'aria-label': T`Drucken` }, bar, say, scroll);
  const rest = [...document.body.children].filter((e) => !e.inert && e.id !== 'toasts' && e.tagName !== 'SCRIPT');
  function close() {
    gone();
    removeEventListener('resize', fit);
    removeEventListener('keydown', keys, true);
    el.remove();
    for (const e of rest) e.inert = false;
    open = null;
    before?.focus?.({ preventScroll: true });
  }
  // Before all others, whose keys would change the board.
  function keys(e) {
    if (e.ctrlKey || e.metaKey || e.altKey) return;
    if (e.key === 'Escape') { e.preventDefault(); close(); }
    e.stopPropagation();
  }
  open = { close };
  document.body.append(el);
  for (const e of rest) e.inert = true;
  addEventListener('resize', fit);
  addEventListener('keydown', keys, true);
  // Images and fonts have to be there, or the heights are wrong.
  await document.fonts.ready;
  draw('kind');
  if (sheets.querySelector('img')) {
    await Promise.all([...sheets.querySelectorAll('img')].map((i) => i.decode().catch(() => {})));
    if (open) draw('kind');
  }
}
export const closePrint = () => open?.close();
