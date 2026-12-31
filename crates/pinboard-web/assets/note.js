// One note, open: text, checklist, images, links and history.
import { h, icon, noteIcon, api, toast, modal, closeButton, dateText } from './ui.js';
import { facePicker, readImage } from './face.js';
import { current, changeRow, swatches } from './board.js';

export async function openNote(id, { reload, fresh = false }) {
  let note, d, editing = false;
  const box = h('div', { class: 'modal-box pb-note-box' });

  const change = async (args) => { await api('note_update', { note: id, ...args }); await load(); };

  async function load() {
    note = await api('note_get', { note: id });
    render();
  }

  // The n-th box of the rendered list is the n-th „- [ ]“ of the text.
  function toggleItem(index) {
    let i = -1;
    return change({ body: note.body.replace(/^(\s*(?:[-*+]|\d+[.)])\s+\[)([ xX])(\])/gm, (all, a, mark, b) => (++i === index ? a + (mark === ' ' ? 'x' : ' ') + b : all)) });
  }

  async function addImage(file) {
    await api('image_add', { note: id, ...await readImage(file) });
    await load();
  }

  function render() {
    const board = current(), edit = board && board.role !== 'read';
    box.style.setProperty('--paper', `var(--n-${note.color})`);
    const title = h('textarea', { class: 'pb-title', 'aria-label': 'Titel', rows: 1, maxlength: 200, onkeydown: (e) => { if (e.key === 'Enter') { e.preventDefault(); e.target.blur(); } }, onchange: (e) => e.target.value.trim() && change({ title: e.target.value }) }, note.title);
    title.readOnly = !edit;
    const text = h('div', { class: 'pb-body' });
    if (editing) {
      const area = h('textarea', { class: 'textarea w-full pb-area', 'aria-label': 'Text in Markdown', value: note.body });
      const save = async () => { editing = false; await change({ body: area.value }); };
      area.addEventListener('keydown', (e) => { if (e.key === 'Enter' && (e.metaKey || e.ctrlKey)) save(); });
      text.append(area, h('p', { class: 'pb-hint' }, 'Markdown. „- [ ] Text“ wird zur Checkliste. Bilder kannst du einfügen oder hineinziehen.'),
        h('div', { class: 'pb-actions' }, h('button', { type: 'button', class: 'btn btn-primary btn-sm', onclick: save }, 'Speichern'), h('button', { type: 'button', class: 'btn btn-sm', onclick: () => { editing = false; render(); } }, 'Abbrechen')));
    } else if (note.body) {
      // The only HTML from outside; the server has cleaned it.
      text.innerHTML = note.body_html;
      text.querySelectorAll('input[type=checkbox]').forEach((c, i) => { c.disabled = !edit; c.addEventListener('change', () => toggleItem(i)); });
      text.querySelectorAll('a[href^="http"]').forEach((a) => { a.target = '_blank'; a.rel = 'noopener noreferrer'; });
    } else text.append(h('p', { class: 'pb-hint' }, edit ? 'Noch kein Text.' : 'Kein Text.'));

    const file = h('input', { type: 'file', accept: 'image/png,image/jpeg,image/gif,image/webp', hidden: true, onchange: (e) => addImage(e.target.files[0]) });
    const column = board?.columns.find((c) => c.id === note.column_id);
    const row = (label, control) => h('div', { class: 'pb-row' }, h('div', {}, label), control);
    const done = async () => { await api('note_done', { note: id, done: !note.done }); await load(); };
    box.replaceChildren(
      h('div', { class: 'pb-note-main' }, h('div', { class: 'pb-hint' }, `Zettel ${note.id}, ${board?.title || ''}${column && board.arrangement !== 'free' ? ` / ${column.title}` : ''}${note.done ? ', erledigt' : ''}`), note.cover ? h('img', { class: 'pb-cover-large', src: `/bilder/${note.cover}`, alt: 'Titelbild' }) : null, title, text, file,
        edit && !editing ? h('div', { class: 'pb-actions' },
          h('button', { type: 'button', class: `btn btn-sm${note.done ? '' : ' btn-primary'}`, onclick: done }, icon(note.done ? 'rotate-ccw' : 'check'), note.done ? 'Wieder öffnen' : 'Auf erledigt setzen'),
          h('button', { type: 'button', class: 'btn btn-sm', onclick: () => { editing = true; render(); box.querySelector('.pb-area').focus(); } }, icon('pencil'), 'Text bearbeiten'),
          h('button', { type: 'button', class: 'btn btn-sm', onclick: () => file.click() }, icon('image'), 'Bild'),
          note.child ? null : h('button', { type: 'button', class: 'btn btn-sm', onclick: async () => { await api('note_to_board', { note: id }); await load(); } }, icon('square-kanban'), 'In Board verwandeln')) : null),
      h('aside', { class: 'pb-note-side' }, h('div', { class: 'pb-actions' }, h('h2', { class: 'pb-side-title flex-1' }, 'Eigenschaften'), closeButton()),
        h('div', {},
          row('Fällig', edit ? h('input', { type: 'date', class: 'input w-auto', 'aria-label': 'Fällig', value: note.due || '', onchange: (e) => change({ due: e.target.value }) }) : note.due ? dateText(note.due) : 'kein Datum'),
          edit && board && board.arrangement !== 'free' && board.columns.length ? row('Spalte', h('select', { class: 'select w-auto', 'aria-label': 'Spalte', onchange: async (e) => {
            const c = board.columns.find((x) => x.id === note.column_id);
            await api('note_move', e.target.value ? { note: id, column: e.target.value } : { note: id, x: (c?.x || 0) + 290, y: (c?.y || 0) + 60 });
            await load();
          } }, h('option', { value: '', selected: !note.column_id }, board.arrangement === 'columns' ? 'Ohne Spalte' : 'Frei auf der Tafel'), board.columns.map((c) => h('option', { value: c.id, selected: c.id === note.column_id }, c.title)))) : null,
          edit ? row('Farbe', swatches(note.color, (color) => change({ color }))) : null,
          edit ? row('Icon oder Bild', h('button', { type: 'button', class: 'btn btn-sm', onclick: () => facePicker(note, load) }, note.icon ? noteIcon(note.icon) : icon('image'), note.icon || note.cover ? 'Ändern' : 'Wählen')) : null,
          note.child?.accessible ? row(h('span', {}, 'Board', h('small', {}, `${note.child.done} von ${note.child.total} erledigt`)), h('a', { class: 'btn btn-sm', href: `/board/${note.child.id}` }, 'Öffnen')) : null),
        h('div', {}, h('h2', { class: 'pb-side-title' }, 'Verlauf'), h('ul', { class: 'pb-changes' }, note.history.map((c) => changeRow(c, () => load().catch(() => d.close()))))),
        edit ? h('div', { class: 'pb-actions' }, h('button', { type: 'button', class: 'btn btn-sm', onclick: async () => { await api('note_delete', { note: id }); d.close(); toast(`„${note.title}“ gelöscht`, false, { text: 'Rückgängig', run: async () => { await api('undo', { board: note.board_id }); reload(); } }); } }, icon('trash-2'), 'Zettel löschen')) : null));
  }

  await load();
  d = modal(box, () => { if (location.search) history.replaceState(null, '', location.pathname); reload(); });
  d.addEventListener('paste', (e) => { const f = [...e.clipboardData.files].find((x) => x.type.startsWith('image/')); if (f && current()?.role !== 'read') { e.preventDefault(); addImage(f); } });
  d.addEventListener('dragover', (e) => e.preventDefault());
  d.addEventListener('drop', (e) => { e.preventDefault(); if (current()?.role !== 'read' && e.dataTransfer.files[0]) addImage(e.dataTransfer.files[0]); });
  if (fresh) box.querySelector('.pb-title').select();
}
