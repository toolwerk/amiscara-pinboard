// Rounds: a clock for everybody on the board, and notes that lie face down.
import { T } from './i18n.js';
import { h, icon, toast, dialog } from './ui.js';

export function workshopDialog(board, act) {
  const box = (name, checked, text, sub, onchange) => h('label', { class: 'pb-row cursor-pointer' }, h('input', { type: 'checkbox', class: 'checkbox', name, checked, onchange }), h('div', {}, text, h('small', {}, sub)));
  const minutes = h('input', { type: 'number', class: 'input w-24', id: 'ws-minutes', name: 'minutes', min: 1, max: 480, value: 5, required: true });
  const time = h('div', { class: 'fieldset' }, h('label', { class: 'fieldset-legend', for: 'ws-minutes' }, T`Minuten`), minutes), reveal = box('reveal', true, T`Von selbst aufdecken`, T`Wenn die Zeit um ist. Sonst deckt „Beenden“ auf.`);
  const fit = (e) => { const f = e.target.form; time.hidden = !f.clock.checked; minutes.required = f.clock.checked; reveal.hidden = !f.clock.checked || !f.covert.checked; f.querySelector('[type=submit]').disabled = !f.clock.checked && !f.covert.checked; };
  const d = dialog(T`Runde beginnen`, h('form', { class: 'pb-cards', onsubmit: async (e) => {
    e.preventDefault();
    const v = new FormData(e.target), covert = v.has('covert'), clock = v.has('clock');
    await act('workshop_start', { board: board.id, title: v.get('title'), covert, ...(clock ? { minutes: Number(v.get('minutes')), reveal: covert && v.has('reveal') } : {}) });
    d.close();
  } },
  h('div', { class: 'fieldset' }, h('label', { class: 'fieldset-legend', for: 'ws-title' }, T`Worum geht es?`), h('input', { class: 'input w-full', id: 'ws-title', name: 'title', maxlength: 120, autocomplete: 'off', placeholder: T`Was lief gut, was nicht?` })),
  h('div', {}, box('clock', true, T`Uhr stellen`, T`Alle auf dem Board sehen, wie viel Zeit noch ist`, fit)), time,
  h('div', {}, box('covert', false, T`Verdeckt schreiben`, T`Neue Zettel liegen umgedreht, bis aufgedeckt wird. Was darauf steht, sieht bis dahin nur, wer sie geschrieben hat.`, fit), reveal),
  h('div', { class: 'pb-actions' }, h('span', { class: 'flex-1' }), h('button', { type: 'submit', class: 'btn btn-primary' }, T`Beginnen`))));
  reveal.hidden = true;
  document.getElementById('ws-title').focus();
}

const two = (n) => String(n).padStart(2, '0');
const clock = (s) => (s >= 3600 ? `${Math.floor(s / 3600)}:${two(Math.floor(s / 60) % 60)}:${two(s % 60)}` : `${Math.floor(s / 60)}:${two(s % 60)}`);
/** The clock of the server counts: from what was left when it was asked. */
const until = new WeakMap();
const left = (w) => { if (!until.has(w)) until.set(w, Date.now() + w.left * 1000); return Math.max(0, Math.ceil((until.get(w) - Date.now()) / 1000)); };
let now = null, rang = null;

/** The line above the board, or nothing. */
export function workshopBar(board, edit, act) {
  const w = board.workshop;
  now = w || null;
  if (!w) { rang = null; return null; }
  const timed = w.left !== null, s = timed ? left(w) : 0;
  // Somebody who comes later has not missed the end.
  if (timed && !s && rang === null) rang = true;
  const more = (n, text) => h('button', { type: 'button', class: 'btn btn-sm', 'aria-label': T`${text} mehr`, onclick: () => { rang = false; return act('workshop_add', { board: board.id, minutes: n }); } }, `+ ${text}`);
  const veiled = w.veiled ? (w.veiled === 1 ? T`Ein Zettel liegt verdeckt` : T`${w.veiled} Zettel liegen verdeckt`) : w.covert ? T`Neue Zettel liegen verdeckt` : '';
  return h('section', { class: 'pb-poll pb-round', 'aria-label': T`Runde` }, timed ? h('strong', { class: `pb-clock${s ? '' : ' is-over'}`, role: 'timer' }, clock(s)) : icon('eye-off', 'size-5'),
    h('div', { class: 'pb-poll-text' }, h('strong', {}, w.title), veiled ? h('span', {}, `${veiled}${w.reveal ? T`, bis die Zeit um ist` : ''}.`) : null),
    edit ? h('div', { class: 'pb-poll-actions' }, more(1, T`1 Minute`), more(5, T`5 Minuten`), h('button', { type: 'button', class: 'btn btn-sm btn-primary', onclick: () => act('workshop_end', { board: board.id }) }, w.veiled || w.covert ? T`Beenden und aufdecken` : T`Beenden`)) : null);
}
setInterval(() => {
  const el = document.querySelector('.pb-clock');
  if (!el || !now || now.left === null) return;
  const s = left(now);
  el.textContent = clock(s);
  el.classList.toggle('is-over', !s);
  if (s) rang = false;
  else if (rang === false) { rang = true; toast(T`Die Zeit ist um`); }
}, 250);
