// Links to take part, and the inbox for what comes in through them.
import { h, icon, api, toast, dialog, confirmDialog, dateText, timeText, COLORS } from './ui.js';

const address = (l) => `${location.origin}${l.path}`;
async function copy(l) { try { await navigator.clipboard.writeText(address(l)); toast('Adresse kopiert'); } catch { shown(l); } }
function shown(l) {
  dialog(`Mitmach-Link „${l.title}“`, h('div', { class: 'pb-cards' }, h('p', {}, 'Wer diese Adresse öffnet, kann ohne Konto einen Beitrag schreiben. Er erscheint erst, wenn ihn jemand freigibt.'),
    h('div', { class: 'pb-secret' }, address(l)),
    h('div', { class: 'pb-actions' }, h('a', { class: 'btn', href: `${l.path}/aushang`, target: '_blank', rel: 'noopener' }, icon('qr-code'), 'Aushang mit QR-Code'), h('span', { class: 'flex-1' }), h('button', { type: 'button', class: 'btn btn-primary', onclick: () => copy(l) }, icon('copy'), 'Adresse kopieren'))));
}

function create(board, again) {
  const field = (id, label, control, hint) => h('div', { class: 'fieldset' }, h('label', { class: 'fieldset-legend', for: id }, label), control, hint ? h('p', { class: 'label' }, hint) : null);
  const box = (name, checked, text, sub) => h('label', { class: 'pb-row cursor-pointer' }, h('input', { type: 'checkbox', class: 'checkbox', name, checked }), h('div', {}, text, h('small', {}, sub)));
  const columns = board.arrangement === 'free' ? [] : board.columns, areas = board.arrangement === 'columns' ? [] : board.areas;
  const d = dialog('Mitmach-Link anlegen', h('form', { class: 'pb-cards', onsubmit: async (e) => {
    e.preventDefault();
    const v = new FormData(e.target), [kind, id] = (v.get('where') || '').split(' ');
    const made = await api('entry_link_create', { board: board.id, title: v.get('title'), intro: v.get('intro'), days: Number(v.get('days')), ask_name: v.has('name'), show_board: v.has('show'), color: v.get('color'), ...(id ? { [kind]: id } : {}) });
    d.close();
    await again();
    shown({ ...made, title: v.get('title') });
  } },
  field('el-title', 'Überschrift', h('input', { class: 'input w-full', id: 'el-title', name: 'title', maxlength: 120, required: true, autocomplete: 'off', placeholder: 'Was wünscht ihr euch fürs Dorffest?' })),
  field('el-intro', 'Ein paar Worte dazu', h('textarea', { class: 'textarea w-full', id: 'el-intro', name: 'intro', rows: 2, maxlength: 600 }), 'Steht auf der Seite und auf dem Aushang, darf leer bleiben.'),
  field('el-where', 'Freigegebenes kommt', h('select', { class: 'select w-full', id: 'el-where', name: 'where' }, h('option', { value: '' }, board.arrangement === 'columns' ? 'in die erste Spalte' : 'frei auf die Tafel'),
    areas.length ? h('optgroup', { label: 'In einen Bereich' }, areas.map((a) => h('option', { value: `area ${a.id}` }, a.title))) : null, columns.length ? h('optgroup', { label: 'In eine Spalte' }, columns.map((c) => h('option', { value: `column ${c.id}` }, c.title))) : null)),
  h('div', { class: 'pb-two' }, field('el-color', 'Farbe', h('select', { class: 'select w-full', id: 'el-color', name: 'color' }, Object.entries(COLORS).map(([v, t]) => h('option', { value: v }, t)))),
    field('el-days', 'Gilt', h('select', { class: 'select w-full', id: 'el-days', name: 'days' }, [[1, 'einen Tag'], [7, '7 Tage'], [30, '30 Tage'], [90, '90 Tage'], [0, 'bis ich ihn lösche']].map(([v, t]) => h('option', { value: v, selected: v === 30 }, t))))),
  h('div', {}, box('name', true, 'Nach dem Namen fragen', 'Das Feld darf leer bleiben'), box('show', false, 'Board ansehen lassen', 'Wie mit einem Lese-Link, ohne Namen, Kommentare und Dateien')),
  h('div', { class: 'pb-actions' }, h('span', { class: 'flex-1' }), h('button', { type: 'submit', class: 'btn btn-primary' }, 'Mitmach-Link anlegen'))));
  document.getElementById('el-title').focus();
}

/** The part of the dialog for sharing; only for people who manage the board. */
export function joinLinks(board) {
  const rows = h('div', {}), el = h('section', { class: 'pb-open-links' });
  const fill = async () => {
    const { entry_links: all } = await api('entry_link_list', { board: board.id });
    rows.replaceChildren(...all.map((l) => {
      const ok = l.state === 'ok', day = l.expires_at?.slice(0, 10);
      const until = l.state === 'expired' ? 'abgelaufen' : ok ? (day ? `bis ${dateText(day)}` : 'ohne Ende') : `gilt nicht, ${l.account} verwaltet das Board nicht mehr`;
      const what = [until, l.entries === 1 ? 'ein Beitrag' : `${l.entries} Beiträge`, l.area ? `in „${l.area}“` : l.column ? `in „${l.column}“` : null, l.show_board ? 'mit Blick aufs Board' : null];
      return h('div', { class: 'pb-row' }, icon('users'), h('div', {}, l.title, h('small', {}, what.filter(Boolean).join(', '))),
        ok && l.path ? [h('a', { class: 'btn btn-square btn-sm', href: `${l.path}/aushang`, target: '_blank', rel: 'noopener', 'aria-label': `Aushang für „${l.title}“`, title: 'Aushang mit QR-Code' }, icon('qr-code')), h('button', { type: 'button', class: 'btn btn-sm', onclick: () => copy(l) }, icon('copy'), 'Kopieren')] : null,
        h('button', { type: 'button', class: 'btn btn-ghost btn-square btn-sm', 'aria-label': `Mitmach-Link „${l.title}“ löschen`, onclick: () => confirmDialog('Mitmach-Link löschen', `Über „${l.title}“ kommt danach nichts mehr an. Was schon da ist, bleibt.`, 'Löschen', async () => { await api('entry_link_delete', { entry_link: l.id }); await fill(); }) }, icon('x')));
    }));
  };
  el.append(h('div', { class: 'pb-actions' }, h('h3', { class: 'pb-side-title flex-1' }, 'Mitmach-Links'), h('button', { type: 'button', class: 'btn btn-sm', onclick: () => create(board, fill) }, 'Mitmach-Link anlegen')),
    h('p', { class: 'pb-hint' }, 'Leute ohne Konto schreiben etwas für dieses Board, etwa über einen QR-Code im Saal. Es wartet im Eingang, bis jemand es freigibt.'), rows);
  return { el, fill };
}

/** What waits. `after` shows the board anew, `undo` takes a step back. */
export function inboxDialog(board, { after, undo }) {
  const list = h('div', {}), all = h('div', { class: 'pb-actions' });
  let busy = false;
  const d = dialog('Eingang', h('div', { class: 'pb-cards' }, h('p', { class: 'pb-hint' }, 'Beiträge von Leuten ohne Konto. Freigegebene werden Zettel, abgelehnte verschwinden.'), all, list));
  const decide = async (op, entries, text) => {
    if (busy) return;
    busy = true;
    try {
      await api(op, { entries });
      toast(text, false, { text: 'Rückgängig', run: async () => { await undo(); if (d.open) await fill(); } });
      await Promise.all([fill(), after()]);
    } finally { busy = false; }
  };
  const fill = async () => {
    const { entries } = await api('entry_list', { board: board.id }), some = entries.slice(0, 200).map((e) => e.id);
    all.hidden = entries.length < 2;
    all.replaceChildren(h('button', { type: 'button', class: 'btn btn-sm', onclick: () => decide('entry_accept', some, `${some.length} Beiträge freigegeben`) }, icon('check'), entries.length > 200 ? 'Die ersten 200 freigeben' : 'Alle freigeben'),
      h('button', { type: 'button', class: 'btn btn-sm', onclick: () => confirmDialog('Alle ablehnen', `${some.length} Beiträge verschwinden aus dem Eingang. „Rückgängig“ holt sie zurück.`, 'Ablehnen', () => decide('entry_refuse', some, `${some.length} Beiträge abgelehnt`)) }, icon('x'), 'Alle ablehnen'));
    list.replaceChildren(...(entries.length ? entries.map((e) => h('article', { class: 'pb-entry' }, h('p', {}, e.text),
      h('small', {}, [e.name || 'ohne Namen', timeText(e.at), e.area || e.column ? `für „${e.area || e.column}“` : null].filter(Boolean).join(', ')),
      h('div', { class: 'pb-actions' }, h('button', { type: 'button', class: 'btn btn-primary btn-sm', onclick: () => decide('entry_accept', [e.id], 'Beitrag freigegeben') }, icon('check'), 'Freigeben'), h('button', { type: 'button', class: 'btn btn-sm', onclick: () => decide('entry_refuse', [e.id], 'Beitrag abgelehnt') }, 'Ablehnen'))))
      : [h('p', { class: 'pb-hint' }, 'Gerade wartet nichts.')]));
  };
  fill();
  return { fill, get open() { return d.open; } };
}
