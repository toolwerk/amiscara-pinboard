// Settings: look, access and trash.
import { T, LOCALE, choose, chosen } from './i18n.js';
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
  const preview = h('div', { class: 'pb-preview pb-ground', 'aria-hidden': 'true' }, note('yellow', T`Dorfkino`, T`Programm und Technik`), note('pink', T`Nächster Blogbeitrag`, T`Thema festlegen`), note('green', T`Mockups ansehen`, T`Anordnung und Farben`));
  [...preview.children].forEach((n, i) => { n.dataset.lean = (i + 1) % 3; n.style.left = `${24 + i * 246}px`; n.style.top = `${36 + (i % 2) * 40}px`; });
  page([{ text: T`Einstellungen`, href: '/einstellungen/darstellung', icon: 'settings' }, { text: T`Darstellung` }], preview, h('div', { class: 'pb-cards' },
    card(T`Oberfläche`, null,
      row(T`Sprache`, T`Auch für Mails an dich`, h('div', { class: 'join', role: 'group', 'aria-label': T`Sprache` }, [['auto', T`Wie der Browser`], ['de', 'Deutsch'], ['en', 'English']].map(([v, t]) =>
        h('input', { type: 'radio', class: 'btn btn-sm join-item', name: 'lang', 'aria-label': t, lang: v === 'auto' ? null : v, checked: chosen() === v, onchange: () => choose(v) })))),
      row(T`Hell und Dunkel`, null, choice('theme', 'system', [['system', 'System'], ['light', T`Hell`], ['dark', T`Dunkel`]])),
      row(T`Stil`, T`Werk ist plastisch, Büro flach`, choice('style', 'werk', [['werk', T`Werk`], ['buero', T`Büro`]])),
      row(T`Akzentfarbe`, null, h('div', { class: 'pb-dots', role: 'group', 'aria-label': T`Akzentfarbe` }, [['blau', T`Blau`], ['indigo', T`Indigo`], ['petrol', T`Petrol`], ['violett', T`Violett`], ['rot', T`Rot`], ['graphit', T`Graphit`]].map(([v, t]) =>
        h('button', { type: 'button', 'data-dot': v, 'aria-label': t, title: t, 'aria-pressed': String((now().accent || 'blau') === v), onclick: () => set({ accent: v }) }, h('i')))))),
    card(T`Tafel`, null,
      row(T`Untergrund`, null, choice('surface', 'neutral', [['neutral', T`Neutral`], ['schultafel', T`Schultafel`], ['kork', T`Kork`]])),
      row(T`Muster`, null, choice('pattern', 'punkte', [['punkte', T`Punkte`], ['raster', T`Raster`], ['leer', T`Leer`]])),
      row(T`Freie Zettel leicht schräg`, T`In Spalten liegen Zettel immer gerade`, h('input', { type: 'checkbox', class: 'checkbox', 'aria-label': T`Freie Zettel leicht schräg`, checked: now().tilt !== false, onchange: (e) => set({ tilt: e.target.checked }) }))),
    card(T`Tasten`, null,
      row(T`Tastenkürzel auf dem Board`, T`N: neuer Zettel. Z: zeichnen. D: Titel diktieren, im offenen Zettel den Text. Strg oder Cmd und K: suchen`, h('input', { type: 'checkbox', class: 'checkbox', 'aria-label': T`Tastenkürzel auf dem Board`, checked: now().keys !== false, onchange: (e) => set({ keys: e.target.checked }) }))),
    h('p', { class: 'pb-hint' }, T`Diese Auswahl gilt für diesen Browser.`)));
}

const field = (id, label, type, auto, hint) => h('div', { class: 'fieldset' }, h('label', { class: 'fieldset-legend', for: id }, label), h('input', { class: 'input w-full', id, name: id, type, autocomplete: auto, required: true }), hint ? h('p', { class: 'label' }, hint) : null);
function formDialog(title, fields, button, run) {
  const d = dialog(title, h('form', { class: 'pb-cards', onsubmit: async (e) => { e.preventDefault(); await run(Object.fromEntries(new FormData(e.target))); d.close(); } }, fields,
    h('div', { class: 'pb-actions' }, h('span', { class: 'flex-1' }), h('button', { type: 'submit', class: 'btn btn-primary' }, button))));
  d.querySelector('input')?.focus();
}

function showToken(token) {
  const mcp = `claude mcp add --transport http pinboard ${location.origin}/mcp --header "Authorization: Bearer ${token}"`;
  dialog('Token', h('div', { class: 'pb-cards' }, h('p', {}, T`Das Token erscheint nur jetzt. Heb es an einem sicheren Ort auf.`), h('div', { class: 'pb-secret' }, token),
    h('button', { type: 'button', class: 'btn btn-sm', onclick: async () => { await navigator.clipboard.writeText(token); toast(T`Kopiert`); } }, icon('copy'), T`Kopieren`),
    h('div', {}, h('h3', { class: 'pb-side-title' }, T`In Claude Code einbinden`), h('div', { class: 'pb-secret' }, mcp)),
    h('div', {}, h('h3', { class: 'pb-side-title' }, T`Auf der Command Line`), h('div', { class: 'pb-secret' }, `export PINBOARD_URL=${location.origin} PINBOARD_TOKEN=${token}`))));
}

const crumb = (text) => [{ text: T`Einstellungen`, href: '/einstellungen/darstellung', icon: 'settings' }, { text }];
const button = (text, onclick) => h('button', { type: 'button', class: 'btn btn-sm', onclick }, text);
const more = (label, entries) => h('button', { type: 'button', class: 'btn btn-ghost btn-square btn-sm', 'aria-label': label, 'aria-haspopup': 'menu', onclick: (e) => menu(e.currentTarget, entries) }, icon('ellipsis'));
const newPassword = (name) => field(name, T`Neues Passwort`, 'password', 'new-password', T`Mindestens 10 Zeichen`);

const newToken = (account, again) => formDialog(account ? T`Token für ${account.name}` : T`Token anlegen`, field('name', T`Wofür?`, 'text', 'off', T`Zum Beispiel „Laptop“`), T`Token anlegen`, async (v) => {
  const made = await api('token_create', { name: v.name, account: account?.id });
  await again();
  showToken(made.token);
});
const tokenRow = (t, again) => h('div', { class: 'pb-row px-5' }, h('div', {}, t.name, h('small', {}, `${t.account}, ${t.prefix}, ${t.last_used_at ? T`zuletzt ${timeText(t.last_used_at)}` : T`noch nie benutzt`}`)),
  button(T`Widerrufen`, () => confirmDialog(T`Token widerrufen`, T`„${t.name}“ gilt danach sofort nicht mehr.`, T`Widerrufen`, async () => { await api('token_revoke', { token: t.id }); await again(); })));

function addPasskey() {
  const system = navigator.userAgentData?.platform || (navigator.userAgent.match(/iPhone|iPad|Mac|Windows|Android|Linux/) || [''])[0];
  formDialog(T`Passkey anlegen`, [field('name', 'Name', 'text', 'off', T`Damit du ihn später wiedererkennst`), field('password', T`Dein Passwort`, 'password', 'current-password', T`Zur Sicherheit noch einmal. Danach fragt dein Gerät nach Finger, Gesicht oder Code.`)], T`Weiter`, async (v) => {
    if (await newPasskey(v.name, v.password)) toast(T`Passkey angelegt`);
    await access();
  });
  document.getElementById('name').value = system || T`Mein Gerät`;
}
function passkeyCard(all) {
  const can = app.me.has_password && app.me.passkeys && knowsPasskeys();
  const why = !app.me.has_password ? T`Dein Konto meldet sich über den Anmeldedienst an. Passkeys richtest du dort ein.` : !app.me.passkeys ? T`Passkeys gehen nur unter der öffentlichen Adresse des Pinboards und nur mit HTTPS.` : can ? T`Mit einem Passkey meldest du dich mit Finger, Gesicht oder Gerätecode an. Das Passwort bleibt daneben gültig.` : T`Dieser Browser kennt keine Passkeys.`;
  return card('Passkeys', can ? button(T`Passkey anlegen`, addPasskey) : null, all.map((p) => h('div', { class: 'pb-row px-5' }, icon('key-round'), h('div', {}, p.name, h('small', {}, T`angelegt ${timeText(p.created_at)}, ${p.last_used_at ? T`zuletzt ${timeText(p.last_used_at)}` : T`noch nie benutzt`}`)),
    button(T`Löschen`, () => confirmDialog(T`Passkey löschen`, T`Mit „${p.name}“ geht danach keine Anmeldung mehr. Auf dem Gerät selbst entfernst du ihn in dessen Passwörtern.`, T`Löschen`, async () => { await api('passkey_delete', { passkey: p.id }); await access(); })))),
    all.length && can ? null : h('p', { class: 'pb-hint p-5' }, why));
}

const secondCall = async (what, args) => {
  const r = await fetch(`/api/second/${what}`, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(args) }), body = await r.json();
  if (!r.ok) throw new Error(body.error.message);
  return body;
};
const password = () => field('password', T`Dein Passwort`, 'password', 'current-password', T`Zur Sicherheit noch einmal`);
const showCodes = (codes) => { const d = dialog(T`Notfallcodes`, codesView(codes, T`Fertig`, () => d.close())); };
function addSecond() {
  formDialog(T`Zweiten Faktor einrichten`, password(), T`Weiter`, async (v) => {
    const offer = await secondCall('start', v);
    formDialog(T`Zweiten Faktor einrichten`, offerView(offer), T`Einrichten`, async (c) => { const { codes } = await secondCall('finish', c); await access(); showCodes(codes); });
  });
}
function secondCard(now) {
  const own = app.me.has_password;
  return card(T`Zweiter Faktor`, own && !now.on ? button(T`Einrichten`, addSecond) : null, now.on ? [
    h('div', { class: 'pb-row px-5' }, icon('smartphone'), h('div', {}, T`Authenticator-App`, h('small', {}, T`Die Anmeldung mit Passwort fragt nach einem Code.`)), now.required ? h('span', { class: 'pb-hint' }, T`auf diesem Server Pflicht`)
      : button(T`Ausschalten`, () => formDialog(T`Zweiten Faktor ausschalten`, [password(), codeField(T`Aus der App oder ein Notfallcode`)], T`Ausschalten`, async (v) => { await secondCall('off', v); toast(T`Zweiter Faktor ausgeschaltet`); await access(); }))),
    h('div', { class: 'pb-row px-5' }, icon('key-round'), h('div', {}, T`Notfallcodes`, h('small', { class: now.codes_left < 3 ? 'text-error' : '' }, T`${now.codes_left} von 10 übrig`)),
      button(T`Neue Codes`, () => formDialog(T`Neue Notfallcodes`, [h('p', {}, T`Die bisherigen gelten danach nicht mehr.`), password()], T`Neue Codes`, async (v) => { const { codes } = await secondCall('codes', v); await access(); showCodes(codes); }))),
  ] : h('p', { class: 'pb-hint p-5' }, own ? T`Zum Passwort kommt ein Code aus einer App auf deinem Handy. Ein erratenes oder gestohlenes Passwort reicht dann nicht mehr. Passkeys und Token brauchen keinen Code.` : T`Dein Konto meldet sich über den Anmeldedienst an. Einen zweiten Faktor richtest du dort ein.`));
}

/** The own account. */
async function access() {
  const [me, { tokens }, { passkeys }, second] = await Promise.all([api('whoami'), api('token_list'), api('passkey_list'), api('second_factor_get')]);
  const own = tokens.filter((t) => t.account_id === me.id);
  page(crumb(T`Mein Zugang`), h('div', { class: 'pb-cards' },
    card(T`Angemeldet als`, app.me.has_password ? button(T`Passwort ändern`, () => formDialog(T`Passwort ändern`, [field('current', T`Bisheriges Passwort`, 'password', 'current-password'), newPassword('new')], T`Passwort ändern`, async (v) => { await api('password_change', v); toast(T`Passwort geändert`); })) : null,
      h('div', { class: 'pb-row px-5' }, face(me, true), h('div', {}, me.name, h('small', {}, [me.email, me.is_admin ? T`Verwaltung` : null, me.groups.length ? T`Gruppen: ${me.groups.join(', ')}` : T`in keiner Gruppe`].filter(Boolean).join(', '))))),
    secondCard(second), passkeyCard(passkeys),
    card(T`Meine Token`, button(T`Token anlegen`, () => newToken(null, access)), own.length ? own.map((t) => tokenRow(t, access)) : h('p', { class: 'pb-hint p-5' }, T`Ein Token brauchst du für Command Line, MCP und Skripte. Es arbeitet mit deinem Konto und deinen Rechten.`))));
}

function lock(a, again) {
  return a.disabled ? { icon: 'rotate-ccw', text: T`Sperre aufheben`, run: async () => { await api('account_enable', { account: a.id }); await again(); } }
    : { icon: 'ban', text: T`Konto sperren`, run: () => confirmDialog(T`Konto sperren`, T`${a.name} kommt danach nicht mehr hinein, auch nicht mit einem Token. Boards und Zettel bleiben. Die Sperre lässt sich aufheben.`, T`Konto sperren`, async () => { await api('account_disable', { account: a.id }); await again(); }) };
}

async function people() {
  const all = (await api('account_list')).accounts.filter((a) => a.kind === 'person');
  const change = (a) => { formDialog(T`Person ändern`, [field('name', 'Name', 'text', 'off'), field('email', T`E-Mail-Adresse`, 'email', 'off')], T`Speichern`, async (v) => { await api('account_update', { account: a.id, ...v }); await people(); }); document.getElementById('name').value = a.name; document.getElementById('email').value = a.email || ''; };
  const row = (a) => h('div', { class: 'pb-row px-5' }, face(a, true), h('div', {}, a.name, h('small', {}, [a.disabled ? T`gesperrt` : null, a.email, a.is_admin ? T`Verwaltung` : null, a.external ? T`über den Anmeldedienst` : null, a.second_factor ? T`zweiter Faktor` : null, a.groups.length ? T`Gruppen: ${a.groups.join(', ')}` : null].filter(Boolean).join(', '))),
    more(T`Aktionen für ${a.name}`, [
      a.disabled ? null : { icon: 'pencil', text: T`Name und Adresse`, run: () => change(a) },
      a.disabled || !a.email ? null : { icon: 'key-round', text: T`Passwort neu setzen`, run: () => formDialog(T`Passwort für ${a.name}`, newPassword('password'), T`Passwort setzen`, async (v) => { await api('account_password', { account: a.id, ...v }); toast(T`Das Passwort von ${a.name} ist neu gesetzt`); }) },
      a.second_factor ? { icon: 'shield-off', text: T`Zweiten Faktor zurücksetzen`, sub: T`Wenn Handy und Notfallcodes weg sind`, run: () => confirmDialog(T`Zweiten Faktor zurücksetzen`, T`${a.name} meldet sich danach nur mit dem Passwort an und kann den zweiten Faktor neu einrichten. Vergewissere dich, dass die Bitte wirklich von ${a.name} kommt.`, T`Zurücksetzen`, async () => { await api('second_factor_reset', { account: a.id }); await people(); }) } : null,
      a.disabled || a.id === app.me.id ? null : { icon: 'users', text: a.is_admin ? T`Verwaltung beenden` : T`Zur Verwaltung machen`, sub: a.is_admin ? null : T`Darf Konten und Gruppen verwalten`, run: async () => { await api('account_update', { account: a.id, is_admin: !a.is_admin }); await people(); } },
      a.id === app.me.id ? null : lock(a, people),
    ]));
  page(crumb(T`Personen`), h('div', { class: 'pb-cards' }, card(T`Personen`, button(T`Person anlegen`, () => formDialog(T`Person anlegen`, [field('name', 'Name', 'text', 'off'), field('email', T`E-Mail-Adresse`, 'email', 'off'), field('password', T`Erstes Passwort`, 'password', 'new-password', T`Mindestens 10 Zeichen`)], T`Person anlegen`, async (v) => { await api('account_create', { kind: 'person', ...v }); await people(); })), all.map(row)),
    h('p', { class: 'pb-hint' }, T`Jede Person bekommt eine eigene Übersicht. Fremde Boards sieht sie erst, wenn jemand sie mit ihr oder ihrer Gruppe teilt. Das gilt auch für die Verwaltung.`)));
}

async function groups() {
  const [{ groups: all }, { accounts }] = await Promise.all([api('group_list'), api('account_list')]);
  const one = (g) => {
    const rest = accounts.filter((a) => !a.disabled && !g.members.some((m) => m.id === a.id));
    return card(g.name, g.external ? h('span', { class: 'pb-hint' }, T`aus dem Anmeldedienst`) : null,
      g.members.map((m) => h('div', { class: 'pb-row px-5' }, face(m, true), h('div', {}, m.name), m.external ? null
        : h('button', { type: 'button', class: 'btn btn-ghost btn-square btn-sm', 'aria-label': T`${m.name} aus „${g.name}“ nehmen`, onclick: async () => { await api('group_member_remove', { group: g.id, account: m.id }); await groups(); } }, icon('x')))),
      h('div', { class: 'pb-row px-5' }, h('div', {}, rest.length ? h('select', { class: 'select w-full', 'aria-label': T`Jemanden in „${g.name}“ aufnehmen`, onchange: async (e) => { if (!e.target.value) return; await api('group_member_add', { group: g.id, account: e.target.value }); await groups(); } },
        h('option', { value: '' }, T`Jemanden aufnehmen`), rest.map((a) => h('option', { value: a.id }, a.kind === 'service' ? T`${a.name} (Dienst)` : a.name))) : h('span', { class: 'pb-hint' }, T`Alle sind dabei.`)),
      more(T`Aktionen für „${g.name}“`, [
        g.external ? null : { icon: 'pencil', text: T`Umbenennen`, run: () => ask(T`Gruppe umbenennen`, 'Name', g.name, T`Speichern`, async (name) => { await api('group_rename', { group: g.id, name }); await groups(); }) },
        { icon: 'trash-2', text: T`Gruppe löschen`, run: () => confirmDialog(T`Gruppe löschen`, T`Wer nur über „${g.name}“ auf ein Board kam, verliert den Zugriff. Boards und Konten bleiben.${g.external ? T` Bei der nächsten Anmeldung eines Mitglieds entsteht die Gruppe neu, ohne Rechte.` : ''}`, T`Gruppe löschen`, async () => { await api('group_delete', { group: g.id }); await groups(); }) },
      ])));
  };
  page(crumb(T`Gruppen`), h('div', { class: 'pb-cards' }, h('div', { class: 'pb-actions' }, h('p', { class: 'pb-hint flex-1' }, T`Ein Board teilst du mit einer Gruppe wie mit einer Person. Es gilt immer das höchste Recht.`),
    button(T`Gruppe anlegen`, () => ask(T`Gruppe anlegen`, 'Name', '', T`Gruppe anlegen`, async (name) => { await api('group_create', { name }); await groups(); }))), all.map(one), all.length ? null : h('p', { class: 'pb-hint' }, T`Noch keine Gruppen.`)));
}

async function services() {
  const [{ accounts }, { tokens }] = await Promise.all([api('account_list'), api('token_list')]);
  const all = accounts.filter((a) => a.kind === 'service'), theirs = tokens.filter((t) => all.some((a) => a.id === t.account_id));
  page(crumb(T`Dienste`), h('div', { class: 'pb-cards' }, card(T`KI und Skripte`, button(T`Dienst anlegen`, () => formDialog(T`KI oder Skript anlegen`, field('name', 'Name', 'text', 'off', T`So erscheint der Dienst im Verlauf. Danach bekommt er ein Token und auf jedem Board ein eigenes Recht.`), T`Dienst anlegen`, async (v) => { await api('account_create', { kind: 'service', ...v }); await services(); })),
    all.length ? all.map((a) => h('div', { class: 'pb-row px-5' }, face(a, true), h('div', {}, a.name, h('small', {}, a.disabled ? T`gesperrt` : a.groups.length ? T`Gruppen: ${a.groups.join(', ')}` : T`Dienst`)), a.disabled ? null : button('Token', () => newToken(a, services)), more(T`Aktionen für ${a.name}`, [lock(a, services)]))) : h('p', { class: 'pb-hint p-5' }, T`Noch keine Dienste.`)),
  card(T`Token der Dienste`, null, theirs.length ? theirs.map((t) => tokenRow(t, services)) : h('p', { class: 'pb-hint p-5' }, T`Noch keine Token.`))));
}

async function trash() {
  const { boards } = await api('board_trash');
  page([{ text: T`Einstellungen`, href: '/einstellungen/darstellung', icon: 'settings' }, { text: T`Papierkorb` }], card(T`Gelöschte Boards`, null, h('div', { class: 'p-5' }, boards.length ? boards.map((b) => h('div', { class: 'pb-row' }, h('div', {}, b.title, h('small', {}, T`gelöscht ${timeText(b.deleted_at)}`)),
    h('button', { type: 'button', class: 'btn btn-sm', onclick: async () => { await api('board_restore', { id: b.id }); await loadBoards(); await trash(); toast(T`„${b.title}“ ist wieder da`); } }, T`Wiederherstellen`))) : h('p', { class: 'pb-hint' }, T`Der Papierkorb ist leer.`))));
}

/** Backups of the whole server. */
let timer;
async function backups() {
  clearTimeout(timer);
  const now = await api('backup_list');
  const size = (n) => (n < 1e6 ? T`${Math.max(1, Math.round(n / 1e3))} KB` : T`${(n / 1e6).toLocaleString(LOCALE, { maximumFractionDigits: 1 })} MB`);
  const when = (name) => { const [, y, m, d, t] = name.match(/(\d{4})-(\d\d)-(\d\d)-(\d{4})/); return new Date(Number(y), m - 1, Number(d), Number(t.slice(0, 2)), Number(t.slice(2))).toLocaleString(LOCALE, { dateStyle: 'medium', timeStyle: 'short' }); };
  page(crumb(T`Sicherung`), h('div', { class: 'pb-cards' },
    now.error ? h('div', { role: 'alert', class: 'alert alert-error alert-soft' }, now.error) : null,
    card(T`Sicherungen`, h('button', { type: 'button', class: 'btn btn-sm', disabled: now.running, onclick: async () => { await api('backup_now'); await backups(); } }, now.running ? T`Wird gesichert` : T`Jetzt sichern`),
      now.files.length ? now.files.map((f) => h('div', { class: 'pb-row px-5' }, icon('archive', 'size-5'), h('div', {}, when(f.name), h('small', {}, f.name)), h('span', { class: 'pb-hint' }, size(f.size)))) : h('p', { class: 'pb-hint p-5' }, T`Noch keine Sicherung.`)),
    h('p', { class: 'pb-hint' }, now.on ? T`Jede Nacht ab 3 Uhr, die letzten ${now.keep} bleiben. Sie liegen auf dem Server in ${now.folder}.` : T`Die nächtliche Sicherung ist ausgeschaltet. Von Hand entstandene liegen auf dem Server in ${now.folder}.`),
    h('p', { class: 'pb-hint' }, T`Eine Sicherung enthält alle Boards, Bilder und Konten. Gegen eine kaputte Festplatte hilft sie erst, wenn der Ordner auch woanders liegt. Die Schlüsseldatei pinboard.key ist nicht dabei, bewahre sie getrennt auf: Ohne sie müssen Verbindungen zu Nextcloud und GitHub neu eingerichtet werden.`)));
  if (now.running) timer = setTimeout(() => { if (location.pathname === '/einstellungen/sicherung') backups(); }, 1500);
}

export const settingsPage = (name) => ({ zugaenge: access, verbindungen: () => connectionsPage((...content) => page(crumb(T`Verbindungen`), ...content), card), papierkorb: trash, benachrichtigungen: () => noticesPage((...content) => page(crumb(T`Benachrichtigungen`), ...content), card, row), ...(app.me.is_admin ? { personen: people, gruppen: groups, dienste: services, sicherung: backups, ki: () => aiPage((...content) => page(crumb(T`KI`), ...content), card), postfach: () => mailPage((...content) => page(crumb(T`Postfach`), ...content), card) } : {}) }[name] || look)();
