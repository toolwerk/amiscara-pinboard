// Read links in the dialog for sharing: a board for people without an account.
import { h, icon, api, toast, dialog, confirmDialog, dateText, timeText } from './ui.js';

const address = (link) => `${location.origin}${link.path}`;
async function copy(link) {
  // Without HTTPS the browser does not copy: then the address can be picked.
  try { await navigator.clipboard.writeText(address(link)); toast('Adresse kopiert'); } catch { show(link); }
}
function show(link) {
  dialog(`Lese-Link „${link.name}“`, h('div', { class: 'pb-cards' }, h('p', {}, 'Wer diese Adresse kennt, sieht das Board ohne Konto. Gib sie nur weiter, wenn das so sein soll.'),
    h('div', { class: 'pb-secret' }, address(link)),
    navigator.clipboard ? h('div', { class: 'pb-actions' }, h('span', { class: 'flex-1' }), h('button', { type: 'button', class: 'btn btn-primary', onclick: () => copy(link) }, icon('copy'), 'Adresse kopieren')) : null));
}

function create(board, again) {
  const box = (name, text, sub) => h('label', { class: 'pb-row cursor-pointer' }, h('input', { type: 'checkbox', class: 'checkbox', name }), h('div', {}, text, h('small', {}, sub)));
  const d = dialog('Lese-Link anlegen', h('form', { class: 'pb-cards', onsubmit: async (e) => {
    e.preventDefault();
    const v = new FormData(e.target), name = v.get('name');
    const made = await api('read_link_create', { board, name, days: Number(v.get('days')), files: v.has('files'), people: v.has('people') });
    d.close();
    await again();
    show({ ...made, name });
  } },
  h('div', { class: 'fieldset' }, h('label', { class: 'fieldset-legend', for: 'rl-name' }, 'Für wen?'), h('input', { class: 'input w-full', id: 'rl-name', name: 'name', maxlength: 80, required: true, autocomplete: 'off' }), h('p', { class: 'label' }, 'Zum Beispiel „Nachbarn“. Der Name steht nur hier und im Verlauf.')),
  h('div', { class: 'fieldset' }, h('label', { class: 'fieldset-legend', for: 'rl-days' }, 'Gilt'), h('select', { class: 'select w-full', id: 'rl-days', name: 'days' },
    [[7, '7 Tage'], [30, '30 Tage'], [90, '90 Tage'], [365, 'ein Jahr'], [0, 'bis ich ihn lösche']].map(([v, t]) => h('option', { value: v, selected: v === 30 }, t)))),
  h('div', {}, h('p', { class: 'pb-hint' }, 'Zu sehen sind immer Zettel mit Text, Bildern, Fälligkeit und Schlagworten. Auf Wunsch auch:'),
    box('people', 'Zuständige und Kommentare', 'Mit den Namen der Leute'), box('files', 'Dateien', 'Zum Herunterladen')),
  h('div', { class: 'pb-actions' }, h('span', { class: 'flex-1' }), h('button', { type: 'submit', class: 'btn btn-primary' }, 'Lese-Link anlegen'))));
  document.getElementById('rl-name').focus();
}

/** The part of the dialog; only for people who manage the board. */
export function readLinks(board) {
  const rows = h('div', {}), el = h('section', { class: 'pb-open-links' });
  const fill = async () => {
    const { read_links: all } = await api('read_link_list', { board });
    rows.replaceChildren(...all.map((l) => {
      const ok = l.state === 'ok', day = l.expires_at?.slice(0, 10);
      const until = l.state === 'expired' ? 'abgelaufen' : ok ? (day ? `bis ${dateText(day)}` : 'ohne Ende') : `gilt nicht, ${l.account} verwaltet das Board nicht mehr`;
      const what = [until, l.people ? 'mit Kommentaren' : null, l.files ? 'mit Dateien' : null, ok ? (l.last_used_at ? `zuletzt geöffnet ${timeText(l.last_used_at)}` : 'noch nie geöffnet') : null];
      return h('div', { class: 'pb-row' }, icon('link'), h('div', {}, l.name, h('small', {}, what.filter(Boolean).join(', '))),
        ok && l.path ? h('button', { type: 'button', class: 'btn btn-sm', onclick: () => copy(l) }, icon('copy'), 'Kopieren') : null,
        h('button', { type: 'button', class: 'btn btn-ghost btn-square btn-sm', 'aria-label': `Lese-Link „${l.name}“ löschen`, onclick: () => confirmDialog('Lese-Link löschen', `Die Adresse für „${l.name}“ gilt danach sofort nicht mehr.`, 'Löschen', async () => { await api('read_link_delete', { read_link: l.id }); await fill(); }) }, icon('x')));
    }));
  };
  el.append(h('div', { class: 'pb-actions' }, h('h3', { class: 'pb-side-title flex-1' }, 'Lese-Links'), h('button', { type: 'button', class: 'btn btn-sm', onclick: () => create(board, fill) }, 'Lese-Link anlegen')),
    h('p', { class: 'pb-hint' }, 'Zeigen dieses Board Leuten ohne Konto. Ändern können sie nichts, Unterboards sehen sie nicht.'), rows);
  return { el, fill };
}
