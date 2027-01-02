// One note, open: text, checklist, images, links and history.
import { T, LOCALE } from './i18n.js';
import { h, icon, noteIcon, api, toast, modal, closeButton, dateText, dueText, today, guest, mayEdit } from './ui.js';
import { facePicker, readImage } from './face.js';
import { ageOf, idleDays, current, changeRow, swatches, setOpened, split, alsoOn } from './board.js';
import { write, writers } from './live.js';
import { linkRows, refreshLists } from './links.js';
import { canDictate, listen, weave, NOTHING } from './speech.js';
import { single } from './quick.js';
import { assigneeSelect, helperPicker, talk } from './talk.js';
import { tagEditor, repeatSelect, remindSelect, remindText, ruleText, deleteNotes } from './many.js';
import { arrowRows } from './draw.js';
import { canAsk } from './ai.js';
import { fieldRows } from './fields.js';

export async function openNote(id, { reload, fresh = false }) {
  // `base` is the text the writing began with, `draft` what stands in the
  // field, `clash` the text somebody else has saved in between.
  let note, d, editing = false, base = '', draft = '', clash = null, voice = null;
  const box = h('div', { class: 'modal-box pb-note-box' });
  const comments = talk(id, () => load());

  const change = async (args) => { await api('note_update', { note: id, ...args }); await load(); };

  function edit(on) {
    editing = on;
    clash = null;
    if (on) base = draft = note.body;
    write(on ? id : null);
    render();
  }
  /** Writes what is said into the open text, where the cursor stands. */
  function dictate() {
    const area = box.querySelector('.pb-area'), button = box.querySelector('.pb-dictate'), status = box.querySelector('.pb-voice');
    const before = area.value.slice(0, area.selectionStart), after = area.value.slice(area.selectionEnd);
    let any = false;
    const show = (text) => {
      button.setAttribute('aria-pressed', String(Boolean(voice)));
      button.lastChild.textContent = voice ? T`Diktat beenden` : T`Diktieren`;
      status.textContent = text;
    };
    voice = listen({ long: true, privacy: box.querySelector('.pb-privacy'),
      heard: (said) => {
        any = true;
        const { text, caret } = weave(before, said, after);
        area.value = draft = text;
        area.setSelectionRange(caret, caret);
        if (!after) area.scrollTop = area.scrollHeight;
      },
      ended: (trouble) => { voice = null; show(trouble || (any ? '' : NOTHING)); area.focus(); } });
    show(T`Ich höre zu. „Neue Zeile“, „neuer Absatz“, „Punkt“ und „Komma“ verstehe ich als Zeichen.`);
    area.focus();
  }
  /** Ends it at once; what is in the field stays. */
  function hush() {
    if (!voice) return;
    voice.abort();
    voice = null;
    const button = box.querySelector('.pb-dictate');
    if (!button) return;
    button.setAttribute('aria-pressed', 'false');
    button.lastChild.textContent = T`Diktieren`;
    box.querySelector('.pb-voice').textContent = '';
  }
  /** From the finished text: a new paragraph at its end. */
  function dictateMore() {
    edit(true);
    if (draft.trim()) draft = `${draft.trimEnd()}\n\n`;
    const area = box.querySelector('.pb-area');
    area.value = draft;
    area.setSelectionRange(draft.length, draft.length);
    dictate();
  }

  async function save() {
    hush();
    try {
      await api('note_update', { note: id, body: draft, expected_body: base });
    } catch (e) {
      if (e.code !== 'conflict') throw e;
      note = await api('note_get', { note: id });
      clash = note.body;
      return render();
    }
    editing = false;
    write(null);
    await load();
  }
  /** Both texts, and a choice. Nothing is lost: the other one stays in the history. */
  function clashBox() {
    return h('div', { class: 'pb-conflict', role: 'alert' }, h('p', {}, h('strong', {}, T`Der Text wurde inzwischen geändert.`), T` Deiner steht noch im Feld und ist nicht gespeichert. So lautet der andere:`),
      h('pre', {}, clash || '(leer)'),
      h('div', { class: 'pb-actions' },
        h('button', { type: 'button', class: 'btn btn-sm', onclick: () => { draft = `${draft}\n\n${clash}`; base = clash; clash = null; render(); } }, T`Beide untereinander`),
        h('button', { type: 'button', class: 'btn btn-sm', onclick: () => { base = clash; save(); } }, T`Meinen speichern`),
        h('button', { type: 'button', class: 'btn btn-sm', onclick: () => edit(false) }, T`Den anderen behalten`)));
  }

  let asked = 0;
  async function load() {
    const mine = ++asked, fresh = await api('note_get', { note: id });
    // An older answer may come after a newer one.
    if (mine !== asked) return;
    note = fresh;
    render();
  }

  // The n-th box of the rendered list is the n-th „- [ ]“ of the text.
  function toggleItem(index) {
    let i = -1;
    const before = note.body;
    return api('note_update', { note: id, expected_body: before, body: before.replace(/^(\s*(?:[-*+]|\d+[.)])\s+\[)([ xX])(\])/gm, (all, a, mark, b) => (++i === index ? a + (mark === ' ' ? 'x' : ' ') + b : all)) }).finally(load);
  }

  async function addImage(file) {
    const made = await api('image_add', { note: id, ...await readImage(file) });
    if (!editing) return load();
    // The picture stands at the end of the saved text; the open one gets it too.
    note = await api('note_get', { note: id });
    const at = note.body.lastIndexOf('![');
    if (at >= 0 && note.body.includes(made.url)) {
      draft = `${draft.trimEnd()}\n\n${note.body.slice(at)}`.trim();
      if (note.body.slice(0, at).trim() === base.trim()) base = note.body;
    }
    render();
  }

  /** Pictures go into the text, everything else hangs on the note. */
  async function addFiles(files) {
    for (const file of files) {
      if (file.type.match(/^image\/(png|jpeg|gif|webp)$/)) { await addImage(file); continue; }
      if (file.size > 25 * 1024 * 1024) throw new Error(T`„${file.name}“ ist größer als 25 MB.`);
      if (file.size > 1024 * 1024) toast(T`„${file.name}“ wird hochgeladen`);
      const r = await fetch(`/anhaenge/${id}?name=${encodeURIComponent(file.name)}`, { method: 'POST', headers: { 'Content-Type': 'application/octet-stream' }, body: file });
      if (!r.ok) throw new Error((await r.json().catch(() => null))?.error?.message || T`Die Datei ließ sich nicht hochladen.`);
      if (editing) note = await api('note_get', { note: id });
      else await load();
    }
    if (editing) render();
  }
  const size = (n) => (n < 1e6 ? T`${Math.max(1, Math.round(n / 1e3))} KB` : T`${(n / 1e6).toLocaleString(LOCALE, { maximumFractionDigits: 1 })} MB`);
  const fileRows = (may) => note.file_list.map((f) => h('div', { class: 'pb-row' }, icon('paperclip'), h('div', {}, h('a', { class: 'pb-link', href: `${guest}/anhaenge/${f.id}`, download: f.name }, f.name), h('small', {}, [size(f.size), f.account ? T`von ${f.account}` : null].filter(Boolean).join(', '))),
    may ? h('button', { type: 'button', class: 'btn btn-ghost btn-square btn-sm', 'aria-label': T`„${f.name}“ löschen`, onclick: async () => { await api('file_delete', { file: f.id }); await load(); toast(T`„${f.name}“ gelöscht`, false, { text: T`Rückgängig`, run: async () => { await api('undo', { board: note.board_id }); await load().catch(() => {}); } }); } }, icon('x')) : null));

  function render() {
    hush();
    // The field for a comment is the same one as before: who writes goes on.
    const field = comments.el.contains(document.activeElement) ? document.activeElement : null;
    const marked = field?.matches('textarea') ? [field.selectionStart, field.selectionEnd] : null;
    const places = [box, ...box.children].map((el) => el.scrollTop);
    const board = current(), may = mayEdit(board), lying = note.veiled === 'mine', say = !guest && !lying && board && board.role !== 'read';
    box.style.setProperty('--paper', `var(--n-${note.color})`);
    const title = h('textarea', { class: 'pb-title', 'aria-label': T`Titel`, rows: 1, maxlength: 200, onkeydown: (e) => { if (e.key === 'Enter') { e.preventDefault(); e.target.blur(); } }, onchange: (e) => e.target.value.trim() && change({ title: e.target.value }) }, note.title);
    title.readOnly = !may;
    if (!may) title.tabIndex = -1;
    const text = h('div', { class: 'pb-body' });
    if (editing) {
      const area = h('textarea', { class: 'textarea w-full pb-area', 'aria-label': T`Text in Markdown`, value: draft, oninput: (e) => { hush(); draft = e.target.value; } });
      if (clash !== null) text.append(clashBox());
      area.addEventListener('keydown', (e) => { if (e.key === 'Enter' && (e.metaKey || e.ctrlKey)) save(); });
      text.append(area, h('p', { class: 'pb-hint' }, T`Markdown. „- [ ] Text“ wird zur Checkliste. Bilder kannst du einfügen oder hineinziehen.`),
        h('div', { class: 'pb-actions' }, h('button', { type: 'button', class: 'btn btn-primary btn-sm', onclick: save }, T`Speichern`),
          canDictate ? h('button', { type: 'button', class: 'btn btn-sm pb-mic pb-dictate', 'aria-pressed': 'false', onclick: () => (voice ? voice.stop() : dictate()) }, noteIcon('mic', 'size-4'), h('span', {}, T`Diktieren`)) : null, h('button', { type: 'button', class: 'btn btn-sm', onclick: () => edit(false) }, T`Abbrechen`)), ...(canDictate ? [h('p', { class: 'pb-hint pb-voice', role: 'status' }), h('p', { class: 'pb-hint pb-privacy' })] : []));
    } else if (note.body) {
      // The only HTML from outside; the server has cleaned it.
      text.innerHTML = note.body_html;
      text.querySelectorAll('input[type=checkbox]').forEach((c, i) => { c.disabled = !may; c.addEventListener('change', () => toggleItem(i)); });
      text.querySelectorAll('a[href^="http"]').forEach((a) => { a.target = '_blank'; a.rel = 'noopener noreferrer'; });
    } else text.append(h('p', { class: 'pb-hint' }, may ? T`Noch kein Text.` : T`Kein Text.`));

    const file = h('input', { type: 'file', multiple: true, hidden: true, onchange: (e) => addFiles([...e.target.files]) });
    const column = board?.columns.find((c) => c.id === note.column_id);
    const row = (label, control) => h('div', { class: 'pb-row' }, h('div', {}, label), control);
    const done = async () => { await api('note_done', { note: id, done: !note.done }); await load(); };
    const arrows = arrowRows(id, may, (other) => { d.close(); openNote(other, { reload }); }, async () => { await reload(); await load(); });
    box.replaceChildren(
      h('div', { class: 'pb-note-main' }, h('div', { class: 'pb-note-top-close' }, closeButton()), h('div', { class: 'pb-hint' }, T`Zettel ${note.id}, ${board?.title || ''}${column && board.arrangement !== 'free' ? ` / ${column.title}` : ''}${note.archived ? T`, im Archiv` : note.done ? T`, erledigt` : ''}${board && ageOf(note) ? T`, seit ${idleDays(note)} Tagen nichts passiert` : ''}`), note.cover ? h('img', { class: 'pb-cover-large', src: `${guest}/bilder/${note.cover}`, alt: T`Titelbild` }) : null, title, h('p', { class: 'pb-hint pb-others', role: 'status', hidden: true }), text, file,
        lying ? h('p', { class: 'pb-hint' }, T`Der Zettel liegt verdeckt. Bis jemand aufdeckt, siehst nur du, was darauf steht.`) : null,
        may && lying && !editing ? h('div', { class: 'pb-actions' }, h('button', { type: 'button', class: 'btn btn-primary btn-sm', onclick: () => { edit(true); box.querySelector('.pb-area').focus(); } }, icon('pencil'), T`Text bearbeiten`)) : null,
        may && !lying && !editing ? h('div', { class: 'pb-actions' },
          note.archived ? h('button', { type: 'button', class: 'btn btn-sm', onclick: async () => { await api('notes_change', { notes: [id], archived: false }); await load(); } }, icon('archive'), T`Aus dem Archiv holen`) : null,
          h('button', { type: 'button', class: `btn btn-sm${note.done ? '' : ' btn-primary'}`, onclick: done }, icon(note.done ? 'rotate-ccw' : 'check'), note.done ? T`Wieder öffnen` : T`Auf erledigt setzen`),
          h('button', { type: 'button', class: 'btn btn-sm', onclick: () => { edit(true); box.querySelector('.pb-area').focus(); } }, icon('pencil'), T`Text bearbeiten`),
          canDictate ? h('button', { type: 'button', class: 'btn btn-sm', title: T`Text diktieren (D)`, onclick: dictateMore }, noteIcon('mic', 'size-4'), T`Text diktieren`) : null,
          h('button', { type: 'button', class: 'btn btn-sm', onclick: () => file.click() }, icon('paperclip'), T`Bild oder Datei`),
          canAsk(board) && !note.archived ? h('button', { type: 'button', class: 'btn btn-sm', onclick: () => { const n = note; d.close(); split(n); } }, icon('sparkles'), T`In Aufgaben zerlegen`) : null,
          note.child ? null : h('button', { type: 'button', class: 'btn btn-sm', onclick: async () => { await api('note_to_board', { note: id }); await load(); } }, icon('square-kanban'), T`In Board verwandeln`)) : null,
        note.file_list.length ? h('section', { class: 'pb-files' }, h('h2', { class: 'pb-side-title' }, T`Dateien`), fileRows(may)) : null, lying ? null : comments.el),
      h('aside', { class: 'pb-note-side' }, h('div', { class: 'pb-actions' }, h('h2', { class: 'pb-side-title flex-1' }, T`Eigenschaften`), closeButton()),
        lying ? h('div', {}, row(T`Farbe`, swatches(note.color, (color) => change({ color })))) : h('div', {},
          guest && !note.assignee ? null : row(T`Zuständig`, may ? assigneeSelect(note, (assignee) => change({ assignee })) : note.assignee?.name || T`niemand`),
          may || note.helpers.length ? row(T`Helfer`, may ? helperPicker(note.helpers, (board?.members || []).filter((m) => m.id !== note.assignee?.id), (helpers) => change({ helpers })) : h('span', { class: 'pb-side-value' }, note.helpers.map((p) => p.name).join(', '))) : null,
          row(T`Fällig`, may ? h('input', { type: 'date', class: 'input w-auto', 'aria-label': T`Fällig`, value: note.due || '', onchange: (e) => change({ due: e.target.value }) }) : note.due ? dueText(note) : T`kein Datum`),
          note.due && may ? row(T`Uhrzeit`, h('input', { type: 'time', class: 'input w-auto', 'aria-label': T`Uhrzeit`, value: note.due_time || '', onchange: (e) => change({ time: e.target.value }) })) : null,
          note.due_time && !guest ? row(T`Erinnern`, may ? remindSelect(note, change) : remindText(note.remind ?? -1)) : null,
          note.due ? row(T`Wiederholen`, may ? repeatSelect(note, change) : note.repeat ? ruleText(note.repeat) : T`nicht`) : null,
          may && board && board.arrangement !== 'free' && board.columns.length ? row(T`Spalte`, h('select', { class: 'select w-auto', 'aria-label': T`Spalte`, onchange: async (e) => {
            const c = board.columns.find((x) => x.id === note.column_id);
            await api('note_move', e.target.value ? { note: id, column: e.target.value } : { note: id, x: (c?.x || 0) + 290, y: (c?.y || 0) + 60 });
            await load();
          } }, h('option', { value: '', selected: !note.column_id }, board.arrangement === 'columns' ? T`Ohne Spalte` : T`Frei auf der Tafel`), board.columns.map((c) => h('option', { value: c.id, selected: c.id === note.column_id }, c.title)))) : null,
          may || note.tags.length ? row(T`Schlagworte`, may ? tagEditor(note, board, change) : note.tags.join(', ')) : null,
          ...fieldRows(board, note, may, load),
          may ? row(T`Farbe`, swatches(note.color, (color) => change({ color }))) : null,
          may ? row(T`Icon oder Bild`, h('button', { type: 'button', class: 'btn btn-sm', onclick: () => facePicker(note, load) }, note.icon ? noteIcon(note.icon) : icon('image'), note.icon || note.cover ? T`Ändern` : T`Wählen`)) : null,
          note.child?.accessible ? row(h('span', {}, T`Board`, h('small', {}, T`${note.child.done} von ${note.child.total} erledigt`)), h('a', { class: 'btn btn-sm', href: `/board/${note.child.id}` }, T`Öffnen`)) : null),
        !guest && !lying && (may || note.also.length) ? h('div', {}, h('h2', { class: 'pb-side-title' }, T`Hängt auch auf`), note.also.map((b) => h('div', { class: 'pb-row' }, icon('pin'), h('div', {}, h('a', { class: 'pb-link', href: `/board/${b.board_id}?zettel=${b.note}` }, b.board)))),
          may ? h('button', { type: 'button', class: 'btn btn-sm', onclick: () => alsoOn(note, load) }, icon('plus'), T`Auf ein weiteres Board`) : null) : null,
        (may && !lying) || note.links.length ? h('div', {}, h('h2', { class: 'pb-side-title' }, T`Verknüpft`), linkRows({ ...note, repo: board?.repo?.repo }, may, load)) : null,
        arrows.length ? h('div', {}, h('h2', { class: 'pb-side-title' }, T`Pfeile`), arrows) : null,
        guest ? null : h('div', {}, h('h2', { class: 'pb-side-title' }, T`Verlauf`), h('ul', { class: 'pb-changes' }, note.history.map((c) => changeRow(c, () => load().catch(() => d.close()))))),
        may && !lying ? h('div', { class: 'pb-actions' }, h('button', { type: 'button', class: 'btn btn-sm', onclick: () => deleteNotes([note], T`„${note.title}“`, async (op, args, say) => { await api(op, args); d.close(); toast(say, false, { text: T`Rückgängig`, run: async () => { await api('undo', { board: note.board_id }); reload(); } }); }) }, icon('trash-2'), note.also?.length ? T`Von diesem Board nehmen` : T`Zettel löschen`)) : null));
    comments.show(note.comment_list, say, note.links);
    [box, ...box.children].forEach((el, i) => { el.scrollTop = places[i] || 0; });
    if (marked) { field.focus({ preventScroll: true }); field.setSelectionRange(...marked); }
    people();
  }

  /** Who else writes here, without touching the field. */
  function people() {
    const names = writers(id), el = box.querySelector('.pb-others');
    if (!el) return;
    el.hidden = !names.length;
    el.textContent = names.length ? T`${names.join(', ')} schreibt gerade an diesem Text.` : '';
  }
  async function changed(e) {
    if (e.note ? e.note !== id : !note.links.length || editing) return;
    if (box.contains(document.activeElement) && document.activeElement.matches('.pb-title, input, select')) return;
    const fresh = await api('note_get', { note: id }).catch(() => null);
    if (!fresh) { if (!editing) d?.close(); return; }
    if (editing) { if (fresh.body !== base && clash === null) hint(T`Der Text wurde gerade von jemand anderem geändert. Beim Speichern siehst du beide.`); return; }
    note = fresh;
    render();
    if (!document.hidden) seen();
  }
  const seen = () => api('notification_read', { note: id }).catch(() => {});
  const hint = (text) => { const p = box.querySelector('.pb-others'); p.hidden = false; p.textContent = text; };

  await load();
  seen();
  setOpened({ changed, people });
  if (mayEdit(current())) refreshLists();
  d = modal(box, () => { hush(); comments.leave(); setOpened(null); if (editing) write(null); if (location.search) history.replaceState(null, '', location.pathname); reload(); });
  d.addEventListener('paste', (e) => { const files = [...e.clipboardData.files]; if (files.length && mayEdit(current())) { e.preventDefault(); addFiles(files); } });
  d.addEventListener('keydown', (e) => { if (e.key.toLowerCase() === 'd' && canDictate && !editing && single(e) && !document.querySelector('.pb-menu') && [...document.querySelectorAll('dialog[open]')].at(-1) === d && mayEdit(current())) { e.preventDefault(); dictateMore(); } });
  d.addEventListener('dragover', (e) => e.preventDefault());
  d.addEventListener('drop', (e) => { e.preventDefault(); if (mayEdit(current()) && e.dataTransfer.files.length) addFiles([...e.dataTransfer.files]); });
  if (fresh) box.querySelector('.pb-title').select();
}
