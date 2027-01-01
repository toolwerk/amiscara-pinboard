// Webhooks of a board: a list with the last deliveries, and one form.
import { h, icon, api, toast, menu, dialog, confirmDialog, timeText } from './ui.js';

const EVENTS = { 'note.created': 'Zettel angelegt', 'note.changed': 'Zettel geändert', 'note.moved': 'Zettel verschoben', 'note.done': 'Zettel erledigt', 'note.reopened': 'Zettel wieder geöffnet', 'note.deleted': 'Zettel gelöscht', 'comment.created': 'Kommentar geschrieben', 'board.changed': 'Alles andere, etwa Spalten und Rechte', test: 'Probe' };
const STATES = { ok: 'angekommen', waiting: 'unterwegs', failed: 'aufgegeben' };
const field = (label, id, control, hint) => h('div', { class: 'fieldset' }, h('label', { class: 'fieldset-legend', for: id }, label), control, hint ? h('p', { class: 'pb-hint' }, hint) : null);
const went = (d) => `${EVENTS[d.event] || d.event}, ${timeText(d.at)}: ${d.state === 'waiting' && d.tries ? `${d.tries === 1 ? 'ein Versuch' : `${d.tries} Versuche`}, nächster ${timeText(d.next_at)}` : STATES[d.state]}`;

export async function hooksDialog(board) {
  const body = h('div', {}), d = dialog(`Webhooks für „${board.title}“`, body);
  const load = async () => (await api('hook_list', { board: board.id })).hooks;
  /** Waits a little for the result of a trial. */
  async function watch(id, message) {
    for (let i = 0; i < 12 && d.open; i++) {
      await new Promise((go) => { setTimeout(go, 1000); });
      const one = (await load()).find((x) => x.id === id)?.deliveries.find((x) => x.id === message);
      if (!one) return;
      if (one.state !== 'waiting' || one.tries) { if (body.querySelector('.pb-hooks')) await list(); toast(one.state === 'ok' ? 'Die Probe ist angekommen' : one.error, one.state !== 'ok'); return; }
    }
  }
  const actions = (x) => [
    { icon: 'send', text: 'Probe senden', run: async () => { const { id } = await api('hook_test', { hook: x.id }); await list(); await watch(x.id, id); } },
    { icon: 'pencil', text: 'Ändern', run: () => form(x) },
    x.enabled ? { icon: 'ban', text: 'Anhalten', sub: 'Was noch zu senden war, entfällt', run: async () => { await api('hook_update', { hook: x.id, enabled: false }); await list(); } }
      : { icon: 'play', text: 'Einschalten', run: async () => { await api('hook_update', { hook: x.id, enabled: true }); await list(); } },
    { icon: 'trash-2', text: 'Löschen', run: () => confirmDialog('Webhook löschen', `„${x.name}“ bekommt danach keine Meldungen mehr. Das lässt sich nicht zurücknehmen.`, 'Löschen', async () => { await api('hook_delete', { hook: x.id }); await list(); }) },
  ];
  async function list() {
    const hooks = await load();
    body.replaceChildren(
      hooks.length ? h('div', { class: 'pb-hooks' }, hooks.map((x) => {
        const last = x.deliveries[0];
        return h('div', { class: 'pb-row pb-hook' }, h('div', {}, x.name, x.enabled ? null : h('strong', {}, ' (angehalten)'),
          h('small', {}, `${x.host}, ${x.events.length ? x.events.map((e) => EVENTS[e]).join(', ') : 'alle Ereignisse'}`),
          x.problem ? h('small', { class: 'text-error' }, x.problem) : null,
          last ? h('details', {}, h('summary', { class: last.state !== 'ok' && last.error ? 'text-error' : '' }, went(last)),
            h('ul', {}, x.deliveries.map((v) => h('li', {}, went(v), v.error ? h('small', { class: 'text-error' }, v.error) : null)))) : h('small', {}, 'Noch nichts gesendet')),
        h('button', { type: 'button', class: 'btn btn-ghost btn-square btn-sm', 'aria-label': `Aktionen für ${x.name}`, 'aria-haspopup': 'menu', onclick: (e) => menu(e.currentTarget, actions(x)) }, icon('ellipsis')));
      })) : h('p', { class: 'pb-hint' }, 'Noch keine Webhooks. Damit meldet das Board jede Änderung an einen anderen Dienst, zum Beispiel an n8n, Node-RED oder ein eigenes Skript.'),
      h('div', { class: 'pb-actions mt-4' }, h('span', { class: 'flex-1' }), h('button', { type: 'button', class: 'btn btn-primary', onclick: () => form(null) }, icon('plus'), 'Webhook anlegen')));
  }
  function form(x) {
    const name = h('input', { class: 'input w-full', id: 'hook-name', value: x?.name || '', maxlength: 80, required: true });
    const url = h('input', { class: 'input w-full', id: 'hook-url', type: 'url', value: x?.url || '', placeholder: 'https://', maxlength: 2000, required: true });
    const events = Object.entries(EVENTS).filter(([e]) => e !== 'test').map(([e, text]) => h('label', { class: 'flex items-center gap-3' }, h('input', { type: 'checkbox', class: 'checkbox checkbox-sm', name: 'event', value: e, checked: !x?.events.length || x.events.includes(e) }), h('span', {}, text)));
    const wrong = h('p', { class: 'text-error', role: 'alert', hidden: true });
    body.replaceChildren(h('form', { class: 'pb-cards', onsubmit: async (e) => {
      e.preventDefault();
      const chosen = [...e.target.querySelectorAll('[name=event]:checked')].map((c) => c.value), args = { name: name.value, url: url.value, events: chosen };
      try {
        if (!chosen.length) throw new Error('Wähl mindestens ein Ereignis.');
        if (x) { await api('hook_update', { hook: x.id, ...args }); await list(); } else made(await api('hook_create', { board: board.id, ...args }));
      } catch (err) { wrong.textContent = err.message; wrong.hidden = false; }
    } },
    field('Name', 'hook-name', name, 'Zum Beispiel „n8n“'), field('Adresse', 'hook-url', url, 'Dorthin schickt das Pinboard seine Meldungen. Wer sie kennt, liest mit, was auf dem Board geschieht.'),
    h('fieldset', { class: 'pb-events' }, h('legend', { class: 'fieldset-legend' }, 'Ereignisse'), events), wrong,
    h('div', { class: 'pb-actions' }, h('button', { type: 'button', class: 'btn btn-ghost', onclick: list }, 'Abbrechen'), h('span', { class: 'flex-1' }), h('button', { type: 'submit', class: 'btn btn-primary' }, x ? 'Speichern' : 'Webhook anlegen'))));
    name.focus();
  }
  function made({ id, secret }) {
    body.replaceChildren(h('div', { class: 'pb-cards' }, h('p', {}, 'Mit diesem Geheimnis prüft die Gegenseite, dass eine Meldung wirklich von hier kommt. Es erscheint nur jetzt.'), h('div', { class: 'pb-secret' }, secret),
      h('div', { class: 'pb-actions' }, h('button', { type: 'button', class: 'btn', onclick: async () => { await navigator.clipboard.writeText(secret); toast('Kopiert'); } }, icon('copy'), 'Kopieren'), h('span', { class: 'flex-1' }),
        h('button', { type: 'button', class: 'btn btn-primary', onclick: async () => { const t = await api('hook_test', { hook: id }); await list(); await watch(id, t.id); } }, 'Weiter und Probe senden'))));
  }
  await list();
}
