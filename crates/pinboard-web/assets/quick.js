// A new note without leaving the board: type the title, or say it.
import { h, icon, noteIcon, dialog, toast } from './ui.js';
import { canDictate, listen, NOTHING } from './speech.js';

/** Speech ends like a sentence, a title does not. */
const asTitle = (text) => { const t = text.trim().replace(/[.。]+$/, ''); return t.charAt(0).toUpperCase() + t.slice(1); };

/** Asks for the title of a new note. `make(title)` creates it, `open(note)`
    shows it. With `speak` it listens at once and creates the note when the
    voice stops. */
export function quickNote({ speak, make, open }) {
  let ear = null, spoken = false, busy = false;
  const input = h('input', { class: 'input w-full', id: 'quick', maxlength: 200, required: true, autocomplete: 'off', placeholder: 'Titel', oninput: () => stop() });
  const status = h('p', { class: 'pb-hint', role: 'status' }), privacy = h('p', { class: 'pb-hint' });
  const mic = canDictate ? h('button', { type: 'button', class: 'btn btn-square pb-mic', onclick: () => (ear ? stop() : hear()) }, noteIcon('mic', 'size-5')) : null;

  function show(text) {
    status.textContent = text;
    if (!mic) return;
    mic.setAttribute('aria-pressed', String(Boolean(ear)));
    mic.setAttribute('aria-label', ear ? 'Diktat beenden' : 'Titel diktieren');
    mic.title = ear ? 'Diktat beenden' : 'Titel diktieren';
  }
  /** Ends listening without creating anything. */
  function stop() {
    spoken = false;
    const old = ear;
    ear = null;
    old?.abort();
    show('');
  }
  async function create() {
    const title = input.value.trim();
    if (!title || busy) return;
    busy = true;
    try {
      const note = await make(title);
      d.close();
      toast(`„${title}“ angelegt`, false, { text: 'Öffnen', run: () => open(note) });
    } finally { busy = false; }
  }
  function hear() {
    input.value = '';
    spoken = false;
    ear = listen({ privacy,
      heard: (text, final) => {
        input.value = asTitle(text).slice(0, 200);
        input.setSelectionRange(input.value.length, input.value.length);
        spoken = final;
      },
      ended: (trouble) => {
        ear = null;
        show(trouble || (input.value ? '' : NOTHING));
        if (spoken && !trouble) create();
      } });
    show('Ich höre zu. Sag den Titel, nach der Pause wird der Zettel angelegt.');
  }

  const d = dialog('Neuer Zettel', h('form', { class: 'pb-cards', onsubmit: (e) => { e.preventDefault(); stop(); create(); } },
    h('div', { class: 'pb-quick' }, h('label', { class: 'sr-only', for: 'quick' }, 'Titel'), input, mic), status,
    h('div', { class: 'pb-actions' }, h('span', { class: 'flex-1' }), h('button', { type: 'submit', class: 'btn btn-primary' }, icon('plus'), 'Anlegen')), privacy));
  d.addEventListener('close', stop);
  show('');
  input.focus();
  if (speak && canDictate) hear();
}

/** Single keys for the board, unless somebody writes or has switched them off. */
export const single = (e) => !(e.ctrlKey || e.metaKey || e.altKey || e.repeat || e.isComposing || window.pinboardLook.get().keys === false || e.target.closest?.('input, textarea, select, [contenteditable]'));
export function keys(map) {
  addEventListener('keydown', (e) => {
    if (!single(e) || document.querySelector('dialog[open], .pb-menu')) return;
    const run = map[e.key.toLowerCase()];
    if (run?.()) e.preventDefault();
  });
}
