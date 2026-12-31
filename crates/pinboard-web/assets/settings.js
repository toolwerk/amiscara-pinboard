// Settings: look, access and trash.
import { h, icon, api, toast, dialog, confirmDialog, timeText, face } from './ui.js';
import { app, page, loadBoards } from './app.js';

const card = (title, action, ...rows) => h('section', { class: 'admin-card' }, h('div', { class: 'admin-card-head flex items-center gap-3' }, h('h2', { class: 'pb-card-title flex-1' }, title), action), rows);
const row = (label, sub, control) => h('div', { class: 'settings-row border-t border-base-300' }, h('div', {}, h('span', { class: 'settings-row-label' }, label), sub ? h('span', { class: 'settings-row-desc' }, sub) : null), h('div', { class: 'settings-row-control' }, control));

function look() {
  const now = () => window.pinboardLook.get();
  const set = (change) => { window.pinboardLook.set(change); look(); };
  const choice = (key, fallback, options) => h('div', { class: 'join', role: 'group' }, options.map(([v, t]) =>
    h('input', { type: 'radio', class: 'btn btn-sm join-item', name: key, 'aria-label': t, checked: (now()[key] || fallback) === v, onchange: () => set({ [key]: v }) })));
  const note = (color, title, text) => h('article', { class: 'pb-note is-loose is-static', 'data-color': color }, h('h3', {}, title), h('p', { class: 'pb-text' }, text));
  const preview = h('div', { class: 'pb-preview pb-ground', 'aria-hidden': 'true' }, note('yellow', 'Dorfkino', 'Programm und Technik'), note('pink', 'Nächster Blogbeitrag', 'Thema festlegen'), note('green', 'Mockups ansehen', 'Anordnung und Farben'));
  [...preview.children].forEach((n, i) => { n.style.left = `${24 + i * 246}px`; n.style.top = `${36 + (i % 2) * 40}px`; });
  page([{ text: 'Einstellungen', href: '/einstellungen/darstellung', icon: 'settings' }, { text: 'Darstellung' }], preview, h('div', { class: 'pb-cards' },
    card('Oberfläche', null,
      row('Hell und Dunkel', null, choice('theme', 'system', [['system', 'System'], ['light', 'Hell'], ['dark', 'Dunkel']])),
      row('Stil', 'Werk ist plastisch, Büro flach', choice('style', 'werk', [['werk', 'Werk'], ['buero', 'Büro']])),
      row('Akzentfarbe', null, h('div', { class: 'pb-dots', role: 'group', 'aria-label': 'Akzentfarbe' }, ['Blau', 'Indigo', 'Petrol', 'Violett', 'Rot', 'Graphit'].map((t) =>
        h('button', { type: 'button', 'data-dot': t.toLowerCase(), 'aria-label': t, title: t, 'aria-pressed': String((now().accent || 'blau') === t.toLowerCase()), onclick: () => set({ accent: t.toLowerCase() }) }, h('i')))))),
    card('Tafel', null,
      row('Untergrund', null, choice('surface', 'neutral', [['neutral', 'Neutral'], ['schultafel', 'Schultafel'], ['kork', 'Kork']])),
      row('Muster', null, choice('pattern', 'punkte', [['punkte', 'Punkte'], ['raster', 'Raster'], ['leer', 'Leer']])),
      row('Freie Zettel leicht schräg', 'In Spalten liegen Zettel immer gerade', h('input', { type: 'checkbox', class: 'checkbox', 'aria-label': 'Freie Zettel leicht schräg', checked: now().tilt !== false, onchange: (e) => set({ tilt: e.target.checked }) }))),
    h('p', { class: 'pb-hint' }, 'Diese Auswahl gilt für diesen Browser.')));
}

const field = (id, label, type, auto, hint) => h('div', { class: 'fieldset' }, h('label', { class: 'fieldset-legend', for: id }, label), h('input', { class: 'input w-full', id, name: id, type, autocomplete: auto, required: true }), hint ? h('p', { class: 'label' }, hint) : null);
function formDialog(title, fields, button, run) {
  const d = dialog(title, h('form', { class: 'pb-cards', onsubmit: async (e) => { e.preventDefault(); await run(Object.fromEntries(new FormData(e.target))); d.close(); } }, fields,
    h('div', { class: 'pb-actions' }, h('span', { class: 'flex-1' }), h('button', { type: 'submit', class: 'btn btn-primary' }, button))));
}

function showToken(token) {
  const mcp = `claude mcp add --transport http pinboard ${location.origin}/mcp --header "Authorization: Bearer ${token}"`;
  dialog('Token', h('div', { class: 'pb-cards' }, h('p', {}, 'Das Token erscheint nur jetzt. Heb es an einem sicheren Ort auf.'), h('div', { class: 'pb-secret' }, token),
    h('button', { type: 'button', class: 'btn btn-sm', onclick: async () => { await navigator.clipboard.writeText(token); toast('Kopiert'); } }, icon('copy'), 'Kopieren'),
    h('div', {}, h('h3', { class: 'pb-side-title' }, 'In Claude Code einbinden'), h('div', { class: 'pb-secret' }, mcp)),
    h('div', {}, h('h3', { class: 'pb-side-title' }, 'Auf der Command Line'), h('div', { class: 'pb-secret' }, `export PINBOARD_URL=${location.origin} PINBOARD_TOKEN=${token}`))));
}

async function access() {
  const [{ accounts }, { tokens }] = await Promise.all([api('account_list'), api('token_list')]);
  const admin = app.me.is_admin;
  const newToken = (account) => formDialog(account ? `Token für ${account.name}` : 'Token anlegen', field('name', 'Wofür?', 'text', 'off', 'Zum Beispiel „Laptop“'), 'Token anlegen', async (v) => {
    const made = await api('token_create', { name: v.name, account: account?.id });
    await access();
    showToken(made.token);
  });
  const accountRow = (a) => h('div', { class: 'pb-row px-5' }, face(a, true), h('div', {}, a.name, h('small', {}, a.kind === 'service' ? 'Dienst' : [a.email, a.is_admin ? 'Verwaltung' : null].filter(Boolean).join(', ') || 'Person')),
    admin && a.kind === 'service' ? h('button', { type: 'button', class: 'btn btn-sm', onclick: () => newToken(a) }, 'Token') : null,
    admin && a.id !== app.me.id ? h('button', { type: 'button', class: 'btn btn-ghost btn-square btn-sm', 'aria-label': `${a.name} sperren`, onclick: () => confirmDialog('Konto sperren', `${a.name} kann sich danach nicht mehr anmelden. Alle Token des Kontos gelten nicht mehr.`, 'Konto sperren', async () => { await api('account_disable', { account: a.id }); await access(); }) }, icon('ban')) : null);
  page([{ text: 'Einstellungen', href: '/einstellungen/darstellung', icon: 'settings' }, { text: 'Zugänge' }], h('div', { class: 'pb-cards' },
    card('Konten', admin ? h('div', { class: 'pb-actions' },
      h('button', { type: 'button', class: 'btn btn-sm', onclick: () => formDialog('KI oder Skript anlegen', field('name', 'Name', 'text', 'off', 'So erscheint der Dienst im Verlauf. Danach bekommt er ein Token und auf jedem Board ein eigenes Recht.'), 'Dienst anlegen', async (v) => { await api('account_create', { kind: 'service', ...v }); await access(); }) }, 'Dienst'),
      h('button', { type: 'button', class: 'btn btn-sm', onclick: () => formDialog('Person anlegen', [field('name', 'Name', 'text', 'off'), field('email', 'E-Mail-Adresse', 'email', 'off'), field('password', 'Erstes Passwort', 'password', 'new-password', 'Mindestens 10 Zeichen')], 'Person anlegen', async (v) => { await api('account_create', { kind: 'person', ...v }); await access(); }) }, 'Person')) : null, accounts.map(accountRow)),
    card('Token', h('button', { type: 'button', class: 'btn btn-sm', onclick: () => newToken(null) }, 'Eigenes Token'), tokens.length ? tokens.map((t) => h('div', { class: 'pb-row px-5' }, h('div', {}, t.name, h('small', {}, `${t.account}, ${t.prefix}, ${t.last_used_at ? `zuletzt ${timeText(t.last_used_at)}` : 'noch nie benutzt'}`)),
      h('button', { type: 'button', class: 'btn btn-sm', onclick: () => confirmDialog('Token widerrufen', `„${t.name}“ gilt danach sofort nicht mehr.`, 'Widerrufen', async () => { await api('token_revoke', { token: t.id }); await access(); }) }, 'Widerrufen'))) : h('p', { class: 'pb-hint p-5' }, 'Ein Token brauchst du für Command Line, MCP und Skripte.')),
    app.me.has_password ? card('Passwort', h('button', { type: 'button', class: 'btn btn-sm', onclick: () => formDialog('Passwort ändern', [field('current', 'Bisheriges Passwort', 'password', 'current-password'), field('new', 'Neues Passwort', 'password', 'new-password', 'Mindestens 10 Zeichen')], 'Passwort ändern', async (v) => { await api('password_change', v); toast('Passwort geändert'); }) }, 'Ändern')) : null));
}

async function trash() {
  const { boards } = await api('board_trash');
  page([{ text: 'Einstellungen', href: '/einstellungen/darstellung', icon: 'settings' }, { text: 'Papierkorb' }], card('Gelöschte Boards', null, h('div', { class: 'p-5' }, boards.length ? boards.map((b) => h('div', { class: 'pb-row' }, h('div', {}, b.title, h('small', {}, `gelöscht ${timeText(b.deleted_at)}`)),
    h('button', { type: 'button', class: 'btn btn-sm', onclick: async () => { await api('board_restore', { id: b.id }); await loadBoards(); await trash(); toast(`„${b.title}“ ist wieder da`); } }, 'Wiederherstellen'))) : h('p', { class: 'pb-hint' }, 'Der Papierkorb ist leer.'))));
}

export const settingsPage = (name) => ({ zugaenge: access, papierkorb: trash }[name] || look)();
