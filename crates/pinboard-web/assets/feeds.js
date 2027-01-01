// Calendar subscriptions: an address each, which a calendar asks by itself.
import { h, icon, api, toast, dialog, confirmDialog, timeText } from './ui.js';
import { app } from './app.js';

const address = (f) => `${location.origin}${f.path}`;
async function copy(f) { try { await navigator.clipboard.writeText(address(f)); toast('Adresse kopiert'); } catch { toast('Der Browser erlaubt das Kopieren nicht. Du kannst die Adresse markieren.', true); } }

export function feedsDialog(board = '') {
  const rows = h('div', {});
  const what = h('select', { class: 'select flex-1', 'aria-label': 'Was soll in den Kalender?' }, h('option', { value: ' mine' }, 'Meine Zettel'), h('option', { value: ' all' }, 'Alle Boards'),
    h('optgroup', { label: 'Ein Board' }, app.boards.filter((b) => !b.template).map((b) => h('option', { value: b.id, selected: b.id === board }, b.title))));
  let fresh = null;
  const fill = async () => {
    const { feeds } = await api('feed_list');
    rows.replaceChildren(...feeds.map((f) => h('div', { class: 'pb-feed' }, h('div', { class: 'pb-row' }, icon('calendar-days'),
      h('div', {}, f.name, h('small', { class: f.state === 'ok' ? '' : 'text-error' }, f.state !== 'ok' ? 'gilt nicht, du siehst das Board nicht mehr' : f.last_used_at ? `zuletzt abgerufen ${timeText(f.last_used_at)}` : 'noch nie abgerufen')),
      f.path && f.state === 'ok' ? h('button', { type: 'button', class: 'btn btn-sm', onclick: () => copy(f) }, icon('copy'), 'Kopieren') : null,
      h('button', { type: 'button', class: 'btn btn-ghost btn-square btn-sm', 'aria-label': `Abo „${f.name}“ löschen`, onclick: () => confirmDialog('Abo löschen', `Der Kalender bekommt für „${f.name}“ danach nichts mehr.`, 'Löschen', async () => { await api('feed_delete', { feed: f.id }); await fill(); }) }, icon('x'))),
    f.id === fresh && f.path ? [h('div', { class: 'pb-secret' }, address(f)), h('p', { class: 'pb-actions mt-2' }, h('a', { class: 'btn btn-sm', href: address(f).replace(/^https?:/, 'webcal:') }, icon('calendar-clock'), 'Im Kalender dieses Geräts öffnen'))] : null)));
  };
  dialog('Kalender abonnieren', h('div', { class: 'pb-cards' },
    h('p', {}, 'Zettel mit Fälligkeit erscheinen in deinem eigenen Kalender und bleiben dort aktuell. Ändern kannst du sie nur hier.'),
    h('form', { class: 'pb-quick', onsubmit: async (e) => {
      e.preventDefault();
      const v = what.value;
      fresh = (await api('feed_create', v.startsWith(' ') ? { scope: v.trim() } : { board: v })).id;
      await fill();
    } }, what, h('button', { type: 'submit', class: 'btn btn-primary' }, icon('plus'), 'Abo anlegen')),
    rows,
    h('p', { class: 'pb-hint' }, 'Die Adresse trägst du im Kalender als Abo ein, bei Apple „Kalenderabonnement“, bei Nextcloud „Neues Kalenderabo“, bei Google „Per URL“. Wer sie kennt, liest die Titel mit. Gib sie also nicht weiter.')));
  fill();
}
