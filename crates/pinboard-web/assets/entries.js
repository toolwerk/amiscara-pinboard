// Links to take part, and the inbox for what comes in through them.
import { T } from './i18n.js';
import { h, icon, api, toast, dialog, confirmDialog, dateText, timeText, COLORS } from './ui.js';

const address = (l) => `${location.origin}${l.path}`;
async function copy(l) { try { await navigator.clipboard.writeText(address(l)); toast(T`Adresse kopiert`); } catch { shown(l); } }
function shown(l) {
  dialog(T`Mitmach-Link „${l.title}“`, h('div', { class: 'pb-cards' }, h('p', {}, T`Wer diese Adresse öffnet, kann ohne Konto einen Beitrag schreiben. Er erscheint erst, wenn ihn jemand freigibt.`),
    h('div', { class: 'pb-secret' }, address(l)),
    h('div', { class: 'pb-actions' }, h('a', { class: 'btn', href: `${l.path}/aushang`, target: '_blank', rel: 'noopener' }, icon('qr-code'), T`Aushang mit QR-Code`), h('span', { class: 'flex-1' }), h('button', { type: 'button', class: 'btn btn-primary', onclick: () => copy(l) }, icon('copy'), T`Adresse kopieren`))));
}

function create(board, again) {
  const field = (id, label, control, hint) => h('div', { class: 'fieldset' }, h('label', { class: 'fieldset-legend', for: id }, label), control, hint ? h('p', { class: 'label' }, hint) : null);
  const box = (name, checked, text, sub) => h('label', { class: 'pb-row cursor-pointer' }, h('input', { type: 'checkbox', class: 'checkbox', name, checked }), h('div', {}, text, h('small', {}, sub)));
  const columns = board.arrangement === 'free' ? [] : board.columns, areas = board.arrangement === 'columns' ? [] : board.areas;
  const d = dialog(T`Mitmach-Link anlegen`, h('form', { class: 'pb-cards', onsubmit: async (e) => {
    e.preventDefault();
    const v = new FormData(e.target), [kind, id] = (v.get('where') || '').split(' ');
    const made = await api('entry_link_create', { board: board.id, title: v.get('title'), intro: v.get('intro'), days: Number(v.get('days')), ask_name: v.has('name'), show_board: v.has('show'), color: v.get('color'), ...(id ? { [kind]: id } : {}) });
    d.close();
    await again();
    shown({ ...made, title: v.get('title') });
  } },
  field('el-title', T`Überschrift`, h('input', { class: 'input w-full', id: 'el-title', name: 'title', maxlength: 120, required: true, autocomplete: 'off', placeholder: T`Was wünscht ihr euch fürs Dorffest?` })),
  field('el-intro', T`Ein paar Worte dazu`, h('textarea', { class: 'textarea w-full', id: 'el-intro', name: 'intro', rows: 2, maxlength: 600 }), T`Steht auf der Seite und auf dem Aushang, darf leer bleiben.`),
  field('el-where', T`Freigegebenes kommt`, h('select', { class: 'select w-full', id: 'el-where', name: 'where' }, h('option', { value: '' }, board.arrangement === 'columns' ? T`in die erste Spalte` : T`frei auf die Tafel`),
    areas.length ? h('optgroup', { label: T`In einen Bereich` }, areas.map((a) => h('option', { value: `area ${a.id}` }, a.title))) : null, columns.length ? h('optgroup', { label: T`In eine Spalte` }, columns.map((c) => h('option', { value: `column ${c.id}` }, c.title))) : null)),
  h('div', { class: 'pb-two' }, field('el-color', T`Farbe`, h('select', { class: 'select w-full', id: 'el-color', name: 'color' }, Object.entries(COLORS).map(([v, t]) => h('option', { value: v }, t)))),
    field('el-days', T`Gilt`, h('select', { class: 'select w-full', id: 'el-days', name: 'days' }, [[1, T`einen Tag`], [7, T`7 Tage`], [30, T`30 Tage`], [90, T`90 Tage`], [0, T`bis ich ihn lösche`]].map(([v, t]) => h('option', { value: v, selected: v === 30 }, t))))),
  h('div', {}, box('name', true, T`Nach dem Namen fragen`, T`Das Feld darf leer bleiben`), box('show', false, T`Board ansehen lassen`, T`Wie mit einem Lese-Link, ohne Namen, Kommentare und Dateien`)),
  h('div', { class: 'pb-actions' }, h('span', { class: 'flex-1' }), h('button', { type: 'submit', class: 'btn btn-primary' }, T`Mitmach-Link anlegen`))));
  document.getElementById('el-title').focus();
}

/** The part of the dialog for sharing; only for people who manage the board. */
export function joinLinks(board) {
  const rows = h('div', {}), el = h('section', { class: 'pb-open-links' });
  const fill = async () => {
    const { entry_links: all } = await api('entry_link_list', { board: board.id });
    rows.replaceChildren(...all.map((l) => {
      const ok = l.state === 'ok', day = l.expires_at?.slice(0, 10);
      const until = l.state === 'expired' ? T`abgelaufen` : ok ? (day ? T`bis ${dateText(day)}` : T`ohne Ende`) : T`gilt nicht, ${l.account} verwaltet das Board nicht mehr`;
      const what = [until, l.entries === 1 ? T`ein Beitrag` : T`${l.entries} Beiträge`, l.area ? T`in „${l.area}“` : l.column ? T`in „${l.column}“` : null, l.show_board ? T`mit Blick aufs Board` : null];
      return h('div', { class: 'pb-row' }, icon('users'), h('div', {}, l.title, h('small', {}, what.filter(Boolean).join(', '))),
        ok && l.path ? [h('a', { class: 'btn btn-square btn-sm', href: `${l.path}/aushang`, target: '_blank', rel: 'noopener', 'aria-label': T`Aushang für „${l.title}“`, title: T`Aushang mit QR-Code` }, icon('qr-code')), h('button', { type: 'button', class: 'btn btn-sm', onclick: () => copy(l) }, icon('copy'), T`Kopieren`)] : null,
        h('button', { type: 'button', class: 'btn btn-ghost btn-square btn-sm', 'aria-label': T`Mitmach-Link „${l.title}“ löschen`, onclick: () => confirmDialog(T`Mitmach-Link löschen`, T`Über „${l.title}“ kommt danach nichts mehr an. Was schon da ist, bleibt.`, T`Löschen`, async () => { await api('entry_link_delete', { entry_link: l.id }); await fill(); }) }, icon('x')));
    }));
  };
  el.append(h('div', { class: 'pb-actions' }, h('h3', { class: 'pb-side-title flex-1' }, T`Mitmach-Links`), h('button', { type: 'button', class: 'btn btn-sm', onclick: () => create(board, fill) }, T`Mitmach-Link anlegen`)),
    h('p', { class: 'pb-hint' }, T`Leute ohne Konto schreiben etwas für dieses Board, etwa über einen QR-Code im Saal. Es wartet im Eingang, bis jemand es freigibt.`), rows);
  return { el, fill };
}

/** What waits. `after` shows the board anew, `undo` takes a step back. */
export function inboxDialog(board, { after, undo }) {
  const list = h('div', {}), all = h('div', { class: 'pb-actions' });
  let busy = false;
  const d = dialog(T`Eingang`, h('div', { class: 'pb-cards' }, h('p', { class: 'pb-hint' }, T`Beiträge von Leuten ohne Konto. Freigegebene werden Zettel, abgelehnte verschwinden.`), all, list));
  const decide = async (op, entries, text) => {
    if (busy) return;
    busy = true;
    try {
      await api(op, { entries });
      toast(text, false, { text: T`Rückgängig`, run: async () => { await undo(); if (d.open) await fill(); } });
      await Promise.all([fill(), after()]);
    } finally { busy = false; }
  };
  const fill = async () => {
    const { entries } = await api('entry_list', { board: board.id }), some = entries.slice(0, 200).map((e) => e.id);
    all.hidden = entries.length < 2;
    all.replaceChildren(h('button', { type: 'button', class: 'btn btn-sm', onclick: () => decide('entry_accept', some, T`${some.length} Beiträge freigegeben`) }, icon('check'), entries.length > 200 ? T`Die ersten 200 freigeben` : T`Alle freigeben`),
      h('button', { type: 'button', class: 'btn btn-sm', onclick: () => confirmDialog(T`Alle ablehnen`, T`${some.length} Beiträge verschwinden aus dem Eingang. „Rückgängig“ holt sie zurück.`, T`Ablehnen`, () => decide('entry_refuse', some, T`${some.length} Beiträge abgelehnt`)) }, icon('x'), T`Alle ablehnen`));
    list.replaceChildren(...(entries.length ? entries.map((e) => h('article', { class: 'pb-entry' }, h('p', {}, e.text),
      h('small', {}, [e.name || T`ohne Namen`, timeText(e.at), e.area || e.column ? T`für „${e.area || e.column}“` : null].filter(Boolean).join(', ')),
      h('div', { class: 'pb-actions' }, h('button', { type: 'button', class: 'btn btn-primary btn-sm', onclick: () => decide('entry_accept', [e.id], T`Beitrag freigegeben`) }, icon('check'), T`Freigeben`), h('button', { type: 'button', class: 'btn btn-sm', onclick: () => decide('entry_refuse', [e.id], T`Beitrag abgelehnt`) }, T`Ablehnen`))))
      : [h('p', { class: 'pb-hint' }, T`Gerade wartet nichts.`)]));
  };
  fill();
  return { fill, get open() { return d.open; } };
}
