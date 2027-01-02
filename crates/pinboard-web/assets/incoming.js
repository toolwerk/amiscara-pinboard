// A note from elsewhere: what was shared from a phone, or an address with
// ?title=, ?text= and ?url=. Nothing is written before somebody says so.
import { T } from './i18n.js';
import { h, icon, api, toast, mayEdit } from './ui.js';
import { app, go, home, page } from './app.js';
import { readImage } from './face.js';

const KEY = 'pinboard.share';
const last = () => { try { return localStorage.getItem(KEY); } catch { return null; } };
const isLink = (t) => /^https?:\/\/\S+$/i.test(t);

/** Title and text of the note. Phones put an address now here, now there. */
export function sortOut({ title = '', text = '', url = '' }) {
  let name = title.trim(), body = text.trim();
  const link = url.trim();
  if (!name || isLink(name)) {
    const line = body.split('\n').find((l) => l.trim() && !isLink(l.trim()))?.trim() || '';
    const address = [link, name, body].find(isLink);
    if (name && !body.includes(name) && name !== link) body = `${body}\n\n${name}`.trim();
    // A short first line is a title, a long one stays in the text as well.
    if (line) { name = line.length > 80 ? `${line.slice(0, 77).replace(/\s+\S*$/, '')} …` : line; if (line.length <= 80) body = body.replace(line, '').trim(); }
    else if (address) { try { name = new URL(address).hostname.replace(/^www\./, ''); } catch { name = ''; } }
  }
  if (link && !body.includes(link)) body = `${body}\n\n${link}`.trim();
  return { title: name.replace(/\s+/g, ' ').slice(0, 200), body };
}

export async function sharePage() {
  const q = new URLSearchParams(location.search), draft = q.get('entwurf');
  let got = { title: q.get('title') || '', text: q.get('text') || '', url: q.get('url') || '', files: [] }, trouble = null;
  if (draft === 'voll') trouble = T`Das war zu groß oder gerade zu viel auf einmal. Versuch es gleich noch einmal, am besten mit weniger Bildern.`;
  else if (draft) {
    const r = await fetch(`/api/share/${encodeURIComponent(draft)}`).then((x) => x.json()).catch(() => null);
    if (r?.files) got = r; else trouble = r?.error?.message || T`Der Server antwortet nicht. Bitte versuch es noch einmal.`;
  }
  const boards = app.boards.filter((b) => mayEdit(b) && !b.template), want = sortOut(got);
  if (!boards.length) return page([{ text: T`Neuer Zettel`, icon: 'sticky-note' }], h('p', { class: 'pb-hint' }, T`Es gibt kein Board, das du bearbeiten darfst.`));
  const files = await Promise.all(got.files.map(async (f, i) => new File([await (await fetch(`/api/share/${encodeURIComponent(draft)}/${i}`)).blob()], f.name, { type: kind(f.name) })));
  const first = boards.find((b) => b.id === last()) || home() || boards[0];
  const title = h('input', { class: 'input w-full', id: 'in-title', maxlength: 200, required: true, autocomplete: 'off', value: want.title || (files.length ? (files.length === 1 ? files[0].name.replace(/\.[^.]*$/, '') : T`${files.length} Dateien`) : '') });
  const body = h('textarea', { class: 'textarea w-full', id: 'in-body', rows: Math.min(10, Math.max(3, want.body.split('\n').length + 1)), value: want.body });
  const due = h('input', { class: 'input w-auto', id: 'in-due', type: 'date' });
  const board = h('select', { class: 'select w-full', id: 'in-board' }, boards.map((b) => h('option', { value: b.id, selected: b.id === first.id }, b.title)));
  const mine = h('input', { type: 'checkbox', class: 'checkbox checkbox-sm' });
  const shown = files.map((f) => {
    if (!f.type) return h('span', { class: 'pb-tag' }, f.name);
    const img = h('img', { class: 'pb-shared', alt: f.name });
    const r = new FileReader();
    r.onload = () => { img.src = r.result; };
    r.readAsDataURL(f);
    return img;
  });
  let busy = false;
  const save = async (e) => {
    e.preventDefault();
    if (busy) return;
    busy = true;
    try {
      const made = await api('note_create', { board: board.value, title: title.value, body: body.value, ...(due.value ? { due: due.value } : {}), ...(mine.checked ? { assignee: 'ich' } : {}) });
      try { localStorage.setItem(KEY, board.value); } catch { /* only a convenience */ }
      const failed = [];
      for (const [i, f] of files.entries()) {
        try {
          if (f.type && f.size <= 8 * 1024 * 1024) await api('image_add', { note: made.id, cover: i === 0, ...await readImage(f) });
          else {
            const r = await fetch(`/anhaenge/${made.id}?name=${encodeURIComponent(f.name)}`, { method: 'POST', headers: { 'Content-Type': 'application/octet-stream' }, body: f });
            if (!r.ok) throw new Error();
          }
        } catch { failed.push(f.name); }
      }
      go(`/board/${board.value}`);
      toast(failed.length ? T`Angelegt, aber nicht hochgeladen: ${failed.join(', ')}` : T`„${title.value}“ angelegt`, failed.length > 0, { text: T`Öffnen`, run: () => go(`/board/${board.value}?zettel=${made.id}`) });
    } finally { busy = false; }
  };
  const field = (id, label, control) => h('div', { class: 'fieldset' }, h('label', { class: 'fieldset-legend', for: id }, label), control);
  page([{ text: T`Neuer Zettel`, icon: 'sticky-note' }], h('section', { class: 'admin-card' }, h('form', { class: 'pb-form', onsubmit: save },
    trouble ? h('div', { role: 'alert', class: 'alert alert-error alert-soft' }, trouble) : null,
    shown.length ? h('div', { class: 'pb-shared-list' }, shown) : null,
    field('in-title', T`Titel`, title), field('in-board', T`Board`, board), field('in-body', T`Text`, body), field('in-due', T`Fällig`, due),
    h('label', { class: 'pb-filter-row' }, mine, h('span', {}, T`Ich bin zuständig`)),
    h('div', { class: 'pb-actions' }, h('span', { class: 'flex-1' }), h('button', { type: 'submit', class: 'btn btn-primary' }, icon('plus'), T`Zettel anlegen`)))));
  if (!title.value) title.focus();
}
const kind = (name) => ({ png: 'image/png', jpg: 'image/jpeg', jpeg: 'image/jpeg', gif: 'image/gif', webp: 'image/webp' })[name.split('.').pop().toLowerCase()] || '';
