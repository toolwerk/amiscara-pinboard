// Fields a board has made up: on the note, in the open note, and the sums.
import { h, icon, api, toast, menu, dialog, confirmDialog } from './ui.js';

const KINDS = { number: 'Zahl', text: 'Text', choice: 'Auswahl' };
const WHOLE = new Intl.NumberFormat('de-DE', { maximumFractionDigits: 4 }), MONEY = new Intl.NumberFormat('de-DE', { minimumFractionDigits: 2, maximumFractionDigits: 2 });
const number = (v, unit) => (/^[€$£]|EUR|CHF$/.test(unit) && !Number.isInteger(v) ? MONEY : WHOLE).format(v);
export const amount = (v, f) => `${number(v, f.unit)}${f.unit ? ` ${f.unit}` : ''}`;
const shown = (v, f) => (f.kind === 'number' ? amount(v, f) : v);

/** What a note says, small below its text. */
export function fieldLine(board, n) {
  const all = (board.fields || []).filter((f) => n.fields?.[f.id] !== undefined);
  return all.length ? h('dl', { class: 'pb-says' }, all.map((f) => h('div', {}, h('dt', {}, f.name), h('dd', {}, shown(n.fields[f.id], f))))) : null;
}
/** Sums at the head of a column. */
export function columnSums(board, id) {
  const all = (board.fields || []).filter((f) => f.sum?.columns[id] !== undefined);
  return all.length ? h('p', { class: 'pb-sums' }, all.map((f) => h('span', { title: f.name }, `${f.unit ? '' : `${f.name} `}${amount(f.sum.columns[id], f)}`))) : null;
}
/** And for the whole board. */
export const boardSums = (board) => (board.fields || []).filter((f) => f.kind === 'number' && f.sum.total).map((f) => h('span', { class: 'pb-sum', title: 'Summe aller Zettel auf dem Board' }, `${f.name}: ${amount(f.sum.total, f)}${f.sum.open !== f.sum.total ? `, offen ${amount(f.sum.open, f)}` : ''}`));

/** The rows in the open note. */
export function fieldRows(board, note, may, again) {
  const set = async (f, v) => { try { await api('note_fields', { note: note.id, fields: { [f.id]: v === '' ? null : v } }); } finally { await again(); } };
  return (board?.fields || []).map((f) => {
    const v = note.fields?.[f.id];
    if (!may && v === undefined) return null;
    const control = !may ? h('span', { class: 'pb-side-value' }, shown(v, f))
      : f.kind === 'choice' ? h('select', { class: 'select w-auto', 'aria-label': f.name, onchange: (e) => set(f, e.target.value) }, h('option', { value: '' }, 'nichts'), [...new Set([...f.options, ...(v === undefined ? [] : [v])])].map((o) => h('option', { value: o, selected: o === v }, o)))
        : h('span', { class: 'pb-field' }, h('input', { class: `input ${f.kind === 'number' ? 'is-number' : ''}`, 'aria-label': f.name, inputmode: f.kind === 'number' ? 'decimal' : null, maxlength: 200, value: v === undefined ? '' : f.kind === 'number' ? number(v, f.unit).replace(/\./g, '') : v, onchange: (e) => set(f, e.target.value) }), f.unit ? h('span', {}, f.unit) : null);
    return h('div', { class: 'pb-row' }, h('div', {}, f.name), control);
  }).filter(Boolean);
}

/** Which fields the board has. */
export function fieldsDialog(board, act) {
  const body = h('div', { class: 'pb-cards' }), d = dialog(`Felder von „${board.title}“`, body);
  const field = (id, label, control, hint) => h('div', { class: 'fieldset' }, h('label', { class: 'fieldset-legend', for: id }, label), control, hint ? h('p', { class: 'label' }, hint) : null);
  const list = async () => {
    const { fields } = await api('board_get', { board: board.id });
    const row = (f, i) => h('div', { class: 'pb-row' }, h('div', {}, f.name, h('small', {}, f.kind === 'choice' ? `Auswahl: ${f.options.join(', ')}` : f.kind === 'number' ? `Zahl${f.unit ? ` in ${f.unit}` : ''}, Summe ${amount(f.sum.total, f)}` : 'Text')),
      h('button', { type: 'button', class: 'btn btn-ghost btn-square btn-sm', 'aria-label': `Aktionen für „${f.name}“`, 'aria-haspopup': 'menu', onclick: (e) => menu(e.currentTarget, [
        { icon: 'pencil', text: 'Ändern', run: () => form(f) },
        i ? { icon: 'arrow-up', text: 'Nach oben', run: async () => { await act('field_update', { field: f.id, before: fields[i - 1].id }); await list(); } } : null,
        { icon: 'trash-2', text: 'Löschen', run: () => confirmDialog('Feld löschen', `„${f.name}“ verschwindet von allen Zetteln des Boards. „Rückgängig“ holt es samt Inhalt zurück.`, 'Löschen', async () => { await act('field_delete', { field: f.id }, `Feld „${f.name}“ gelöscht`); await list(); }) },
      ]) }, icon('ellipsis')));
    body.replaceChildren(h('p', { class: 'pb-hint' }, 'Eigene Angaben für die Zettel dieses Boards, zum Beispiel Betrag, Stunden oder Ort. Zahlen zählt das Pinboard je Spalte und fürs ganze Board zusammen.'),
      fields.length ? h('div', {}, fields.map(row)) : h('p', {}, 'Noch keine eigenen Felder.'),
      h('div', { class: 'pb-actions' }, h('span', { class: 'flex-1' }), h('button', { type: 'button', class: 'btn btn-primary', onclick: () => form(null) }, icon('plus'), 'Feld anlegen')));
  };
  const form = (f) => {
    const kind = h('select', { class: 'select w-full', id: 'fd-kind', name: 'kind', disabled: Boolean(f), onchange: () => fit() }, Object.entries(KINDS).map(([v, t]) => h('option', { value: v, selected: v === (f?.kind || 'number') }, v === 'number' ? 'Zahl, wird zusammengezählt' : t)));
    const unit = field('fd-unit', 'Einheit', h('input', { class: 'input w-full', id: 'fd-unit', name: 'unit', maxlength: 12, value: f?.unit || '', autocomplete: 'off' }), 'Zum Beispiel €, h oder m². Darf leer bleiben.');
    const options = field('fd-options', 'Möglichkeiten', h('textarea', { class: 'textarea w-full', id: 'fd-options', name: 'options', rows: 4 }, (f?.options || []).join('\n')), 'Eine je Zeile');
    const fit = () => { unit.hidden = kind.value !== 'number'; options.hidden = kind.value !== 'choice'; };
    fit();
    body.replaceChildren(h('form', { class: 'pb-cards', onsubmit: async (e) => {
      e.preventDefault();
      const v = Object.fromEntries(new FormData(e.target)), k = kind.value, more = { name: v.name, ...(k === 'number' ? { unit: v.unit } : {}), ...(k === 'choice' ? { options: v.options.split('\n') } : {}) };
      await (f ? act('field_update', { field: f.id, ...more }) : act('field_create', { board: board.id, kind: k, ...more }));
      toast(f ? 'Gespeichert' : `Feld „${v.name}“ angelegt`);
      await list();
    } }, field('fd-name', 'Name', h('input', { class: 'input w-full', id: 'fd-name', name: 'name', maxlength: 40, required: true, autocomplete: 'off', value: f?.name || '' })), field('fd-kind', 'Art', kind), unit, options,
    h('div', { class: 'pb-actions' }, h('button', { type: 'button', class: 'btn', onclick: list }, 'Zurück'), h('span', { class: 'flex-1' }), h('button', { type: 'submit', class: 'btn btn-primary' }, f ? 'Speichern' : 'Feld anlegen'))));
    document.getElementById('fd-name').focus();
  };
  list();
  return d;
}
