// The bell: who has given me a note, called me, answered, and what is due.
import { T } from './i18n.js';
import { h, icon, api, menu, closeMenu, toast, face, dueText, timeText } from './ui.js';
import { go } from './app.js';
import { connected, onNotice } from './live.js';

const bell = document.getElementById('bell');
let unread = 0, newest = null;

/** „2027-01-08“, with a time „2027-01-08T15:30“. */
const when = (n) => { const [due, due_time] = n.due.split('T'); return dueText({ due, due_time }); };
const KINDS = { assigned: ['user', (n) => T`${n.actor} hat dir „${n.title}“ gegeben`], helper: ['users', (n) => T`${n.actor} hat dich als Helfer bei „${n.title}“ eingetragen`], mention: ['at-sign', (n) => T`${n.actor} hat dich bei „${n.title}“ erwähnt`],
  comment: ['messages-square', (n) => T`${n.actor} hat „${n.title}“ kommentiert`], due: ['calendar-clock', (n) => T`„${n.title}“ ist fällig: ${when(n)}`], remind: ['bell', (n) => T`Erinnerung: „${n.title}“, ${when(n)}`], entry: ['users', (n) => T`Neue Beiträge auf „${n.board}“`] };
const say = (n) => KINDS[n.kind][1](n);
const short = (text) => { const words = text.replace(/[*`]/g, '').replace(/\s+/g, ' ').trim(); return words.length > 140 ? T`${words.slice(0, 140)} (mehr)` : words; };

function draw() {
  bell.replaceChildren(icon('bell', 'size-5'), ...(unread ? [h('span', { class: 'pb-bell-count' }, unread > 99 ? '99+' : unread)] : []));
  bell.setAttribute('aria-label', unread ? T`Benachrichtigungen, ${unread} ungelesen` : T`Benachrichtigungen`);
}

/** A message of the system, if this browser may and the page is not seen. */
function outside(n) {
  if (!document.hidden || !window.pinboardLook.get().notices || !('Notification' in window) || Notification.permission !== 'granted') return;
  // The same tag from several tabs is one message.
  const m = new Notification(say(n), { body: n.text ? short(n.text) : n.board, tag: `pinboard-${n.id}`, icon: '/assets/icon.svg' });
  m.onclick = () => { focus(); m.close(); show(n); };
}

export async function look() {
  const { unread: count, notifications } = await api('notification_list', { limit: 20 });
  const before = newest;
  newest = notifications[0]?.id ?? 0;
  unread = count;
  draw();
  if (before !== null) notifications.filter((n) => n.unread && n.id > before).slice(0, 5).forEach(outside);
  return notifications;
}

async function show(n) {
  closeMenu();
  document.querySelectorAll('dialog[open]').forEach((d) => d.close());
  if (n.unread) await api('notification_read', { notification: n.id });
  go(n.kind === 'entry' ? `/board/${n.board_id}?eingang` : `/board/${n.board_id}?zettel=${n.note}`);
}

async function open() {
  const all = await look();
  const list = h('div', { class: 'pb-inbox' }, all.length ? all.map((n) => h('button', { type: 'button', role: 'menuitem', class: n.unread ? 'is-unread' : '', onclick: () => show(n) },
    ['due', 'remind', 'entry'].includes(n.kind) ? h('span', { class: 'pb-face is-single is-due', 'aria-hidden': 'true' }, icon(n.kind === 'due' ? 'calendar-clock' : KINDS[n.kind][0])) : face({ name: n.actor }, true),
    h('span', {}, say(n), n.text ? h('q', {}, short(n.text)) : null, h('small', {}, `${n.board}, ${timeText(n.at)}${n.unread ? T`, neu` : ''}`)))) : h('p', { class: 'pb-hint' }, T`Hier steht, wenn dir jemand einen Zettel gibt, dich erwähnt oder etwas fällig wird.`));
  menu(bell, [{ title: T`Benachrichtigungen` }, { node: list }, { line: true },
    unread ? { icon: 'check', text: T`Alle als gelesen markieren`, run: async () => { await api('notification_read'); await look(); } } : null,
    { icon: 'settings', text: T`Einstellen`, run: () => go('/einstellungen/benachrichtigungen') }]);
}

export function startBell() {
  draw();
  bell.addEventListener('click', open);
  onNotice(() => look().catch(() => {}));
  look().catch(() => {});
  // Without the stream, such as in a tab in the background, it asks.
  setInterval(() => { if (!connected()) look().catch(() => {}); }, 60000);
  document.addEventListener('visibilitychange', () => { if (!document.hidden) look().catch(() => {}); });
}

// ---- where else they go
let timer;
export async function noticesPage(show, card, row) {
  clearTimeout(timer);
  const now = await api('notify_get');
  const again = () => noticesPage(show, card, row);
  const save = async (args, text) => { await api('notify_set', args); if (text) toast(text); await again(); };
  const look = window.pinboardLook.get(), can = 'Notification' in window && window.isSecureContext;
  const check = (label, checked, change, disabled = false) => h('input', { type: 'checkbox', class: 'checkbox', 'aria-label': label, checked, disabled, onchange: (e) => change(e.target.checked) });
  const url = h('input', { class: 'input w-full', id: 'ntfy', type: 'url', value: now.ntfy_url, placeholder: T`https://ntfy.sh/mein-thema`, autocomplete: 'off', spellcheck: 'false' });
  const token = h('input', { class: 'input w-full', id: 'ntfy-token', type: 'password', autocomplete: 'new-password', placeholder: now.ntfy_has_token ? T`Gespeichert, leer lassen behält es` : '' });
  const kinds = [['assigned', T`Jemand gibt mir einen Zettel`], ['helper', T`Jemand trägt mich als Helfer ein`], ['mention', T`Jemand erwähnt mich mit @`], ['comment', T`Neuer Kommentar`, T`Zu Zetteln, für die ich zuständig bin, bei denen ich mithelfe oder die ich kommentiert habe`], ['due', T`Etwas ist fällig`, T`Morgens am Tag selbst`], ['remind', T`Erinnerung`, T`Zu der Uhrzeit, die am Zettel steht`], ['entry', T`Beiträge über einen Mitmach-Link`, T`Für Links, die ich angelegt habe`]];
  const on = now.mail || now.ntfy_url;
  show(h('div', { class: 'pb-cards' },
    card(T`In diesem Browser`, null, row(T`Meldungen des Systems`, !can ? T`Dieser Browser kann das hier nicht. Die Adresse muss mit https:// beginnen.` : Notification.permission === 'denied' ? T`Der Browser lässt sie nicht zu. Neben der Adresse kannst du sie erlauben.` : T`Wenn das Pinboard offen ist, du aber gerade woanders bist. Die Glocke zeigt immer alles.`,
      check(T`Meldungen des Systems`, can && Boolean(look.notices) && Notification.permission === 'granted', async (yes) => { window.pinboardLook.set({ notices: yes && await Notification.requestPermission() === 'granted' }); again(); }, !can || Notification.permission === 'denied'))),
    card(T`Per Mail`, null, row(T`Mail schicken`, !now.mail_possible ? T`Auf diesem Server ist kein Mailversand eingerichtet.` : !now.email ? T`Dein Konto hat keine E-Mail-Adresse.` : T`An ${now.email}. Mails kommen gesammelt und nur für das, was du nach zwei Minuten noch nicht gelesen hast.`,
      check(T`Mail schicken`, now.mail, (mail) => save({ mail }), !now.mail && (!now.mail_possible || !now.email)))),
    card(T`Rückblick auf die Woche`, null, row(T`Montags per Mail`, !now.mail_possible ? T`Auf diesem Server ist kein Mailversand eingerichtet.` : !now.email ? T`Dein Konto hat keine E-Mail-Adresse.` : T`Was erledigt wurde, was überfällig ist und was kommt. Der erste kommt am nächsten Montag.`,
      h('select', { class: 'select w-auto', 'aria-label': T`Rückblick per Mail`, disabled: !now.weekly && (!now.mail_possible || !now.email), onchange: (e) => save({ weekly: e.target.value }) }, [['', T`Nicht schicken`], ['mine', T`Meine Zettel`], ['all', T`Alle Boards`]].map(([v, t]) => h('option', { value: v, selected: v === now.weekly }, t))))),
    card(T`Aufs Handy mit ntfy`, null, h('form', { class: 'pb-form border-t border-base-300', onsubmit: (e) => { e.preventDefault(); save({ ntfy_url: url.value, ...(token.value ? { ntfy_token: token.value } : {}) }, T`Gespeichert`); } },
      h('p', { class: 'pb-hint' }, T`ntfy ist eine App für Android und iPhone. Denk dir ein Thema mit einem Namen aus, den niemand errät, und abonniere es in der App. Auf ntfy.sh liest es jeder, der den Namen kennt.`),
      h('div', { class: 'fieldset' }, h('label', { class: 'fieldset-legend', for: 'ntfy' }, T`Adresse des Themas`), url),
      h('div', { class: 'fieldset' }, h('label', { class: 'fieldset-legend', for: 'ntfy-token' }, T`Token, nur bei geschützten Themen`), token),
      h('div', { class: 'pb-actions' }, h('button', { type: 'submit', class: 'btn btn-primary btn-sm' }, T`Speichern`), now.ntfy_url ? h('button', { type: 'button', class: 'btn btn-sm', onclick: () => save({ ntfy_url: '', ntfy_token: '' }, T`ntfy ist aus`) }, T`Ausschalten`) : null))),
    card(T`Was per Mail und ntfy kommt`, on ? h('button', { type: 'button', class: 'btn btn-sm', disabled: now.testing, onclick: () => save({ test: true }) }, icon('send'), now.testing ? T`Probe ist unterwegs` : T`Probe schicken`) : null,
      now.result ? h('p', { class: `px-5 pb-4 ${now.result === 'ok' ? 'pb-hint' : 'text-error'}`, role: 'status' }, now.result === 'ok' ? T`Die Probe ist hinausgegangen.` : now.result) : null,
      kinds.map(([k, text, sub]) => row(text, sub, check(text, now.kinds.includes(k), (yes) => save({ kinds: yes ? [...now.kinds, k] : now.kinds.filter((x) => x !== k) })))))));
  if (now.testing) timer = setTimeout(() => { if (location.pathname === '/einstellungen/benachrichtigungen' && !document.activeElement?.matches('input[type=url], input[type=password]')) again(); }, 1500);
}
