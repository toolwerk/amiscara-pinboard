import { T, LOCALE } from './i18n.js';
// Small helpers: elements, API, menus, dialogs, texts.
const sprite = document.body.dataset.sprite;
const SVG = 'http://www.w3.org/2000/svg';

/** Builds an element. Text always goes in as text, never as HTML. */
export function h(tag, props = {}, ...children) {
  const el = document.createElement(tag);
  for (const [k, v] of Object.entries(props)) {
    if (v === null || v === undefined || v === false) continue;
    if (k.startsWith('on')) el.addEventListener(k.slice(2), v);
    else if (k === 'class') el.className = v;
    else if (k === 'at') { for (const [p, q] of Object.entries(v)) el.style.setProperty(p, q); }
    else if (['value', 'checked', 'selected', 'disabled', 'hidden', 'open', 'required'].includes(k)) el[k] = v;
    else el.setAttribute(k, v);
  }
  el.append(...children.flat(9).filter((c) => c !== null && c !== undefined && c !== false));
  return el;
}

export function icon(name, size = 'size-4') {
  const svg = document.createElementNS(SVG, 'svg'), use = document.createElementNS(SVG, 'use');
  svg.setAttribute('class', `lucide ${size}`);
  svg.setAttribute('stroke-width', '2');
  svg.setAttribute('aria-hidden', 'true');
  use.setAttribute('href', `${sprite}#${name}`);
  svg.append(use);
  return svg;
}

/** The icon of a note; its drawings are a file of their own. */
export function noteIcon(name, size) {
  const svg = icon(name, size);
  svg.firstChild.setAttribute('href', `/assets/note-icons.svg#${name}`);
  return svg;
}

/** With a read link: its address, and everything comes from below it. */
export const guest = document.body.dataset.guest ? location.pathname.split('/').slice(0, 3).join('/') : '';
/** What a guest may ask; the rest stays silent, there is nothing to do. */
async function guestApi(op, args) {
  const path = op === 'board_get' ? `board${args.known_version === undefined ? '' : `?known=${args.known_version}`}` : op === 'note_get' ? `zettel/${args.note}` : null;
  if (!path) return {};
  const r = await fetch(`${guest}/${path}`).catch(() => { throw new Error(T`Der Server antwortet nicht. Bitte versuch es noch einmal.`); });
  // The link has ended: the page says so.
  if (r.status === 404 && op === 'board_get') location.reload();
  const body = await r.json();
  if (!r.ok) throw Object.assign(new Error(body.error.message), { code: body.error.code });
  return body;
}

// Whoever leaves the page breaks off what is still under way. Firefox reports
// that as an error, which nobody needs to read. A download only looks like
// leaving, so it counts for a moment.
let leaving = 0;
addEventListener('beforeunload', () => { leaving = Date.now(); });

export async function api(op, args = {}) {
  if (guest) return guestApi(op, args);
  let r, body;
  try {
    r = await fetch(`/api/v1/${op}`, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(args) });
    body = await r.json();
  } catch {
    if (Date.now() - leaving < 3000) return new Promise(() => {});
    throw new Error(T`Der Server antwortet nicht. Bitte versuch es noch einmal.`);
  }
  if (r.status === 401) { location.href = '/anmelden'; }
  if (!r.ok) throw Object.assign(new Error(body.error.message), { code: body.error.code });
  return body;
}

export function toast(text, error = false, action = null) {
  const el = h('div', { class: `alert ${error ? 'alert-error' : ''}` }, h('span', {}, text),
    action ? h('button', { type: 'button', class: 'btn btn-sm', onclick: () => { el.remove(); action.run(); } }, action.text) : null);
  // Only the last one counts; a failure stays until its time is over.
  document.querySelectorAll('#toasts > :not(.alert-error)').forEach((old) => old.remove());
  document.getElementById('toasts').append(el);
  setTimeout(() => el.remove(), error || action ? 7000 : 3500);
}
addEventListener('unhandledrejection', (e) => { toast(e.reason?.message || T`Das hat nicht geklappt.`, true); });

let open = null;
/** A button that was drawn anew while its menu was open is still the same. */
const sameAnchor = (el) => open.anchor === el || Boolean(open.anchor.dataset.menu && open.anchor.dataset.menu === el.dataset.menu);
export function closeMenu() {
  open?.el.remove();
  open?.anchor?.focus?.({ preventScroll: true });
  open = null;
}

/** A menu at an element. Entries: {title}, {line}, {node}, {icon,text,sub,run,checked}. */
export function menu(anchor, entries) {
  const again = open && sameAnchor(anchor);
  closeMenu();
  if (again) return;
  const el = h('div', { class: 'pb-menu', role: 'menu' }, entries.filter(Boolean).map((e) => e.title ? h('div', { class: 'pb-menu-title' }, e.title)
    : e.line ? h('hr') : e.node ? e.node
      : h('button', { type: 'button', role: e.checked === undefined ? 'menuitem' : 'menuitemradio', 'aria-checked': e.checked === undefined ? null : String(e.checked), onclick: () => { closeMenu(); e.run(); } },
        e.checked === undefined ? icon(e.icon) : h('input', { type: 'radio', class: 'radio radio-sm', checked: e.checked, tabindex: -1, 'aria-hidden': 'true' }), h('span', {}, e.text, e.sub ? h('small', {}, e.sub) : null))));
  (anchor.closest('dialog') || document.body).append(el);
  const a = anchor.getBoundingClientRect(), m = el.getBoundingClientRect();
  el.style.left = `${Math.max(8, Math.min(a.right - m.width, innerWidth - m.width - 8))}px`;
  el.style.top = `${a.bottom + m.height + 8 > innerHeight ? Math.max(8, a.top - m.height - 4) : a.bottom + 4}px`;
  open = { el, anchor };
  const stops = () => [...el.querySelectorAll('button, input:not([tabindex])')];
  stops()[0]?.focus({ preventScroll: true });
  el.addEventListener('keydown', (e) => {
    const all = stops(), i = all.indexOf(document.activeElement);
    if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); closeMenu(); }
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') { e.preventDefault(); all[(i + (e.key === 'ArrowDown' ? 1 : -1) + all.length) % all.length].focus(); }
  });
}
document.addEventListener('pointerdown', (e) => { if (open && !open.el.contains(e.target) && !open.anchor.contains(e.target) && !(e.target.closest('[data-menu]') && sameAnchor(e.target.closest('[data-menu]')))) closeMenu(); });

export function modal(box, onclose) {
  const d = h('dialog', { class: 'modal' }, box, h('form', { method: 'dialog', class: 'modal-backdrop' }, h('button', { 'aria-label': T`Schließen` })));
  d.addEventListener('close', () => { closeMenu(); d.remove(); onclose?.(); });
  document.body.append(d);
  d.showModal();
  return d;
}

export const closeButton = () => h('button', { type: 'button', class: 'btn btn-ghost btn-square btn-sm', 'aria-label': T`Schließen`, onclick: (e) => e.currentTarget.closest('dialog').close() }, icon('x', 'size-5'));

export function dialog(title, ...content) {
  return modal(h('div', { class: 'modal-box' }, h('div', { class: 'pb-dialog-head' }, h('h2', {}, title), closeButton()), content));
}

export function confirmDialog(title, text, button, run) {
  const d = dialog(title, h('p', {}, text), h('div', { class: 'pb-actions mt-4' }, h('span', { class: 'flex-1' }),
    h('button', { type: 'button', class: 'btn', onclick: () => d.close() }, T`Abbrechen`),
    h('button', { type: 'button', class: 'btn btn-error', onclick: async () => { await run(); d.close(); } }, button)));
}

/** Asks for one line of text. */
export function ask(title, label, value, button, run) {
  const input = h('input', { class: 'input w-full', id: 'ask', value, maxlength: 120, required: true });
  const d = dialog(title, h('form', { onsubmit: async (e) => { e.preventDefault(); await run(input.value); d.close(); } },
    h('div', { class: 'fieldset' }, h('label', { class: 'fieldset-legend', for: 'ask' }, label), input),
    h('div', { class: 'pb-actions mt-4' }, h('span', { class: 'flex-1' }), h('button', { type: 'submit', class: 'btn btn-primary' }, button))));
  input.select();
}

export const initials = (name) => { const p = name.trim().split(/\s+/); return (p.length > 1 ? p[0][0] + p.at(-1)[0] : name.slice(0, 2)).toUpperCase(); };
export const face = (who, single) => h('span', { class: `pb-face${single ? ' is-single' : ''}`, 'data-kind': who.kind, title: who.name, 'aria-hidden': 'true' }, who.kind === 'service' ? T`KI` : initials(who.name));

// Made once: the browser takes longer for a format than for a date.
const DAY = new Intl.DateTimeFormat(LOCALE, { weekday: 'short', day: 'numeric', month: 'short' });
const DAY_AND_YEAR = new Intl.DateTimeFormat(LOCALE, { weekday: 'short', day: 'numeric', month: 'short', year: 'numeric' });
const TIME = new Intl.DateTimeFormat(LOCALE, { day: 'numeric', month: 'short', hour: '2-digit', minute: '2-digit' });

/** Date of the calendar here, not in UTC. */
export function today(plus = 0) {
  const d = new Date();
  d.setDate(d.getDate() + plus);
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`;
}
export function dateText(iso) {
  if (iso === today()) return T`Heute`;
  if (iso === today(1)) return T`Morgen`;
  const d = new Date(`${iso}T12:00:00`);
  return (d.getFullYear() === new Date().getFullYear() ? DAY : DAY_AND_YEAR).format(d);
}
const clock = () => { const d = new Date(); return `${String(d.getHours()).padStart(2, '0')}:${String(d.getMinutes()).padStart(2, '0')}`; };
/** When a note is due, with its time: „Morgen, 15:00“. */
export const dueText = (n) => (n.due_time ? `${dateText(n.due)}, ${n.due_time}` : dateText(n.due));
export const isLate = (n) => Boolean(n.due) && !n.done && (n.due < today() || (n.due === today() && Boolean(n.due_time) && n.due_time < clock()));
export const timeText = (iso) => TIME.format(new Date(iso));
export const CHANNELS = { web: T`im Browser`, api: T`über die API`, cli: T`über die Command Line`, mcp: T`per MCP`, nextcloud: T`aus Nextcloud`, github: T`von GitHub`, mail: T`per Mail`, auto: T`von selbst` };
export const COLORS = { yellow: T`Gelb`, blue: T`Blau`, green: T`Grün`, pink: T`Rosa`, white: T`Weiß` };
/** What one may do with a board, or with a note that says its board's right. */
export const mayEdit = (b) => b?.role === 'edit' || b?.role === 'manage';
export const ROLES = { read: T`Lesen`, comment: T`Kommentieren`, edit: T`Bearbeiten`, manage: T`Verwalten` };
export const roleSelect = (value, label, change) => h('select', { class: 'select w-auto', 'aria-label': label, onchange: (e) => change(e.target.value) },
  Object.entries(ROLES).map(([v, t]) => h('option', { value: v, selected: v === value }, t)));
