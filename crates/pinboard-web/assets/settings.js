// Settings: look, access and trash.
import { h, icon, api, toast, menu, ask, dialog, confirmDialog, timeText, face } from './ui.js';
import { app, page, loadBoards } from './app.js';
import { connectionsPage } from './links.js';
import { knowsPasskeys, newPasskey } from './passkey.js';
import { noticesPage } from './notices.js';
import { aiPage } from './ai.js';
import { mailPage } from './mail.js';
import { codeField, offerView, codesView } from './second.js';

const card = (title, action, ...rows) => h('section', { class: 'admin-card' }, h('div', { class: 'admin-card-head flex items-center gap-3' }, h('h2', { class: 'pb-card-title flex-1' }, title), action), rows);
const row = (label, sub, control) => h('div', { class: 'settings-row border-t border-base-300' }, h('div', {}, h('span', { class: 'settings-row-label' }, label), sub ? h('span', { class: 'settings-row-desc' }, sub) : null), h('div', { class: 'settings-row-control' }, control));

function look() {
  const now = () => window.pinboardLook.get();
  const set = (change) => { window.pinboardLook.set(change); look(); };
  const choice = (key, fallback, options) => h('div', { class: 'join', role: 'group' }, options.map(([v, t]) =>
    h('input', { type: 'radio', class: 'btn btn-sm join-item', name: key, 'aria-label': t, checked: (now()[key] || fallback) === v, onchange: () => set({ [key]: v }) })));
  const note = (color, title, text) => h('article', { class: 'pb-note is-loose is-static', 'data-color': color }, h('h3', {}, title), h('p', { class: 'pb-text' }, text));
  const preview = h('div', { class: 'pb-preview pb-ground', 'aria-hidden': 'true' }, note('yellow', 'Dorfkino', 'Programm und Technik'), note('pink', 'Nächster Blogbeitrag', 'Thema festlegen'), note('green', 'Mockups ansehen', 'Anordnung und Farben'));
  [...preview.children].forEach((n, i) => { n.dataset.lean = (i + 1) % 3; n.style.left = `${24 + i * 246}px`; n.style.top = `${36 + (i % 2) * 40}px`; });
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
    card('Tasten', null,
      row('Tastenkürzel auf dem Board', 'N: neuer Zettel. Z: zeichnen. D: Titel diktieren, im offenen Zettel den Text. Strg oder Cmd und K: suchen', h('input', { type: 'checkbox', class: 'checkbox', 'aria-label': 'Tastenkürzel auf dem Board', checked: now().keys !== false, onchange: (e) => set({ keys: e.target.checked }) }))),
    h('p', { class: 'pb-hint' }, 'Diese Auswahl gilt für diesen Browser.')));
}

const field = (id, label, type, auto, hint) => h('div', { class: 'fieldset' }, h('label', { class: 'fieldset-legend', for: id }, label), h('input', { class: 'input w-full', id, name: id, type, autocomplete: auto, required: true }), hint ? h('p', { class: 'label' }, hint) : null);
function formDialog(title, fields, button, run) {
  const d = dialog(title, h('form', { class: 'pb-cards', onsubmit: async (e) => { e.preventDefault(); await run(Object.fromEntries(new FormData(e.target))); d.close(); } }, fields,
    h('div', { class: 'pb-actions' }, h('span', { class: 'flex-1' }), h('button', { type: 'submit', class: 'btn btn-primary' }, button))));
  d.querySelector('input')?.focus();
}

function showToken(token) {
  const mcp = `claude mcp add --transport http pinboard ${location.origin}/mcp --header "Authorization: Bearer ${token}"`;
  dialog('Token', h('div', { class: 'pb-cards' }, h('p', {}, 'Das Token erscheint nur jetzt. Heb es an einem sicheren Ort auf.'), h('div', { class: 'pb-secret' }, token),
    h('button', { type: 'button', class: 'btn btn-sm', onclick: async () => { await navigator.clipboard.writeText(token); toast('Kopiert'); } }, icon('copy'), 'Kopieren'),
    h('div', {}, h('h3', { class: 'pb-side-title' }, 'In Claude Code einbinden'), h('div', { class: 'pb-secret' }, mcp)),
    h('div', {}, h('h3', { class: 'pb-side-title' }, 'Auf der Command Line'), h('div', { class: 'pb-secret' }, `export PINBOARD_URL=${location.origin} PINBOARD_TOKEN=${token}`))));
}

const crumb = (text) => [{ text: 'Einstellungen', href: '/einstellungen/darstellung', icon: 'settings' }, { text }];
const button = (text, onclick) => h('button', { type: 'button', class: 'btn btn-sm', onclick }, text);
const more = (label, entries) => h('button', { type: 'button', class: 'btn btn-ghost btn-square btn-sm', 'aria-label': label, 'aria-haspopup': 'menu', onclick: (e) => menu(e.currentTarget, entries) }, icon('ellipsis'));
const newPassword = (name) => field(name, 'Neues Passwort', 'password', 'new-password', 'Mindestens 10 Zeichen');

const newToken = (account, again) => formDialog(account ? `Token für ${account.name}` : 'Token anlegen', field('name', 'Wofür?', 'text', 'off', 'Zum Beispiel „Laptop“'), 'Token anlegen', async (v) => {
  const made = await api('token_create', { name: v.name, account: account?.id });
  await again();
  showToken(made.token);
});
const tokenRow = (t, again) => h('div', { class: 'pb-row px-5' }, h('div', {}, t.name, h('small', {}, `${t.account}, ${t.prefix}, ${t.last_used_at ? `zuletzt ${timeText(t.last_used_at)}` : 'noch nie benutzt'}`)),
  button('Widerrufen', () => confirmDialog('Token widerrufen', `„${t.name}“ gilt danach sofort nicht mehr.`, 'Widerrufen', async () => { await api('token_revoke', { token: t.id }); await again(); })));

function addPasskey() {
  const system = navigator.userAgentData?.platform || (navigator.userAgent.match(/iPhone|iPad|Mac|Windows|Android|Linux/) || [''])[0];
  formDialog('Passkey anlegen', [field('name', 'Name', 'text', 'off', 'Damit du ihn später wiedererkennst'), field('password', 'Dein Passwort', 'password', 'current-password', 'Zur Sicherheit noch einmal. Danach fragt dein Gerät nach Finger, Gesicht oder Code.')], 'Weiter', async (v) => {
    if (await newPasskey(v.name, v.password)) toast('Passkey angelegt');
    await access();
  });
  document.getElementById('name').value = system || 'Mein Gerät';
}
function passkeyCard(all) {
  const can = app.me.has_password && app.me.passkeys && knowsPasskeys();
  const why = !app.me.has_password ? 'Dein Konto meldet sich über den Anmeldedienst an. Passkeys richtest du dort ein.' : !app.me.passkeys ? 'Passkeys gehen nur unter der öffentlichen Adresse des Pinboards und nur mit HTTPS.' : can ? 'Mit einem Passkey meldest du dich mit Finger, Gesicht oder Gerätecode an. Das Passwort bleibt daneben gültig.' : 'Dieser Browser kennt keine Passkeys.';
  return card('Passkeys', can ? button('Passkey anlegen', addPasskey) : null, all.map((p) => h('div', { class: 'pb-row px-5' }, icon('key-round'), h('div', {}, p.name, h('small', {}, `angelegt ${timeText(p.created_at)}, ${p.last_used_at ? `zuletzt ${timeText(p.last_used_at)}` : 'noch nie benutzt'}`)),
    button('Löschen', () => confirmDialog('Passkey löschen', `Mit „${p.name}“ geht danach keine Anmeldung mehr. Auf dem Gerät selbst entfernst du ihn in dessen Passwörtern.`, 'Löschen', async () => { await api('passkey_delete', { passkey: p.id }); await access(); })))),
    all.length && can ? null : h('p', { class: 'pb-hint p-5' }, why));
}

const secondCall = async (what, args) => {
  const r = await fetch(`/api/second/${what}`, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(args) }), body = await r.json();
  if (!r.ok) throw new Error(body.error.message);
  return body;
};
const password = () => field('password', 'Dein Passwort', 'password', 'current-password', 'Zur Sicherheit noch einmal');
const showCodes = (codes) => { const d = dialog('Notfallcodes', codesView(codes, 'Fertig', () => d.close())); };
function addSecond() {
  formDialog('Zweiten Faktor einrichten', password(), 'Weiter', async (v) => {
    const offer = await secondCall('start', v);
    formDialog('Zweiten Faktor einrichten', offerView(offer), 'Einrichten', async (c) => { const { codes } = await secondCall('finish', c); await access(); showCodes(codes); });
  });
}
function secondCard(now) {
  const own = app.me.has_password;
  return card('Zweiter Faktor', own && !now.on ? button('Einrichten', addSecond) : null, now.on ? [
    h('div', { class: 'pb-row px-5' }, icon('smartphone'), h('div', {}, 'Authenticator-App', h('small', {}, 'Die Anmeldung mit Passwort fragt nach einem Code.')), now.required ? h('span', { class: 'pb-hint' }, 'auf diesem Server Pflicht')
      : button('Ausschalten', () => formDialog('Zweiten Faktor ausschalten', [password(), codeField('Aus der App oder ein Notfallcode')], 'Ausschalten', async (v) => { await secondCall('off', v); toast('Zweiter Faktor ausgeschaltet'); await access(); }))),
    h('div', { class: 'pb-row px-5' }, icon('key-round'), h('div', {}, 'Notfallcodes', h('small', { class: now.codes_left < 3 ? 'text-error' : '' }, `${now.codes_left} von 10 übrig`)),
      button('Neue Codes', () => formDialog('Neue Notfallcodes', [h('p', {}, 'Die bisherigen gelten danach nicht mehr.'), password()], 'Neue Codes', async (v) => { const { codes } = await secondCall('codes', v); await access(); showCodes(codes); }))),
  ] : h('p', { class: 'pb-hint p-5' }, own ? 'Zum Passwort kommt ein Code aus einer App auf deinem Handy. Ein erratenes oder gestohlenes Passwort reicht dann nicht mehr. Passkeys und Token brauchen keinen Code.' : 'Dein Konto meldet sich über den Anmeldedienst an. Einen zweiten Faktor richtest du dort ein.'));
}

/** The own account. */
async function access() {
  const [me, { tokens }, { passkeys }, second] = await Promise.all([api('whoami'), api('token_list'), api('passkey_list'), api('second_factor_get')]);
  const own = tokens.filter((t) => t.account_id === me.id);
  page(crumb('Mein Zugang'), h('div', { class: 'pb-cards' },
    card('Angemeldet als', app.me.has_password ? button('Passwort ändern', () => formDialog('Passwort ändern', [field('current', 'Bisheriges Passwort', 'password', 'current-password'), newPassword('new')], 'Passwort ändern', async (v) => { await api('password_change', v); toast('Passwort geändert'); })) : null,
      h('div', { class: 'pb-row px-5' }, face(me, true), h('div', {}, me.name, h('small', {}, [me.email, me.is_admin ? 'Verwaltung' : null, me.groups.length ? `Gruppen: ${me.groups.join(', ')}` : 'in keiner Gruppe'].filter(Boolean).join(', '))))),
    secondCard(second), passkeyCard(passkeys),
    card('Meine Token', button('Token anlegen', () => newToken(null, access)), own.length ? own.map((t) => tokenRow(t, access)) : h('p', { class: 'pb-hint p-5' }, 'Ein Token brauchst du für Command Line, MCP und Skripte. Es arbeitet mit deinem Konto und deinen Rechten.'))));
}

function lock(a, again) {
  return a.disabled ? { icon: 'rotate-ccw', text: 'Sperre aufheben', run: async () => { await api('account_enable', { account: a.id }); await again(); } }
    : { icon: 'ban', text: 'Konto sperren', run: () => confirmDialog('Konto sperren', `${a.name} kommt danach nicht mehr hinein, auch nicht mit einem Token. Boards und Zettel bleiben. Die Sperre lässt sich aufheben.`, 'Konto sperren', async () => { await api('account_disable', { account: a.id }); await again(); }) };
}

async function people() {
  const all = (await api('account_list')).accounts.filter((a) => a.kind === 'person');
  const change = (a) => { formDialog('Person ändern', [field('name', 'Name', 'text', 'off'), field('email', 'E-Mail-Adresse', 'email', 'off')], 'Speichern', async (v) => { await api('account_update', { account: a.id, ...v }); await people(); }); document.getElementById('name').value = a.name; document.getElementById('email').value = a.email || ''; };
  const row = (a) => h('div', { class: 'pb-row px-5' }, face(a, true), h('div', {}, a.name, h('small', {}, [a.disabled ? 'gesperrt' : null, a.email, a.is_admin ? 'Verwaltung' : null, a.external ? 'über den Anmeldedienst' : null, a.second_factor ? 'zweiter Faktor' : null, a.groups.length ? `Gruppen: ${a.groups.join(', ')}` : null].filter(Boolean).join(', '))),
    more(`Aktionen für ${a.name}`, [
      a.disabled ? null : { icon: 'pencil', text: 'Name und Adresse', run: () => change(a) },
      a.disabled || !a.email ? null : { icon: 'key-round', text: 'Passwort neu setzen', run: () => formDialog(`Passwort für ${a.name}`, newPassword('password'), 'Passwort setzen', async (v) => { await api('account_password', { account: a.id, ...v }); toast(`Das Passwort von ${a.name} ist neu gesetzt`); }) },
      a.second_factor ? { icon: 'shield-off', text: 'Zweiten Faktor zurücksetzen', sub: 'Wenn Handy und Notfallcodes weg sind', run: () => confirmDialog('Zweiten Faktor zurücksetzen', `${a.name} meldet sich danach nur mit dem Passwort an und kann den zweiten Faktor neu einrichten. Vergewissere dich, dass die Bitte wirklich von ${a.name} kommt.`, 'Zurücksetzen', async () => { await api('second_factor_reset', { account: a.id }); await people(); }) } : null,
      a.disabled || a.id === app.me.id ? null : { icon: 'users', text: a.is_admin ? 'Verwaltung beenden' : 'Zur Verwaltung machen', sub: a.is_admin ? null : 'Darf Konten und Gruppen verwalten', run: async () => { await api('account_update', { account: a.id, is_admin: !a.is_admin }); await people(); } },
      a.id === app.me.id ? null : lock(a, people),
    ]));
  page(crumb('Personen'), h('div', { class: 'pb-cards' }, card('Personen', button('Person anlegen', () => formDialog('Person anlegen', [field('name', 'Name', 'text', 'off'), field('email', 'E-Mail-Adresse', 'email', 'off'), field('password', 'Erstes Passwort', 'password', 'new-password', 'Mindestens 10 Zeichen')], 'Person anlegen', async (v) => { await api('account_create', { kind: 'person', ...v }); await people(); })), all.map(row)),
    h('p', { class: 'pb-hint' }, 'Jede Person bekommt eine eigene Übersicht. Fremde Boards sieht sie erst, wenn jemand sie mit ihr oder ihrer Gruppe teilt. Das gilt auch für die Verwaltung.')));
}

async function groups() {
  const [{ groups: all }, { accounts }] = await Promise.all([api('group_list'), api('account_list')]);
  const one = (g) => {
    const rest = accounts.filter((a) => !a.disabled && !g.members.some((m) => m.id === a.id));
    return card(g.name, g.external ? h('span', { class: 'pb-hint' }, 'aus dem Anmeldedienst') : null,
      g.members.map((m) => h('div', { class: 'pb-row px-5' }, face(m, true), h('div', {}, m.name), m.external ? null
        : h('button', { type: 'button', class: 'btn btn-ghost btn-square btn-sm', 'aria-label': `${m.name} aus „${g.name}“ nehmen`, onclick: async () => { await api('group_member_remove', { group: g.id, account: m.id }); await groups(); } }, icon('x')))),
      h('div', { class: 'pb-row px-5' }, h('div', {}, rest.length ? h('select', { class: 'select w-full', 'aria-label': `Jemanden in „${g.name}“ aufnehmen`, onchange: async (e) => { if (!e.target.value) return; await api('group_member_add', { group: g.id, account: e.target.value }); await groups(); } },
        h('option', { value: '' }, 'Jemanden aufnehmen'), rest.map((a) => h('option', { value: a.id }, a.kind === 'service' ? `${a.name} (Dienst)` : a.name))) : h('span', { class: 'pb-hint' }, 'Alle sind dabei.')),
      more(`Aktionen für „${g.name}“`, [
        g.external ? null : { icon: 'pencil', text: 'Umbenennen', run: () => ask('Gruppe umbenennen', 'Name', g.name, 'Speichern', async (name) => { await api('group_rename', { group: g.id, name }); await groups(); }) },
        { icon: 'trash-2', text: 'Gruppe löschen', run: () => confirmDialog('Gruppe löschen', `Wer nur über „${g.name}“ auf ein Board kam, verliert den Zugriff. Boards und Konten bleiben.${g.external ? ' Bei der nächsten Anmeldung eines Mitglieds entsteht die Gruppe neu, ohne Rechte.' : ''}`, 'Gruppe löschen', async () => { await api('group_delete', { group: g.id }); await groups(); }) },
      ])));
  };
  page(crumb('Gruppen'), h('div', { class: 'pb-cards' }, h('div', { class: 'pb-actions' }, h('p', { class: 'pb-hint flex-1' }, 'Ein Board teilst du mit einer Gruppe wie mit einer Person. Es gilt immer das höchste Recht.'),
    button('Gruppe anlegen', () => ask('Gruppe anlegen', 'Name', '', 'Gruppe anlegen', async (name) => { await api('group_create', { name }); await groups(); }))), all.map(one), all.length ? null : h('p', { class: 'pb-hint' }, 'Noch keine Gruppen.')));
}

async function services() {
  const [{ accounts }, { tokens }] = await Promise.all([api('account_list'), api('token_list')]);
  const all = accounts.filter((a) => a.kind === 'service'), theirs = tokens.filter((t) => all.some((a) => a.id === t.account_id));
  page(crumb('Dienste'), h('div', { class: 'pb-cards' }, card('KI und Skripte', button('Dienst anlegen', () => formDialog('KI oder Skript anlegen', field('name', 'Name', 'text', 'off', 'So erscheint der Dienst im Verlauf. Danach bekommt er ein Token und auf jedem Board ein eigenes Recht.'), 'Dienst anlegen', async (v) => { await api('account_create', { kind: 'service', ...v }); await services(); })),
    all.length ? all.map((a) => h('div', { class: 'pb-row px-5' }, face(a, true), h('div', {}, a.name, h('small', {}, a.disabled ? 'gesperrt' : a.groups.length ? `Gruppen: ${a.groups.join(', ')}` : 'Dienst')), a.disabled ? null : button('Token', () => newToken(a, services)), more(`Aktionen für ${a.name}`, [lock(a, services)]))) : h('p', { class: 'pb-hint p-5' }, 'Noch keine Dienste.')),
  card('Token der Dienste', null, theirs.length ? theirs.map((t) => tokenRow(t, services)) : h('p', { class: 'pb-hint p-5' }, 'Noch keine Token.'))));
}

async function trash() {
  const { boards } = await api('board_trash');
  page([{ text: 'Einstellungen', href: '/einstellungen/darstellung', icon: 'settings' }, { text: 'Papierkorb' }], card('Gelöschte Boards', null, h('div', { class: 'p-5' }, boards.length ? boards.map((b) => h('div', { class: 'pb-row' }, h('div', {}, b.title, h('small', {}, `gelöscht ${timeText(b.deleted_at)}`)),
    h('button', { type: 'button', class: 'btn btn-sm', onclick: async () => { await api('board_restore', { id: b.id }); await loadBoards(); await trash(); toast(`„${b.title}“ ist wieder da`); } }, 'Wiederherstellen'))) : h('p', { class: 'pb-hint' }, 'Der Papierkorb ist leer.'))));
}

/** Backups of the whole server. */
let timer;
async function backups() {
  clearTimeout(timer);
  const now = await api('backup_list');
  const size = (n) => (n < 1e6 ? `${Math.max(1, Math.round(n / 1e3))} KB` : `${(n / 1e6).toLocaleString('de-DE', { maximumFractionDigits: 1 })} MB`);
  const when = (name) => { const [, y, m, d, t] = name.match(/(\d{4})-(\d\d)-(\d\d)-(\d{4})/); return `${Number(d)}.${Number(m)}.${y}, ${t.slice(0, 2)}:${t.slice(2)} Uhr`; };
  page(crumb('Sicherung'), h('div', { class: 'pb-cards' },
    now.error ? h('div', { role: 'alert', class: 'alert alert-error alert-soft' }, now.error) : null,
    card('Sicherungen', h('button', { type: 'button', class: 'btn btn-sm', disabled: now.running, onclick: async () => { await api('backup_now'); await backups(); } }, now.running ? 'Wird gesichert' : 'Jetzt sichern'),
      now.files.length ? now.files.map((f) => h('div', { class: 'pb-row px-5' }, icon('archive', 'size-5'), h('div', {}, when(f.name), h('small', {}, f.name)), h('span', { class: 'pb-hint' }, size(f.size)))) : h('p', { class: 'pb-hint p-5' }, 'Noch keine Sicherung.')),
    h('p', { class: 'pb-hint' }, now.on ? `Jede Nacht ab 3 Uhr, die letzten ${now.keep} bleiben. Sie liegen auf dem Server in ${now.folder}.` : `Die nächtliche Sicherung ist ausgeschaltet. Von Hand entstandene liegen auf dem Server in ${now.folder}.`),
    h('p', { class: 'pb-hint' }, 'Eine Sicherung enthält alle Boards, Bilder und Konten. Gegen eine kaputte Festplatte hilft sie erst, wenn der Ordner auch woanders liegt. Die Schlüsseldatei pinboard.key ist nicht dabei, bewahre sie getrennt auf: Ohne sie müssen Verbindungen zu Nextcloud und GitHub neu eingerichtet werden.')));
  if (now.running) timer = setTimeout(() => { if (location.pathname === '/einstellungen/sicherung') backups(); }, 1500);
}

export const settingsPage = (name) => ({ zugaenge: access, verbindungen: () => connectionsPage((...content) => page(crumb('Verbindungen'), ...content), card), papierkorb: trash, benachrichtigungen: () => noticesPage((...content) => page(crumb('Benachrichtigungen'), ...content), card, row), ...(app.me.is_admin ? { personen: people, gruppen: groups, dienste: services, sicherung: backups, ki: () => aiPage((...content) => page(crumb('KI'), ...content), card), postfach: () => mailPage((...content) => page(crumb('Postfach'), ...content), card) } : {}) }[name] || look)();
