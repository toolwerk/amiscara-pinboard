// Voting with dots: the bar above the board and the dots on the notes.
import { h, icon, api, toast, dialog } from './ui.js';

const points = (n) => (n === 1 ? '1 Punkt' : `${n} Punkte`);

/** `act` runs an operation and draws the board anew. */
export function pollDialog(board, act) {
  const title = h('input', { class: 'input w-full', id: 'poll-title', maxlength: 120, placeholder: 'Was machen wir zuerst?' });
  const dots = h('input', { type: 'number', class: 'input w-24', id: 'poll-dots', min: 1, max: 20, value: 3, required: true });
  const hidden = h('input', { type: 'checkbox', class: 'checkbox checkbox-sm' });
  const d = dialog('Abstimmen', h('form', { class: 'pb-cards', onsubmit: async (e) => {
    e.preventDefault();
    await act('poll_start', { board: board.id, title: title.value, dots: Number(dots.value), hidden: hidden.checked }, 'Abstimmung begonnen');
    d.close();
  } },
  h('p', { class: 'pb-hint' }, 'Alle mit Zugriff auf das Board kleben Punkte auf die Zettel, auch wer nur lesen darf.', board.poll ? ' Das Ergebnis der letzten Abstimmung verschwindet dabei.' : ''),
  h('div', { class: 'fieldset' }, h('label', { class: 'fieldset-legend', for: 'poll-title' }, 'Frage'), title),
  h('div', { class: 'fieldset' }, h('label', { class: 'fieldset-legend', for: 'poll-dots' }, 'Punkte je Person'), dots),
  h('label', { class: 'flex gap-3' }, hidden, h('span', {}, 'Verdeckt abstimmen', h('small', { class: 'pb-hint block' }, 'Die Punkte der anderen erscheinen erst am Ende.'))),
  h('div', { class: 'pb-actions' }, h('span', { class: 'flex-1' }), h('button', { type: 'submit', class: 'btn btn-primary' }, 'Abstimmung beginnen'))));
  title.focus();
}

const voters = (n) => (!n ? 'Noch hat niemand abgestimmt' : n === 1 ? 'Eine Person hat abgestimmt' : `${n} Personen haben abgestimmt`);

/** The line above the board, or nothing. */
export function pollBar(board, edit, act) {
  const p = board.poll;
  if (!p) return null;
  const button = (text, op, said, kind = '') => h('button', { type: 'button', class: `btn btn-sm ${kind}`, onclick: () => act(op, { board: board.id }, said) }, text);
  return h('section', { class: 'pb-poll', 'aria-label': 'Abstimmung' },
    h('div', { class: 'pb-poll-text' }, h('strong', {}, p.title), h('span', {}, p.running
      ? [p.left ? `Du hast noch ${p.left} von ${p.dots} ${p.dots === 1 ? 'Punkt' : 'Punkten'}` : 'Du hast alle Punkte vergeben', `. ${voters(p.voters)}.`, p.hidden ? ' Verdeckt bis zum Ende.' : '']
      : `Ergebnis. ${voters(p.voters)}.`)),
    edit ? h('div', { class: 'pb-poll-actions' }, p.running ? button('Beenden', 'poll_end', 'Abstimmung beendet', 'btn-primary')
      : [button('Nach Ergebnis sortieren', 'poll_sort', 'Nach Ergebnis sortiert'), button('Ausblenden', 'poll_clear', 'Abstimmung weggenommen')]) : null);
}

let busy = false;
/** The dots on a note, with the buttons while the voting runs. */
export function voteRow(board, n, again) {
  const p = board.poll, v = n.votes;
  if (!p || !v) return null;
  if (!p.running) return v.total ? h('div', { class: 'pb-votes is-result' }, h('strong', {}, points(v.total)), v.mine ? h('span', {}, `${v.mine} von dir`) : null) : null;
  if (n.done && !v.mine) return null;
  const set = async (dots) => {
    if (busy) return;
    busy = true;
    try { await api('poll_vote', { note: n.id, dots }); } catch (e) { toast(e.message, true); } finally { busy = false; }
    await again();
    const row = document.querySelector(`.pb-note[data-id="${n.id}"] .pb-votes`);
    (row?.querySelector(dots > v.mine ? '[data-more]:not(:disabled)' : '[data-less]') || row?.querySelector('button:not(:disabled)'))?.focus({ preventScroll: true });
  };
  return h('div', { class: 'pb-votes', role: 'group', 'aria-label': `Punkte für „${n.title}“` },
    h('button', { type: 'button', class: 'pb-vote', 'data-more': '', disabled: !p.left, 'aria-label': `Punkt auf „${n.title}“ kleben`, title: 'Punkt kleben', onclick: () => set(v.mine + 1) }, icon('plus', 'size-3.5')),
    v.mine ? h('button', { type: 'button', class: 'pb-dots', 'data-less': '', 'aria-label': `${points(v.mine)} von dir, einen wegnehmen`, title: 'Einen Punkt wegnehmen', onclick: () => set(v.mine - 1) }, v.mine > 6 ? [h('i'), h('span', {}, `× ${v.mine}`)] : Array.from({ length: v.mine }, () => h('i'))) : null,
    v.total ? h('span', { class: 'pb-votes-all' }, `${v.total} gesamt`) : null);
}
