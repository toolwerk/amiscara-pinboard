// Who looks after a note, and the comments on it.
import { T, LANG } from './i18n.js';
import { h, icon, noteIcon, api, menu, confirmDialog, face, dueText, isLate, today, timeText, mayEdit } from './ui.js';
import { page } from './app.js';
import { current } from './board.js';
import { canDictate, listen, weave, NOTHING } from './speech.js';

/** The list of everybody who can look after a note of the open board. */
export function assigneeSelect(note, change) {
  const people = [...current().members].sort((a, b) => a.name.localeCompare(b.name, LANG));
  // Who has lost the access stays visible until somebody changes it.
  if (note.assignee && !people.some((p) => p.id === note.assignee.id)) people.push(note.assignee);
  return h('select', { class: 'select w-auto', 'aria-label': T`Zuständig`, onchange: (e) => change(e.target.value) },
    h('option', { value: '', selected: !note.assignee }, T`Niemand`),
    people.map((p) => h('option', { value: p.id, selected: p.id === note.assignee?.id }, p.kind === 'service' ? T`${p.name} (Dienst)` : p.name)));
}

/** Names with a cross, and a list to add one. `change` gets all the ids. */
export function helperPicker(list, people, change, label = T`Helfer hinzufügen`) {
  const left = people.filter((p) => !list.some((x) => x.id === p.id)).sort((a, b) => a.name.localeCompare(b.name, LANG));
  return h('div', { class: 'pb-tag-editor' }, list.map((p) => h('span', { class: 'pb-tag' }, p.name, h('button', { type: 'button', 'aria-label': T`${p.name} austragen`, onclick: () => change(list.filter((x) => x !== p).map((x) => x.id)) }, icon('x', 'size-3')))),
    left.length ? h('select', { class: 'select select-sm w-auto', 'aria-label': label, onchange: (e) => e.target.value && change([...list.map((x) => x.id), e.target.value]) }, h('option', { value: '' }, T`Hinzufügen`), left.map((p) => h('option', { value: p.id }, p.kind === 'service' ? T`${p.name} (Dienst)` : p.name))) : null);
}

/** A field for Markdown that offers names after an @ and can listen. */
function writer({ value = '', label, button, save, cancel }) {
  let voice = null, hits = [], at = 0, groups = null, busy = false;
  const list = h('div', { class: 'pb-names', role: 'listbox', 'aria-label': T`Namen`, hidden: true });
  const area = h('textarea', { class: 'textarea w-full pb-say', 'aria-label': label, placeholder: T`Kommentar, mit @Name sagst du jemandem Bescheid`, rows: 2, value });
  const status = h('p', { class: 'pb-hint pb-voice', role: 'status' }), privacy = h('p', { class: 'pb-hint pb-privacy' });

  const close = () => { list.hidden = true; hits = []; };
  function pick(name) {
    const before = area.value.slice(0, area.selectionStart).replace(/@[^@\n]*$/, `@${name} `), after = area.value.slice(area.selectionStart);
    area.value = before + after;
    area.setSelectionRange(before.length, before.length);
    close();
    area.focus();
  }
  function draw() {
    list.replaceChildren(...hits.map((x, i) => h('button', { type: 'button', role: 'option', 'aria-selected': String(i === at), tabindex: -1, onpointerdown: (e) => { e.preventDefault(); pick(x.name); } },
      x.group ? h('span', { class: 'pb-face is-single is-group', 'aria-hidden': 'true' }, icon('users')) : face(x, true), h('span', {}, x.name, x.group ? h('small', {}, T`Gruppe`) : null))));
    list.hidden = !hits.length;
  }
  async function offer() {
    const word = area.value.slice(0, area.selectionStart).match(/(?:^|[^\p{L}\p{N}])@([^@\n]{0,40})$/u)?.[1];
    if (word === undefined || !current()) return close();
    groups ??= api('member_list', { board: current().id }).then((r) => r.groups.map((g) => ({ name: g.name, group: true })), () => []);
    const all = [...current().members, ...await groups];
    hits = all.filter((x) => x.name.toLowerCase().startsWith(word.toLowerCase())).slice(0, 6);
    // „@Anna “ is finished.
    if (hits.length === 1 && hits[0].name.toLowerCase() === word.toLowerCase()) hits = [];
    at = 0;
    draw();
  }
  function hush() { voice?.abort(); voice = null; show(''); }
  const mic = canDictate ? h('button', { type: 'button', class: 'btn btn-square btn-sm pb-mic', onclick: () => (voice ? voice.stop() : dictate()) }, noteIcon('mic', 'size-4')) : null;
  function show(text) {
    status.textContent = text;
    if (!mic) return;
    mic.setAttribute('aria-pressed', String(Boolean(voice)));
    mic.setAttribute('aria-label', voice ? T`Diktat beenden` : T`Kommentar diktieren`);
    mic.title = voice ? T`Diktat beenden` : T`Kommentar diktieren`;
  }
  function dictate() {
    const before = area.value.slice(0, area.selectionStart), after = area.value.slice(area.selectionEnd);
    let any = false;
    voice = listen({ long: true, privacy,
      heard: (said) => { any = true; const { text, caret } = weave(before, said, after); area.value = text; area.setSelectionRange(caret, caret); },
      ended: (trouble) => { voice = null; show(trouble || (any ? '' : NOTHING)); area.focus(); } });
    show(T`Ich höre zu.`);
    area.focus();
  }
  async function send() {
    if (!area.value.trim() || busy) return;
    hush();
    busy = true;
    try { await save(area.value); area.value = ''; } finally { busy = false; }
  }
  area.addEventListener('input', () => { if (voice) hush(); offer(); });
  area.addEventListener('blur', close);
  area.addEventListener('keydown', (e) => {
    if (!list.hidden) {
      if (e.key === 'ArrowDown' || e.key === 'ArrowUp') { e.preventDefault(); at = (at + (e.key === 'ArrowDown' ? 1 : -1) + hits.length) % hits.length; draw(); return; }
      if ((e.key === 'Enter' || e.key === 'Tab') && !e.ctrlKey && !e.metaKey) { e.preventDefault(); pick(hits[at].name); return; }
      if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); close(); return; }
    }
    if (e.key === 'Enter' && (e.ctrlKey || e.metaKey)) { e.preventDefault(); send(); }
  });
  show('');
  const el = h('div', { class: 'pb-writer' }, h('div', { class: 'pb-writer-field' }, area, list),
    h('div', { class: 'pb-actions' }, h('button', { type: 'button', class: 'btn btn-sm', onclick: send }, icon('send'), button), mic, cancel ? h('button', { type: 'button', class: 'btn btn-sm', onclick: () => { hush(); cancel(); } }, T`Abbrechen`) : null), status, privacy);
  return { el, area, hush };
}

/** Comments that were begun and not sent, for as long as the page is open. */
const drafts = new Map();

/** The comments below the text of a note. What is being written stays while
    the rest of the page is drawn anew. */
export function talk(note, again) {
  let changing = null, shared = false;
  const fresh = writer({ value: drafts.get(note) || '', label: T`Neuer Kommentar`, button: T`Kommentieren`, save: async (body) => { await api('comment_add', { note, body }); await again(); } });
  const list = h('div', { class: 'pb-talk' }), outside = h('p', { class: 'pb-hint' });
  const title = h('h2', { class: 'pb-side-title' }, T`Kommentare`);
  const el = h('section', { class: 'pb-talk-box' }, title, list, fresh.el, outside);

  function row(c, may) {
    if (changing?.id === c.id) return changing.writer.el;
    const body = h('div', { class: 'pb-body' });
    // HTML from the server, which has cleaned it, as with the text of a note.
    body.innerHTML = c.body_html;
    body.querySelectorAll('input[type=checkbox]').forEach((x) => { x.disabled = true; });
    body.querySelectorAll('a[href^="http"]').forEach((a) => { a.target = '_blank'; a.rel = 'noopener noreferrer'; });
    const entries = [
      c.mine ? { icon: 'pencil', text: T`Ändern`, run: () => {
        const end = async () => { changing = null; await again(); };
        changing = { id: c.id, writer: writer({ value: c.body, label: T`Kommentar ändern`, button: T`Speichern`, cancel: end, save: async (text) => { await api('comment_update', { comment: c.id, body: text }); await end(); } }) };
        again().then(() => changing?.writer.area.focus());
      } } : null,
      c.mine || current()?.role === 'manage' ? { icon: 'trash-2', text: T`Löschen`, run: () => confirmDialog(T`Kommentar löschen`, T`Über den Verlauf lässt er sich zurückholen.`, T`Löschen`, async () => { await api('comment_delete', { comment: c.id }); await again(); }) } : null,
    ].filter(Boolean);
    return h('article', { class: 'pb-comment' }, face({ name: c.account, kind: c.account_kind }, true),
      h('div', {}, h('div', { class: 'pb-comment-head' }, h('strong', {}, c.account), h('span', {}, `${timeText(c.at)}${c.account_kind === 'github' ? T`, bei GitHub` : c.account_kind === 'mail' ? T`, per Mail` : ''}${c.edited ? T`, geändert` : ''}`)), body),
      may && entries.length ? h('button', { type: 'button', class: 'btn btn-ghost btn-square btn-sm', 'aria-label': T`Aktionen für den Kommentar von ${c.account}`, 'aria-haspopup': 'menu', onclick: (e) => menu(e.currentTarget, entries) }, icon('ellipsis')) : null);
  }
  return {
    el,
    show(all, may, links) {
      shared = links.some((l) => l.comments);
      title.textContent = all.length ? T`Kommentare (${all.length})` : T`Kommentare`;
      list.replaceChildren(...all.map((c) => row(c, may)));
      fresh.el.hidden = !may;
      el.hidden = !may && !all.length;
      outside.textContent = shared && may ? T`Kommentare erscheinen auch im verknüpften Issue bei GitHub.` : '';
    },
    /** When the note is closed. */
    leave() { fresh.hush(); changing?.writer.hush(); drafts.set(note, fresh.area.value); },
  };
}

/** Everything the signed-in person looks after, over all boards. */
export async function minePage() {
  const { notes } = await api('assigned_list');
  const now = today(), week = today(7);
  const parts = [[T`Überfällig`, isLate], [T`In den nächsten sieben Tagen`, (n) => n.due >= now && n.due <= week && !isLate(n)], [T`Später`, (n) => n.due > week], [T`Ohne Datum`, (n) => !n.due]];
  const row = (n) => h('div', { class: 'pb-row px-5' },
    h('button', { type: 'button', class: 'pb-check is-plain', disabled: !mayEdit(n), 'aria-pressed': 'false', 'aria-label': T`„${n.title}“ auf erledigt setzen`, onclick: async () => { await api('note_done', { note: n.id }); await minePage(); } }, h('span')),
    n.icon ? noteIcon(n.icon, 'size-5') : null,
    h('a', { class: 'pb-row-link', href: `/board/${n.board_id}?zettel=${n.id}` }, n.title, h('small', {}, `${n.column ? `${n.board} / ${n.column}` : n.board}${n.helping ? T`, du hilfst mit` : ''}`)),
    n.due ? h('span', { class: isLate(n) ? 'text-error font-medium' : '' }, dueText(n)) : null);
  const cards = parts.map(([title, fits]) => [title, notes.filter(fits)]).filter(([, all]) => all.length)
    .map(([title, all]) => h('section', { class: 'admin-card' }, h('div', { class: 'admin-card-head' }, h('h2', { class: 'pb-card-title' }, `${title} (${all.length})`)), all.map(row)));
  page([{ text: T`Meine Zettel`, icon: 'user' }], h('div', { class: 'pb-cards' }, cards.length ? cards : h('section', { class: 'admin-card' }, h('p', { class: 'pb-hint p-5' }, T`Du bist für keinen offenen Zettel zuständig. Im geöffneten Zettel steht rechts „Zuständig“, dort kannst du dich eintragen. Auch Zettel, bei denen du mithilfst, erscheinen hier.`))));
}
