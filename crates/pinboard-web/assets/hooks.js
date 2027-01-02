// Webhooks of a board: a list with the last deliveries, and one form.
import { T } from './i18n.js';
import { h, icon, api, toast, menu, dialog, confirmDialog, timeText } from './ui.js';

const EVENTS = { 'note.created': T`Zettel angelegt`, 'note.changed': T`Zettel geändert`, 'note.moved': T`Zettel verschoben`, 'note.done': T`Zettel erledigt`, 'note.reopened': T`Zettel wieder geöffnet`, 'note.deleted': T`Zettel gelöscht`, 'comment.created': T`Kommentar geschrieben`, 'board.changed': T`Alles andere, etwa Spalten und Rechte`, test: T`Probe` };
const STATES = { ok: T`angekommen`, waiting: T`unterwegs`, failed: T`aufgegeben` };
const field = (label, id, control, hint) => h('div', { class: 'fieldset' }, h('label', { class: 'fieldset-legend', for: id }, label), control, hint ? h('p', { class: 'pb-hint' }, hint) : null);
const went = (d) => `${EVENTS[d.event] || d.event}, ${timeText(d.at)}: ${d.state === 'waiting' && d.tries ? T`${d.tries === 1 ? T`ein Versuch` : T`${d.tries} Versuche`}, nächster ${timeText(d.next_at)}` : STATES[d.state]}`;

export async function hooksDialog(board) {
  const body = h('div', {}), d = dialog(T`Webhooks für „${board.title}“`, body);
  const load = async () => (await api('hook_list', { board: board.id })).hooks;
  /** Waits a little for the result of a trial. */
  async function watch(id, message) {
    for (let i = 0; i < 12 && d.open; i++) {
      await new Promise((go) => { setTimeout(go, 1000); });
      const one = (await load()).find((x) => x.id === id)?.deliveries.find((x) => x.id === message);
      if (!one) return;
      if (one.state !== 'waiting' || one.tries) { if (body.querySelector('.pb-hooks')) await list(); toast(one.state === 'ok' ? T`Die Probe ist angekommen` : one.error, one.state !== 'ok'); return; }
    }
  }
  const actions = (x) => [
    { icon: 'send', text: T`Probe senden`, run: async () => { const { id } = await api('hook_test', { hook: x.id }); await list(); await watch(x.id, id); } },
    { icon: 'pencil', text: T`Ändern`, run: () => form(x) },
    x.enabled ? { icon: 'ban', text: T`Anhalten`, sub: T`Was noch zu senden war, entfällt`, run: async () => { await api('hook_update', { hook: x.id, enabled: false }); await list(); } }
      : { icon: 'play', text: T`Einschalten`, run: async () => { await api('hook_update', { hook: x.id, enabled: true }); await list(); } },
    { icon: 'trash-2', text: T`Löschen`, run: () => confirmDialog(T`Webhook löschen`, T`„${x.name}“ bekommt danach keine Meldungen mehr. Das lässt sich nicht zurücknehmen.`, T`Löschen`, async () => { await api('hook_delete', { hook: x.id }); await list(); }) },
  ];
  async function list() {
    const hooks = await load();
    body.replaceChildren(
      hooks.length ? h('div', { class: 'pb-hooks' }, hooks.map((x) => {
        const last = x.deliveries[0];
        return h('div', { class: 'pb-row pb-hook' }, h('div', {}, x.name, x.enabled ? null : h('strong', {}, ' (angehalten)'),
          h('small', {}, `${x.host}, ${x.events.length ? x.events.map((e) => EVENTS[e]).join(', ') : T`alle Ereignisse`}`),
          x.problem ? h('small', { class: 'text-error' }, x.problem) : null,
          last ? h('details', {}, h('summary', { class: last.state !== 'ok' && last.error ? 'text-error' : '' }, went(last)),
            h('ul', {}, x.deliveries.map((v) => h('li', {}, went(v), v.error ? h('small', { class: 'text-error' }, v.error) : null)))) : h('small', {}, T`Noch nichts gesendet`)),
        h('button', { type: 'button', class: 'btn btn-ghost btn-square btn-sm', 'aria-label': T`Aktionen für ${x.name}`, 'aria-haspopup': 'menu', onclick: (e) => menu(e.currentTarget, actions(x)) }, icon('ellipsis')));
      })) : h('p', { class: 'pb-hint' }, T`Noch keine Webhooks. Damit meldet das Board jede Änderung an einen anderen Dienst, zum Beispiel an n8n, Node-RED oder ein eigenes Skript.`),
      h('div', { class: 'pb-actions mt-4' }, h('span', { class: 'flex-1' }), h('button', { type: 'button', class: 'btn btn-primary', onclick: () => form(null) }, icon('plus'), T`Webhook anlegen`)));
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
        if (!chosen.length) throw new Error(T`Wähl mindestens ein Ereignis.`);
        if (x) { await api('hook_update', { hook: x.id, ...args }); await list(); } else made(await api('hook_create', { board: board.id, ...args }));
      } catch (err) { wrong.textContent = err.message; wrong.hidden = false; }
    } },
    field('Name', 'hook-name', name, T`Zum Beispiel „n8n“`), field(T`Adresse`, 'hook-url', url, T`Dorthin schickt das Pinboard seine Meldungen. Wer sie kennt, liest mit, was auf dem Board geschieht.`),
    h('fieldset', { class: 'pb-events' }, h('legend', { class: 'fieldset-legend' }, T`Ereignisse`), events), wrong,
    h('div', { class: 'pb-actions' }, h('button', { type: 'button', class: 'btn btn-ghost', onclick: list }, T`Abbrechen`), h('span', { class: 'flex-1' }), h('button', { type: 'submit', class: 'btn btn-primary' }, x ? T`Speichern` : T`Webhook anlegen`))));
    name.focus();
  }
  function made({ id, secret }) {
    body.replaceChildren(h('div', { class: 'pb-cards' }, h('p', {}, T`Mit diesem Geheimnis prüft die Gegenseite, dass eine Meldung wirklich von hier kommt. Es erscheint nur jetzt.`), h('div', { class: 'pb-secret' }, secret),
      h('div', { class: 'pb-actions' }, h('button', { type: 'button', class: 'btn', onclick: async () => { await navigator.clipboard.writeText(secret); toast(T`Kopiert`); } }, icon('copy'), T`Kopieren`), h('span', { class: 'flex-1' }),
        h('button', { type: 'button', class: 'btn btn-primary', onclick: async () => { const t = await api('hook_test', { hook: id }); await list(); await watch(id, t.id); } }, T`Weiter und Probe senden`))));
  }
  await list();
}
