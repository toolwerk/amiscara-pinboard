// The mail address of a board, and for the administration what was refused.
import { h, icon, api, toast, confirmDialog, timeText } from './ui.js';

/** The part of the dialog for sharing; only for people who manage the board. */
export function mailAddress(board) {
  const rows = h('div', {}), button = h('span', {}), el = h('section', { class: 'pb-open-links', hidden: true });
  const set = async (args) => { await api('mail_address_set', { board, ...args }); await fill(); };
  const fill = async () => {
    const now = await api('mail_address_get', { board });
    el.hidden = !now.possible && !now.on;
    button.replaceChildren(now.on ? '' : h('button', { type: 'button', class: 'btn btn-sm', onclick: () => set({}) }, 'Adresse anlegen'));
    const last = now.last_mail_at ? `zuletzt kam ${timeText(now.last_mail_at)} etwas an` : 'noch nichts angekommen';
    rows.replaceChildren(...(now.on ? [
      now.address ? h('div', { class: 'pb-secret' }, now.address) : h('p', { class: 'text-error' }, 'Das Postfach des Servers ist gerade nicht eingerichtet.'),
      now.state === 'ok' ? null : h('p', { class: 'text-error' }, `${now.account} hat die Adresse angelegt und verwaltet das Board nicht mehr. Mails von Leuten ohne Konto kommen deshalb nicht an. Eine Änderung hier behebt das.`),
      h('div', { class: 'pb-actions mt-2' }, h('span', { class: 'pb-hint flex-1' }, last),
        now.address ? h('button', { type: 'button', class: 'btn btn-sm', onclick: async () => { try { await navigator.clipboard.writeText(now.address); toast('Adresse kopiert'); } catch { toast('Der Browser erlaubt das Kopieren nicht. Du kannst die Adresse markieren.', true); } } }, icon('copy'), 'Kopieren') : null,
        h('button', { type: 'button', class: 'btn btn-sm', onclick: () => confirmDialog('Neue Adresse', 'Die bisherige Adresse gilt danach sofort nicht mehr.', 'Neue Adresse', () => set({ renew: true })) }, icon('rotate-ccw'), 'Neue Adresse'),
        h('button', { type: 'button', class: 'btn btn-ghost btn-square btn-sm', 'aria-label': 'Mail-Adresse löschen', title: 'Mail-Adresse löschen', onclick: () => confirmDialog('Mail-Adresse löschen', 'Mails an diese Adresse kommen danach nicht mehr aufs Board. Was schon da ist, bleibt.', 'Löschen', async () => { await api('mail_address_remove', { board }); await fill(); }) }, icon('x'))),
      h('label', { class: 'pb-row cursor-pointer' }, h('input', { type: 'checkbox', class: 'checkbox', checked: now.open, onchange: (e) => set({ open: e.target.checked }) }), h('div', {}, 'Auch Mails von Leuten ohne Konto', h('small', {}, 'Dann reicht es, die Adresse zu kennen. Solche Zettel tragen das Schlagwort „Mail“ und nennen den Absender.'))),
    ] : []).filter(Boolean));
  };
  el.append(h('div', { class: 'pb-actions' }, h('h3', { class: 'pb-side-title flex-1' }, 'Mail ans Board'), button), h('p', { class: 'pb-hint' }, 'Was an diese Adresse geschickt oder weitergeleitet wird, hängt als Zettel auf dem Board, mit Anhängen. Eine Antwort wird ein Kommentar.'), rows);
  return { el, fill };
}

let timer;
/** Settings: how the mailbox is doing. */
export async function mailPage(page, card) {
  clearTimeout(timer);
  const now = await api('mail_refused_list');
  if (now.running) timer = setTimeout(() => { if (location.pathname === '/einstellungen/postfach') mailPage(page, card); }, 1500);
  const state = !now.on ? h('p', { class: 'pb-hint p-5' }, 'Es ist kein Postfach eingerichtet. Das geht auf dem Server mit den Variablen PINBOARD_IMAP_HOST, PINBOARD_IMAP_USER, PINBOARD_IMAP_PASSWORD und PINBOARD_MAIL_ADDRESS. Danach kann jedes Board unter „Teilen“ eine eigene Adresse bekommen.')
    : h('div', { class: 'pb-row px-5' }, icon('mail'), h('div', {}, now.address.replace('*', '…'), h('small', { class: now.error ? 'text-error' : '' }, now.error || (now.checked_at ? `zuletzt abgerufen ${timeText(now.checked_at)}` : 'noch nicht abgerufen'))));
  page(h('div', { class: 'pb-cards' }, card('Postfach', now.on ? h('button', { type: 'button', class: 'btn btn-sm', disabled: now.running, onclick: async () => { await api('mail_fetch'); await mailPage(page, card); } }, now.running ? 'Wird abgerufen' : 'Jetzt abrufen') : null, state),
    now.on || now.refused.length ? card('Abgewiesene Mails', null, now.refused.length ? now.refused.map((m) => h('div', { class: 'pb-row px-5' }, icon('ban'), h('div', {}, m.subject || '(ohne Betreff)', h('small', {}, `${m.sender || 'unbekannt'}, ${timeText(m.at)}`), h('small', {}, m.reason)))) : h('p', { class: 'pb-hint p-5' }, 'Bisher keine.')) : null,
    now.on ? h('p', { class: 'pb-hint' }, 'Abgewiesene Mails liegen im Postfach im Ordner „Abgewiesen“, übernommene in „Abgelegt“. Der Absender bekommt keine Antwort.') : null));
}
