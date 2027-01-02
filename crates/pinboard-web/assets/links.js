// Links to Nextcloud and GitHub: on a card, in the dialog of a note, for a
// whole board and the page with the own connections.
import { T } from './i18n.js';
import { h, icon, api, toast, menu, dialog, confirmDialog } from './ui.js';

const KINDS = { task: ['list-checks', T`Aufgabe`], event: ['calendar-days', T`Termin`], issue: ['code-xml', 'Issue'] };
const label = (l) => (l.kind === 'issue' ? T`Issue${l.number ? ` ${l.number}` : ''}` : KINDS[l.kind][1]);
const state = (l, note) => l.error || (l.state === 'ok' ? null : l.kind === 'event' && !note.due ? T`wartet auf eine Fälligkeit` : T`wird abgeglichen`);

/** Small signs on a card. */
export const linkMarks = (n) => n.links.map((l) => h('span', { title: `${label(l)} in ${l.place}${l.error ? `: ${l.error}` : ''}` },
  icon(l.error ? 'triangle-alert' : KINDS[l.kind][0], 'size-3.5'), l.kind === 'issue' && l.number ? `#${l.number}` : label(l)));

export function linkRows(note, may, again) {
  const rows = note.links.map((l) => h('div', { class: 'pb-row' }, icon(KINDS[l.kind][0]), h('div', {}, label(l), h('small', {}, T`${l.place}, über ${l.account}`), state(l, note) ? h('small', { class: l.error ? 'text-error' : '' }, state(l, note)) : null),
    l.kind === 'issue' && may ? h('button', { type: 'button', class: 'btn btn-ghost btn-square btn-sm', 'aria-haspopup': 'menu', 'aria-label': T`Kommentare von ${label(l)}`, title: T`Kommentare`, onclick: (e) => menu(e.currentTarget, [
      { title: l.comments ? T`Kommentare gehen mit` : T`Kommentare bleiben hier` },
      { icon: 'messages-square', text: l.comments ? T`Nicht mehr abgleichen` : T`Kommentare abgleichen`, sub: l.comments ? T`Was schon dort steht, bleibt` : T`In beide Richtungen, ab jetzt. In einem öffentlichen Repo liest sie jeder`, run: async () => { await api('link_comments', { link: l.id, comments: !l.comments }); await again(); } },
    ]) }, icon('messages-square')) : null,
    l.url ? h('a', { class: 'btn btn-ghost btn-square btn-sm', href: l.url, target: '_blank', rel: 'noopener noreferrer', 'aria-label': T`${label(l)} bei GitHub öffnen` }, icon('external-link')) : null,
    may ? h('button', { type: 'button', class: 'btn btn-ghost btn-square btn-sm', 'aria-label': T`Verknüpfung mit ${label(l)} lösen`, onclick: () => {
      const run = async () => { await api('link_remove', { link: l.id }); await again(); };
      if (l.kind === 'issue') return run();
      confirmDialog(T`Verknüpfung lösen`, T`${l.kind === 'task' ? T`Die Aufgabe` : T`Der Termin`} verschwindet damit aus Nextcloud. Der Zettel bleibt.`, T`Verknüpfung lösen`, run);
    } }, icon('unlink')) : null));
  const open = Object.keys(KINDS).filter((k) => !note.links.some((l) => l.kind === k));
  if (may && open.length) {
    rows.push(h('button', { type: 'button', class: 'btn btn-sm', 'aria-haspopup': 'menu', onclick: (e) => menu(e.currentTarget, open.map((k) => ({ icon: KINDS[k][0],
      text: { task: T`Aufgabe in Nextcloud`, event: T`Termin in Nextcloud`, issue: T`Issue bei GitHub` }[k], sub: k === 'event' && !note.due ? T`Braucht eine Fälligkeit` : null, run: () => link(note, k, again) }))) }, icon('link'), T`Verknüpfen`));
  }
  return rows;
}

const field = (id, text, input, hint) => h('div', { class: 'fieldset' }, h('label', { class: 'fieldset-legend', for: id }, text), input, hint ? h('p', { class: 'label' }, hint) : null);
const foot = (text) => h('div', { class: 'pb-actions' }, h('span', { class: 'flex-1' }), h('button', { type: 'submit', class: 'btn btn-primary' }, text));

/** Somebody may link soon: calendars, lists and repositories are read again. */
export const refreshLists = () => api('connection_refresh').catch(() => {});

/** The own connections with what is there right now. Waits for the service,
    but not for long; then the list known so far has to do. */
async function own(kind) {
  const mine = async () => (await api('connection_list')).connections.filter((c) => c.own && c.kind === kind);
  await refreshLists();
  let all = await mine(), wait = null, left = false;
  const until = Date.now() + 6000, slow = Date.now() + 300;
  while (all.some((c) => c.refreshing) && Date.now() < until && !left) {
    if (!wait && Date.now() > slow) {
      wait = dialog(kind === 'github' ? T`Repos werden geladen` : T`Listen werden geladen`, h('p', { class: 'pb-hint', role: 'status' }, T`Einen Moment, ich frage nach dem aktuellen Stand.`));
      wait.addEventListener('close', () => { left = true; });
    }
    await new Promise((r) => { setTimeout(r, 150); });
    all = await mine();
  }
  if (left) return null;
  wait?.close();
  return all;
}
function nothing(kind) {
  dialog(T`Noch keine Verbindung zu ${kind === 'github' ? 'GitHub' : 'Nextcloud'}`, h('p', {}, T`Verbinde zuerst dein Konto. Danach kannst du Zettel verknüpfen.`),
    h('div', { class: 'pb-actions mt-4' }, h('span', { class: 'flex-1' }), h('a', { class: 'btn btn-primary', href: '/einstellungen/verbindungen' }, T`Zu den Verbindungen`)));
}
/** Repositories to choose from, and any other to type. */
function repoInput(connections, value = '') {
  const names = [...new Set(connections.flatMap((c) => c.targets.map((t) => t.name)))];
  return [h('input', { class: 'input w-full', id: 'repo', required: true, value, placeholder: T`besitzer/name`, list: 'repos', autocomplete: 'off', spellcheck: 'false' }), h('datalist', { id: 'repos' }, names.map((n) => h('option', { value: n })))];
}
const which = (all) => (all.length > 1 ? field('connection', T`Verbindung`, h('select', { class: 'select w-full', id: 'connection' }, all.map((c) => h('option', { value: c.id }, `${c.name}${c.username ? `, ${c.username}` : ''}`)))) : null);
const chosen = (all) => document.getElementById('connection')?.value || all[0].id;

async function link(note, kind, again) {
  const all = await own(kind === 'issue' ? 'github' : 'nextcloud');
  if (!all) return;
  if (!all.length) return nothing(kind === 'issue' ? 'github' : 'nextcloud');
  let d;
  const make = async (args) => { await api('link_create', { note: note.id, kind, ...args }); d?.close(); await again(); };
  if (kind === 'issue') {
    const number = h('input', { class: 'input w-full', id: 'issue', type: 'number', min: 1 }), words = h('input', { type: 'checkbox', class: 'checkbox' });
    d = dialog(T`Mit einem Issue verknüpfen`, h('form', { class: 'pb-cards', onsubmit: async (e) => { e.preventDefault(); await make({ connection: chosen(all), target: document.getElementById('repo').value, ...(number.value ? { issue: Number(number.value) } : {}), comments: words.checked }); } },
      which(all), field('repo', T`Repo`, repoInput(all, note.repo || '')), field('issue', T`Nummer eines vorhandenen Issues`, number, T`Leer: Aus dem Zettel wird ein neues Issue. In einem öffentlichen Repo liest es jeder.`), also(words), foot(T`Verknüpfen`)));
    return;
  }
  const fits = all.flatMap((c) => c.targets.filter((t) => t[kind === 'task' ? 'tasks' : 'events']).map((t) => ({ connection: c.id, target: t.id, name: t.name, at: c.name })));
  if (!fits.length) { toast(kind === 'task' ? T`In deiner Nextcloud gibt es keine Aufgabenliste. Leg dort eine an und versuch es dann noch einmal.` : T`In deiner Nextcloud gibt es keinen Kalender, in den du schreiben darfst.`, true); return; }
  if (fits.length === 1) return make({ connection: fits[0].connection, target: fits[0].target });
  d = dialog(kind === 'task' ? T`In welche Aufgabenliste?` : T`In welchen Kalender?`, fits.map((f) => h('div', { class: 'pb-row' }, h('div', {}, f.name, h('small', {}, f.at)), h('button', { type: 'button', class: 'btn btn-sm', onclick: () => make({ connection: f.connection, target: f.target }) }, T`Verknüpfen`))));
}

const also = (box) => h('label', { class: 'flex gap-3' }, box, h('span', {}, T`Auch Kommentare abgleichen`, h('small', { class: 'pb-hint block' }, T`In beide Richtungen. In einem öffentlichen Repo liest sie jeder.`)));

/** A whole board with a repository. */
export async function boardRepo(board, again) {
  const now = board.repo, all = await own('github');
  if (!all) return;
  if (!all.length && !now) return nothing('github');
  const create = h('input', { type: 'checkbox', class: 'checkbox', checked: now?.create_issues || false }), words = h('input', { type: 'checkbox', class: 'checkbox', checked: now?.comments || false });
  const d = dialog(T`Mit GitHub-Repo verbinden`, h('form', { class: 'pb-cards', onsubmit: async (e) => {
    e.preventDefault();
    await api('board_repo_set', { board: board.id, connection: chosen(all), repo: document.getElementById('repo').value, create_issues: create.checked, comments: words.checked });
    d.close(); toast(T`Verbunden. Offene Issues erscheinen gleich als Zettel.`); await again();
  } },
  now ? h('p', { class: now.error ? 'text-error' : 'pb-hint' }, now.error || (now.imported ? T`Verbunden mit ${now.repo}, über ${now.account}.` : T`${now.repo} wird gerade eingelesen.`)) : null,
  all.length ? [which(all), field('repo', T`Repo`, repoInput(all, now?.repo || ''), T`Alle offenen Issues werden zu Zetteln. Änderungen gehen danach in beide Richtungen.`),
    h('label', { class: 'flex gap-3' }, create, h('span', {}, T`Neue Zettel auch als Issue anlegen`, h('small', { class: 'pb-hint block' }, T`Etwa eine Minute nach der letzten Änderung. In einem öffentlichen Repo liest sie jeder.`))), also(words)] : null,
  h('div', { class: 'pb-actions' }, now ? h('button', { type: 'button', class: 'btn', onclick: async () => { await api('board_repo_remove', { board: board.id }); d.close(); toast(T`Verbindung gelöst. Zettel und Issues bleiben.`); await again(); } }, T`Verbindung lösen`) : null,
    h('span', { class: 'flex-1' }), all.length ? h('button', { type: 'submit', class: 'btn btn-primary' }, now ? T`Speichern` : T`Verbinden`) : null)));
}

// ---- the own connections
let timer;
export async function connectionsPage(show, card) {
  clearTimeout(timer);
  const { connections } = await api('connection_list');
  const again = () => connectionsPage(show, card);
  const add = (kind) => {
    const cloud = kind === 'nextcloud', input = (id, type, extra = {}) => h('input', { class: 'input w-full', id, type, required: true, autocomplete: 'off', spellcheck: 'false', ...extra });
    const d = dialog(cloud ? T`Nextcloud verbinden` : T`GitHub verbinden`, h('form', { class: 'pb-cards', onsubmit: async (e) => {
      e.preventDefault();
      const v = (id) => document.getElementById(id)?.value;
      await api('connection_create', { kind, secret: v('secret'), ...(cloud ? { url: v('url'), username: v('user') } : {}) });
      d.close(); await again();
    } }, cloud ? [field('url', T`Adresse`, input('url', 'url', { placeholder: 'https://cloud.example.org' })), field('user', T`Benutzername`, input('user', 'text')),
      field('secret', T`App-Passwort`, input('secret', 'password', { autocomplete: 'new-password' }), T`In Nextcloud unter Einstellungen, Sicherheit, „Neues App-Passwort erstellen“. Nicht dein normales Passwort.`)]
      : field('secret', 'Token', input('secret', 'password', { autocomplete: 'new-password' }), T`Bei GitHub unter Settings, Developer settings, Fine-grained tokens: die Repos auswählen und bei „Issues“ Read and write erlauben.`), foot(T`Verbinden`)));
  };
  const row = (c) => h('div', { class: 'pb-row px-5' }, icon(c.kind === 'github' ? 'code-xml' : 'cloud', 'size-5'), h('div', {}, c.name, h('small', {}, [c.username, c.own ? null : T`Dienst ${c.account}`].filter(Boolean).join(', ')),
    h('small', { class: c.error ? 'text-error' : '' }, c.error || (c.state === 'new' ? T`wird geprüft` : c.kind === 'github' ? T`${c.targets.length} Repos gefunden` : c.targets.map((t) => t.name).join(', ') || T`keine Kalender gefunden`))),
  h('button', { type: 'button', class: 'btn btn-ghost btn-square btn-sm', 'aria-label': T`Aktionen für ${c.name}`, 'aria-haspopup': 'menu', onclick: (e) => menu(e.currentTarget, [
    { icon: 'refresh-cw', text: T`Neu prüfen`, sub: c.kind === 'github' ? T`Liest auch die Repos neu ein` : T`Liest auch die Kalender neu ein`, run: async () => { await api('connection_check', { connection: c.id }); await again(); } },
    { icon: 'unplug', text: T`Verbindung entfernen`, run: () => confirmDialog(T`Verbindung entfernen`, T`Alle Verknüpfungen darüber enden, das Passwort wird gelöscht. Aufgaben, Termine und Issues bleiben dort, wo sie sind.`, T`Entfernen`, async () => { await api('connection_remove', { connection: c.id }); await again(); }) },
  ]) }, icon('ellipsis')));
  show(h('div', { class: 'pb-cards' }, card(T`Verbindungen`, h('div', { class: 'pb-actions' }, h('button', { type: 'button', class: 'btn btn-sm', onclick: () => add('nextcloud') }, 'Nextcloud'), h('button', { type: 'button', class: 'btn btn-sm', onclick: () => add('github') }, 'GitHub')),
    connections.length ? connections.map(row) : h('p', { class: 'pb-hint p-5' }, T`Verbinde dein Konto bei Nextcloud oder GitHub, um Zettel mit Aufgaben, Terminen und Issues zu verknüpfen.`)),
  h('p', { class: 'pb-hint' }, T`Eine Verbindung gehört dir allein. Zettel, die du darüber verknüpfst, können alle mit Schreibrecht auf dem Board ändern, und diese Änderungen gehen mit deinem Konto hinaus.`)));
  if (connections.some((c) => c.state === 'new')) timer = setTimeout(() => { if (location.pathname === '/einstellungen/verbindungen' && !document.querySelector('dialog[open]')) again(); }, 1500);
}
