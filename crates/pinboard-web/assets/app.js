// Web surface of Amiscara Pinboard. Everything it does goes through the
// operations of the API; there is no logic of its own about rights or done.
import { T } from './i18n.js';
import { h, icon, noteIcon, api, toast, menu, closeMenu, dueText, isLate, today, face, guest } from './ui.js';
import { boardPage, refreshBoard, leaveBoard } from './board.js';
import { settingsPage } from './settings.js';
import { setFull } from './view.js';
import { connected, follow } from './live.js';
import { minePage } from './talk.js';
import { calendarPage, reviewPage } from './plan.js';
import { commands, EXAMPLES } from './command.js';
import { sharePage } from './incoming.js';
import { startBell } from './notices.js';
import { newBoardDialog } from './many.js';
import { importDialog } from './import.js';
import { forest, navTree, reveal } from './tree.js';

const $ = (id) => document.getElementById(id);
export const app = { me: null, boards: [], page: '' };

export async function loadBoards() {
  if (guest) return;
  app.boards = (await api('board_list')).boards;
  renderMenu();
}

export function go(path) {
  if (path !== location.pathname + location.search) history.pushState(null, '', path);
  route();
}

function item(href, name, text, extra) {
  const active = location.pathname === href;
  return h('li', {}, h('a', { href, class: active ? 'menu-active' : '', 'aria-current': active ? 'page' : null },
    icon(name, 'size-4'), h('span', { class: 'sn-label' }, text), extra));
}

function group(title, items) {
  if (!items.length) return null;
  if (!title) return h('div', { class: 'sn-group' }, h('ul', { class: 'menu w-full gap-1 p-0' }, items));
  return h('details', { open: true, class: 'sn-group' },
    h('summary', { class: 'flex cursor-pointer list-none items-center justify-between rounded-field px-2 py-2 text-[11px] font-semibold uppercase tracking-wider text-base-content/50 hover:text-base-content' }, title, icon('minus', 'size-3.5')),
    h('ul', { class: 'menu w-full gap-1 p-0' }, items));
}

function renderMenu() {
  const path = location.pathname;
  const area = path.startsWith('/einstellungen') ? 'settings' : path === '/faellig' ? 'due' : path === '/meine' ? 'mine' : path === '/kalender' ? 'plan' : path === '/rueckblick' ? 'review' : 'boards';
  const rail = (id, href, name, text) => h('div', { class: 'tooltip tooltip-right tooltip-primary', 'data-tip': text },
    h('a', { href, class: `btn btn-ghost btn-square rail-item${area === id ? ' rail-active' : ''}`, 'aria-label': text, 'aria-current': area === id ? 'true' : null }, icon(name, 'size-5')));
  $('rail').replaceChildren(
    h('a', { href: '/', class: 'rail-brand', 'aria-label': T`Pinboard, zur Übersicht` }, h('img', { src: '/assets/mark.svg', width: 34, height: 34, alt: '' })),
    rail('boards', '/', 'square-kanban', T`Boards`), rail('mine', '/meine', 'user', T`Meine Zettel`), rail('due', '/faellig', 'calendar-clock', T`Fällig`), rail('plan', '/kalender', 'calendar-days', T`Kalender`), rail('review', '/rueckblick', 'chart-column', T`Rückblick`), rail('settings', '/einstellungen/darstellung', 'settings', T`Einstellungen`),
    h('span', { class: 'flex-1' }),
    h('button', { type: 'button', class: 'rail-user cursor-pointer', 'aria-label': T`Benutzermenü, ${app.me.name}`, onclick: (e) => menu(e.currentTarget, [
      { title: app.me.name },
      { icon: 'key-round', text: T`Mein Zugang`, run: () => go('/einstellungen/zugaenge') },
      { icon: 'log-out', text: T`Abmelden`, run: async () => { await fetch('/api/logout', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: '{}' }); location.href = '/anmelden'; } },
    ]) }, face({ name: app.me.name }, true)));

  const link = (b) => {
    const href = `/board/${b.id}`;
    const active = path === href || (path === '/' && b.id === home()?.id);
    return h('a', { href, class: active ? 'menu-active' : '', 'aria-current': active ? 'page' : null }, b.icon ? noteIcon(b.icon, 'size-4') : icon(b.id === home()?.id ? 'layout-grid' : b.template ? 'layout-template' : 'square-kanban', 'size-4'),
      h('span', { class: 'sn-label' }, b.title), h('span', { class: 'badge badge-sm badge-ghost ml-auto tabular-nums' }, `${b.done}/${b.total}`));
  };
  const trees = forest(app.boards);
  const again = (id) => { renderMenu(); document.querySelector(`#subnav-groups [data-branch="${id}"] .pb-twist`)?.focus(); };
  const groups = area === 'settings'
    ? [group('', [item('/einstellungen/darstellung', 'palette', T`Darstellung`), item('/einstellungen/zugaenge', 'key-round', T`Mein Zugang`), item('/einstellungen/benachrichtigungen', 'bell', T`Benachrichtigungen`), item('/einstellungen/verbindungen', 'plug-zap', T`Verbindungen`), item('/einstellungen/papierkorb', 'trash-2', T`Papierkorb`)]),
      app.me.is_admin ? group(T`Verwaltung`, [item('/einstellungen/personen', 'user', T`Personen`), item('/einstellungen/gruppen', 'users', T`Gruppen`), item('/einstellungen/dienste', 'plug-zap', T`Dienste`), item('/einstellungen/ki', 'sparkles', T`KI`), item('/einstellungen/postfach', 'mail', T`Postfach`), item('/einstellungen/sicherung', 'archive', T`Sicherung`)]) : null]
    : [group('', navTree(trees.filter((t) => t.board.own), link, again)), group(T`Mit mir geteilt`, navTree(trees.filter((t) => !t.board.own), link, again))];
  $('subnav').replaceChildren(
    h('div', { class: 'sn-head flex h-12 shrink-0 items-center gap-1 px-4' }, h('span', { id: 'subnav-title', class: 'flex-1 text-lg font-semibold tracking-tight' }, area === 'settings' ? T`Einstellungen` : T`Boards`)),
    h('nav', { id: 'subnav-groups', class: 'sn-groups min-h-0 flex-1 overflow-y-auto px-2 pb-3', 'aria-label': area === 'settings' ? T`Einstellungen` : T`Boards` }, groups,
      area === 'settings' ? null : h('ul', { class: 'menu w-full p-0' }, h('li', {}, h('button', { type: 'button', onclick: newBoard }, icon('plus', 'size-4'), T`Board anlegen`)))),
    h('div', { class: 'sn-foot mx-4 mb-3 text-[11px] text-base-content/40' }, h('div', {}, `${app.me.name}${app.me.is_admin ? T`, Verwaltung` : ''}`), T`Version ${document.body.dataset.version}`));
}

export const home = () => app.boards.find((b) => b.own && !b.parent_id) || app.boards.find((b) => b.own) || app.boards[0];

const opens = async (made) => { await loadBoards(); go(`/board/${made.id}`); };
export const importBoards = () => importDialog(null, opens);
export const newBoard = () => newBoardDialog(app.boards, null, opens);

export function crumbs(steps) {
  return h('nav', { class: 'admin-crumbs min-w-0', 'aria-label': T`Brotkrumen` }, h('ol', {}, steps.map((s, i) => h('li', {},
    s.href ? h('a', { href: s.href }, i ? null : icon(s.icon || 'square-kanban', 'size-3.5'), h('span', { class: 'truncate' }, s.text))
      : h('span', { 'aria-current': 'page' }, i ? null : icon(s.icon || 'square-kanban', 'size-3.5'), h('span', { class: 'truncate' }, s.text))))));
}

/** A page of text and forms, in the narrow width of Toolwerk UI. */
export const page = (steps, ...content) => framed('max-w-3xl', steps, content);
/** For a calendar, which needs the room. */
export const widePage = (steps, ...content) => framed('max-w-6xl', steps, content);
function framed(width, steps, content) {
  document.title = T`${steps.at(-1).text} · Pinboard`;
  const stage = $('stage');
  stage.className = 'admin-stage';
  stage.replaceChildren(h('main', { class: 'mx-auto w-full min-w-0 max-w-screen-2xl p-4 lg:p-6' }, h('div', { class: `mx-auto w-full min-w-0 ${width}` },
    h('div', { class: 'mb-4 lg:mb-6' }, crumbs(steps)), h('h1', { class: 'sr-only' }, steps.at(-1).text), content)));
}

async function duePage() {
  const { notes } = await api('due_list', { until: today(7) });
  page([{ text: T`Fällig`, icon: 'calendar-clock' }], h('section', { class: 'admin-card' },
    h('div', { class: 'admin-card-head' }, h('h2', { class: 'pb-card-title' }, T`Bis in sieben Tagen`)),
    h('div', { class: 'p-5' }, notes.length ? notes.map((n) => h('a', { class: 'pb-row', href: `/board/${n.board_id}?zettel=${n.id}` },
      h('div', {}, n.title, h('small', {}, n.board)), h('span', { class: isLate(n) ? 'text-error font-medium' : '' }, dueText(n)))) : h('p', { class: 'pb-hint' }, T`Nichts fällig.`))));
}

async function route() {
  closeMenu();
  leaveBoard();
  // A read link opens one board and nothing else.
  if (guest) return boardPage('lesen', Number(new URLSearchParams(location.search).get('zettel')) || null).catch((e) => toast(e.message, true));
  $('nav').checked = false;
  const path = location.pathname;
  if (path !== '/' && !path.startsWith('/board/')) setFull(false);
  if (path.startsWith('/board/')) reveal(app.boards, decodeURIComponent(path.slice(7)));
  renderMenu();
  const quiet = () => {};
  if (path !== '/' && !path.startsWith('/board/')) follow('', { change: quiet, people: quiet, again: quiet });
  try {
    if (path.startsWith('/einstellungen/')) await settingsPage(path.split('/')[2]);
    else if (path === '/faellig') await duePage();
    else if (path === '/meine') await minePage();
    else if (path === '/kalender') await calendarPage();
    else if (path === '/rueckblick') await reviewPage();
    else if (path === '/teilen') await sharePage();
    else {
      const id = path.startsWith('/board/') ? decodeURIComponent(path.slice(7)) : home()?.id;
      if (id) await boardPage(id, Number(new URLSearchParams(location.search).get('zettel')) || null);
      else page([{ text: T`Boards` }], h('p', { class: 'pb-hint' }, T`Du hast noch kein Board. Leg eins an oder lass dir eins freigeben.`), h('p', { class: 'mt-4' }, h('button', { class: 'btn btn-primary', onclick: newBoard }, T`Board anlegen`)));
    }
  } catch (e) {
    page([{ text: T`Nicht gefunden` }], h('div', { role: 'alert', class: 'alert alert-error alert-soft' }, e.message));
  }
}

function search() {
  const input = h('input', { type: 'search', placeholder: T`Suchen oder ausführen`, role: 'combobox', 'aria-expanded': 'false', 'aria-controls': 'results', 'aria-label': T`Suchen oder ausführen`, 'aria-autocomplete': 'list', autocomplete: 'off', spellcheck: 'false' });
  const list = h('div', { id: 'results', role: 'listbox', class: 'pb-results', hidden: true });
  const rowsNow = () => [...list.querySelectorAll('[role=option]')];
  const close = () => { list.hidden = true; input.setAttribute('aria-expanded', 'false'); input.removeAttribute('aria-activedescendant'); };
  const show = (...parts) => {
    list.replaceChildren(...parts.flat().filter(Boolean));
    list.hidden = false;
    input.setAttribute('aria-expanded', 'true');
    // What Enter takes is marked from the start.
    choose(0);
  };
  const choose = (n) => rowsNow().forEach((r, i) => { r.id = `result-${i}`; r.setAttribute('aria-selected', String(i === n)); if (i === n) { input.setAttribute('aria-activedescendant', r.id); r.scrollIntoView({ block: 'nearest' }); } });
  const head = (text, rows) => (rows.length ? [h('div', { class: 'pb-menu-title' }, text), ...rows] : []);
  const doing = (c) => h('button', { type: 'button', role: 'option', 'aria-selected': 'false', tabindex: -1, onclick: () => { input.value = ''; close(); input.blur(); c.run(); } }, icon(c.icon), h('span', {}, c.text, c.sub ? h('small', {}, c.sub) : null));
  let timer, turn = 0;
  const hints = () => { turn++; show(h('div', { class: 'pb-menu-title' }, T`Das geht hier`), EXAMPLES.map(([text, sub]) => h('button', { type: 'button', class: 'pb-example', tabindex: -1, onclick: () => { input.value = text; input.focus(); look(); } }, h('span', {}, h('kbd', {}, text), h('small', {}, sub))))); };
  const look = async () => {
    const q = input.value.trim(), mine = ++turn;
    if (!q) return hints();
    const [hits, todo] = await Promise.all([api('search', { query: q.slice(0, 200) }), commands(q)]);
    if (mine !== turn) return;
    const row = (href, text, sub) => h('a', { href, role: 'option', 'aria-selected': 'false', tabindex: -1 }, text, sub ? h('small', {}, sub) : null);
    const found = [...hits.boards.map((b) => row(`/board/${b.id}`, b.title, T`Board`)), ...hits.notes.map((n) => row(`/board/${n.board_id}?zettel=${n.id}`, n.title, n.archived ? T`${n.board}, im Archiv` : n.done ? T`${n.board}, erledigt` : n.board))];
    const first = todo.first.map(doing), after = todo.after.map(doing);
    if (!found.length && !first.length && !after.length) return show(h('p', {}, T`Nichts gefunden für „${q}“.`));
    show(head(T`Ausführen`, first), first.length ? head(T`Gefunden`, found) : found, head(T`Ausführen`, after));
  };
  // A quick Enter waits for what belongs to the text.
  let pending = Promise.resolve();
  input.addEventListener('input', () => { clearTimeout(timer); turn++; pending = new Promise((done) => { timer = setTimeout(() => look().finally(done), 180); }); });
  input.addEventListener('focus', () => { if (input.value.trim()) look(); else hints(); });
  input.addEventListener('keydown', async (e) => {
    if (e.key === 'Escape') { if (input.value) { input.value = ''; hints(); } else { close(); input.blur(); } }
    if (e.key === 'Enter' && !e.isComposing) { e.preventDefault(); await pending; rowsNow().find((r) => r.getAttribute('aria-selected') === 'true')?.click(); }
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      e.preventDefault();
      const rows = rowsNow(), at = rows.findIndex((r) => r.getAttribute('aria-selected') === 'true');
      if (rows.length) choose((at + (e.key === 'ArrowDown' ? 1 : -1) + rows.length) % rows.length);
    }
  });
  list.addEventListener('click', (e) => { if (e.target.closest('a')) { input.value = ''; close(); } });
  document.addEventListener('pointerdown', (e) => { if (!$('gsearch').contains(e.target)) close(); });
  addEventListener('keydown', (e) => { if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === 'k') { e.preventDefault(); setFull(false); input.focus(); input.select(); } });
  $('gsearch').append(h('label', { class: 'admin-search' }, icon('search', 'size-4'), input), list);
}

document.addEventListener('click', (e) => {
  const a = e.target.closest('a[href^="/"]');
  if (guest || !a || e.defaultPrevented || e.metaKey || e.ctrlKey || e.shiftKey || e.button || a.getAttribute('href').match(/^\/(bilder|anhaenge)\//)) return;
  e.preventDefault();
  document.querySelectorAll('dialog[open]').forEach((d) => d.close());
  history.pushState(null, '', a.getAttribute('href'));
  route();
});
addEventListener('popstate', route);

function themeButton() {
  const b = $('theme-toggle'), dark = document.documentElement.dataset.theme === 'admin-dark';
  b.setAttribute('aria-label', dark ? T`Helles Design einschalten` : T`Dunkles Design einschalten`);
  b.replaceChildren(icon(dark ? 'sun' : 'moon', 'size-5'));
}
$('theme-toggle').addEventListener('click', () => { window.pinboardLook.set({ theme: document.documentElement.dataset.theme === 'admin-dark' ? 'light' : 'dark' }); themeButton(); });
new MutationObserver(themeButton).observe(document.documentElement, { attributes: true, attributeFilter: ['data-theme'] });

// Others work on the same board: look for changes while the page is seen.
// The stream tells it at once; asking is for the time without one.
setInterval(() => { if (!document.hidden && !connected()) refreshBoard().catch(() => {}); }, guest ? 15000 : 4000);
document.addEventListener('visibilitychange', () => { if (!document.hidden) refreshBoard().catch(() => {}); });

(async () => {
  themeButton();
  if (guest) return route();
  $('menu-open').append(icon('menu', 'size-5'));
  app.me = await (await fetch('/api/me')).json();
  search();
  await loadBoards();
  await route();
  startBell();
})().catch((e) => toast(e.message, true));
