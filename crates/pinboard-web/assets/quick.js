// A new note without leaving the board: type the title, or say it.
import { h, icon, noteIcon, dialog, toast } from './ui.js';

const Speech = window.SpeechRecognition || window.webkitSpeechRecognition;
/** Browsers without it, such as Firefox, still have the keyboard. */
export const canDictate = Boolean(Speech);
const LANG = 'de-DE';

/** Whether this device can listen by itself: available, downloadable, … */
async function onDevice() {
  if (!Speech?.available || !('processLocally' in Speech.prototype)) return 'unavailable';
  const late = new Promise((r) => { setTimeout(() => r('unavailable'), 800); });
  return Promise.race([Speech.available({ langs: [LANG], processLocally: true }).catch(() => 'unavailable'), late]);
}

/** Speech ends like a sentence, a title does not. */
const asTitle = (text) => { const t = text.trim().replace(/[.。]+$/, ''); return t.charAt(0).toUpperCase() + t.slice(1); };

const WHY = {
  'not-allowed': 'Der Browser darf das Mikrofon hier nicht benutzen. Du kannst es neben der Adresse erlauben.',
  'service-not-allowed': 'Dieser Browser lässt die Spracherkennung nicht zu.',
  'audio-capture': 'Es ist kein Mikrofon da.',
  'no-speech': 'Ich habe nichts gehört. Drück auf das Mikrofon und versuch es noch einmal.',
  network: 'Die Spracherkennung des Browsers ist gerade nicht erreichbar.',
};

/** Asks for the title of a new note. `make(title)` creates it, `open(note)`
    shows it. With `speak` it listens at once and creates the note when the
    voice stops. */
export function quickNote({ speak, make, open }) {
  let ear = null, spoken = false, closed = false, local = false, busy = false;
  const input = h('input', { class: 'input w-full', id: 'quick', maxlength: 200, required: true, autocomplete: 'off', placeholder: 'Titel', oninput: () => stop() });
  const status = h('p', { class: 'pb-hint', role: 'status' }), privacy = h('p', { class: 'pb-hint' });
  const mic = canDictate ? h('button', { type: 'button', class: 'btn btn-square pb-mic', onclick: () => (ear ? stop() : listen()) }, noteIcon('mic', 'size-5')) : null;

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
  async function listen() {
    if (!window.isSecureContext) { show('Diktieren geht nur, wenn die Adresse mit https:// beginnt.'); return; }
    const state = await onDevice();
    if (closed) return;
    local = state === 'available';
    privacy.replaceChildren(...(local ? ['Die Spracherkennung läuft auf diesem Gerät.'] : ['Dein Browser kann die Aufnahme zur Erkennung an seinen Hersteller schicken.',
      state === 'downloadable' ? h('button', { type: 'button', class: 'btn btn-ghost btn-sm', onclick: load }, 'Sprachpaket für dieses Gerät laden') : null].filter(Boolean)));
    const mine = ear = new Speech();
    mine.lang = LANG;
    mine.interimResults = true;
    mine.continuous = false;
    if (local) mine.processLocally = true;
    spoken = false;
    let trouble = '';
    mine.onresult = (e) => {
      if (ear !== mine) return;
      const all = [...e.results];
      input.value = asTitle(all.map((r) => r[0].transcript).join(' ')).slice(0, 200);
      input.setSelectionRange(input.value.length, input.value.length);
      spoken = all.at(-1).isFinal;
    };
    mine.onerror = (e) => { trouble = WHY[e.error] || 'Das Diktat hat nicht geklappt.'; };
    mine.onend = () => {
      if (ear !== mine) return;
      ear = null;
      show(trouble);
      if (spoken && !trouble) create();
      else if (!trouble && !input.value) show(WHY['no-speech']);
    };
    input.value = '';
    try { mine.start(); show('Ich höre zu. Sag den Titel, nach der Pause wird der Zettel angelegt.'); } catch { ear = null; show('Das Diktat hat nicht geklappt.'); }
  }
  async function load(e) {
    e.target.disabled = true;
    e.target.textContent = 'Sprachpaket wird geladen';
    const done = await Speech.install({ langs: [LANG], processLocally: true }).catch(() => false);
    toast(done ? 'Das Sprachpaket ist da. Diktate bleiben jetzt auf diesem Gerät.' : 'Das Sprachpaket ließ sich nicht laden.', !done);
    if (!closed) e.target.remove();
  }

  const d = dialog('Neuer Zettel', h('form', { class: 'pb-cards', onsubmit: (e) => { e.preventDefault(); stop(); create(); } },
    h('div', { class: 'pb-quick' }, h('label', { class: 'sr-only', for: 'quick' }, 'Titel'), input, mic), status,
    h('div', { class: 'pb-actions' }, h('span', { class: 'flex-1' }), h('button', { type: 'submit', class: 'btn btn-primary' }, icon('plus'), 'Anlegen')), privacy));
  d.addEventListener('close', () => { closed = true; stop(); });
  show('');
  input.focus();
  if (speak && canDictate) listen();
}

/** Single keys for the board, unless somebody writes or has switched them off. */
export function keys(map) {
  addEventListener('keydown', (e) => {
    if (e.ctrlKey || e.metaKey || e.altKey || e.repeat || e.isComposing || window.pinboardLook.get().keys === false) return;
    if (document.querySelector('dialog[open], .pb-menu') || e.target.closest?.('input, textarea, select, [contenteditable]')) return;
    const run = map[e.key.toLowerCase()];
    if (run?.()) e.preventDefault();
  });
}
