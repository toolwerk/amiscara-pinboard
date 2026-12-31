// What a note shows on its front: an icon, a picture, or both.
import { h, icon, noteIcon, api, dialog } from './ui.js';

let icons = null;

/** Reads a picture as image_add wants it. */
export async function readImage(file) {
  if (!file?.type.startsWith('image/')) throw new Error('Das ist kein Bild.');
  if (file.size > 8 * 1024 * 1024) throw new Error('Das Bild ist größer als 8 MB.');
  const data = await new Promise((ok, no) => { const r = new FileReader(); r.onload = () => ok(r.result.split(',')[1]); r.onerror = no; r.readAsDataURL(file); });
  return { name: file.name.replace(/\.[^.]*$/, '') || 'Bild', content_base64: data };
}

export async function facePicker(note, done) {
  icons ??= (await api('icon_list')).icons;
  const save = async (args) => { await api('note_update', { note: note.id, ...args }); d.close(); await done(); };
  const file = h('input', { type: 'file', accept: 'image/png,image/jpeg,image/gif,image/webp', hidden: true, onchange: async (e) => {
    await api('image_add', { note: note.id, cover: true, ...await readImage(e.target.files[0]) });
    d.close();
    await done();
  } });
  const grid = h('div', { class: 'pb-icons', role: 'group', 'aria-label': 'Icon' });
  const show = (q) => {
    const hits = icons.filter((i) => `${i.label} ${i.name}`.toLowerCase().includes(q.trim().toLowerCase()));
    grid.replaceChildren(...(hits.length ? hits.map((i) => h('button', { type: 'button', title: i.label, 'aria-label': i.label, 'aria-pressed': String(i.name === note.icon), onclick: () => save({ icon: i.name }) }, noteIcon(i.name, 'size-5')))
      : [h('p', { class: 'pb-hint' }, 'Kein Icon mit diesem Namen.')]));
  };
  const find = h('input', { type: 'search', class: 'input w-full', placeholder: 'Icon suchen', 'aria-label': 'Icon suchen', oninput: (e) => show(e.target.value) });
  show('');
  const d = dialog('Icon oder Bild', h('div', { class: 'pb-cards' },
    h('div', {}, h('h3', { class: 'pb-side-title' }, 'Bild'), note.cover ? h('img', { class: 'pb-cover-large mb-3', src: `/bilder/${note.cover}`, alt: 'Jetziges Titelbild' }) : null, file,
      h('div', { class: 'pb-actions' }, h('button', { type: 'button', class: 'btn btn-sm', onclick: () => file.click() }, icon('upload'), note.cover ? 'Anderes Bild' : 'Bild hochladen'),
        note.cover ? h('button', { type: 'button', class: 'btn btn-sm', onclick: () => save({ cover: '' }) }, 'Bild wegnehmen') : null)),
    h('div', {}, h('div', { class: 'pb-actions' }, h('h3', { class: 'pb-side-title flex-1' }, 'Icon'), note.icon ? h('button', { type: 'button', class: 'btn btn-sm', onclick: () => save({ icon: '' }) }, 'Icon wegnehmen') : null), h('div', { class: 'mt-2' }, find), grid)));
}
