// The mail address of a board, and for the administration what was refused.
import { T } from './i18n.js';
import { h, icon, api, toast, confirmDialog, timeText } from './ui.js';

/** The part of the dialog for sharing; only for people who manage the board. */
export function mailAddress(board) {
  const rows = h('div', {}), button = h('span', {}), el = h('section', { class: 'pb-open-links', hidden: true });
  const set = async (args) => { await api('mail_address_set', { board, ...args }); await fill(); };
  const fill = async () => {
    const now = await api('mail_address_get', { board });
    el.hidden = !now.possible && !now.on;
    button.replaceChildren(now.on ? '' : h('button', { type: 'button', class: 'btn btn-sm', onclick: () => set({}) }, T`Adresse anlegen`));
    const last = now.last_mail_at ? T`zuletzt kam ${timeText(now.last_mail_at)} etwas an` : T`noch nichts angekommen`;
    rows.replaceChildren(...(now.on ? [
      now.address ? h('div', { class: 'pb-secret' }, now.address) : h('p', { class: 'text-error' }, T`Das Postfach des Servers ist gerade nicht eingerichtet.`),
      now.state === 'ok' ? null : h('p', { class: 'text-error' }, T`${now.account} hat die Adresse angelegt und verwaltet das Board nicht mehr. Mails von Leuten ohne Konto kommen deshalb nicht an. Eine Änderung hier behebt das.`),
      h('div', { class: 'pb-actions mt-2' }, h('span', { class: 'pb-hint flex-1' }, last),
        now.address ? h('button', { type: 'button', class: 'btn btn-sm', onclick: async () => { try { await navigator.clipboard.writeText(now.address); toast(T`Adresse kopiert`); } catch { toast(T`Der Browser erlaubt das Kopieren nicht. Du kannst die Adresse markieren.`, true); } } }, icon('copy'), T`Kopieren`) : null,
        h('button', { type: 'button', class: 'btn btn-sm', onclick: () => confirmDialog(T`Neue Adresse`, T`Die bisherige Adresse gilt danach sofort nicht mehr.`, T`Neue Adresse`, () => set({ renew: true })) }, icon('rotate-ccw'), T`Neue Adresse`),
        h('button', { type: 'button', class: 'btn btn-ghost btn-square btn-sm', 'aria-label': T`Mail-Adresse löschen`, title: T`Mail-Adresse löschen`, onclick: () => confirmDialog(T`Mail-Adresse löschen`, T`Mails an diese Adresse kommen danach nicht mehr aufs Board. Was schon da ist, bleibt.`, T`Löschen`, async () => { await api('mail_address_remove', { board }); await fill(); }) }, icon('x'))),
      h('label', { class: 'pb-row cursor-pointer' }, h('input', { type: 'checkbox', class: 'checkbox', checked: now.open, onchange: (e) => set({ open: e.target.checked }) }), h('div', {}, T`Auch Mails von Leuten ohne Konto`, h('small', {}, T`Dann reicht es, die Adresse zu kennen. Solche Zettel tragen das Schlagwort „Mail“ und nennen den Absender.`))),
    ] : []).filter(Boolean));
  };
  el.append(h('div', { class: 'pb-actions' }, h('h3', { class: 'pb-side-title flex-1' }, T`Mail ans Board`), button), h('p', { class: 'pb-hint' }, T`Was an diese Adresse geschickt oder weitergeleitet wird, hängt als Zettel auf dem Board, mit Anhängen. Eine Antwort wird ein Kommentar.`), rows);
  return { el, fill };
}

let timer;
/** Settings: how the mailbox is doing. */
export async function mailPage(page, card) {
  clearTimeout(timer);
  const now = await api('mail_refused_list');
  if (now.running) timer = setTimeout(() => { if (location.pathname === '/einstellungen/postfach') mailPage(page, card); }, 1500);
  const state = !now.on ? h('p', { class: 'pb-hint p-5' }, T`Es ist kein Postfach eingerichtet. Das geht auf dem Server mit den Variablen PINBOARD_IMAP_HOST, PINBOARD_IMAP_USER, PINBOARD_IMAP_PASSWORD und PINBOARD_MAIL_ADDRESS. Danach kann jedes Board unter „Teilen“ eine eigene Adresse bekommen.`)
    : h('div', { class: 'pb-row px-5' }, icon('mail'), h('div', {}, now.address.replace('*', '…'), h('small', { class: now.error ? 'text-error' : '' }, now.error || (now.checked_at ? T`zuletzt abgerufen ${timeText(now.checked_at)}` : T`noch nicht abgerufen`))));
  page(h('div', { class: 'pb-cards' }, card(T`Postfach`, now.on ? h('button', { type: 'button', class: 'btn btn-sm', disabled: now.running, onclick: async () => { await api('mail_fetch'); await mailPage(page, card); } }, now.running ? T`Wird abgerufen` : T`Jetzt abrufen`) : null, state),
    now.on || now.refused.length ? card(T`Abgewiesene Mails`, null, now.refused.length ? now.refused.map((m) => h('div', { class: 'pb-row px-5' }, icon('ban'), h('div', {}, m.subject || T`(ohne Betreff)`, h('small', {}, `${m.sender || T`unbekannt`}, ${timeText(m.at)}`), h('small', {}, m.reason)))) : h('p', { class: 'pb-hint p-5' }, T`Bisher keine.`)) : null,
    now.on ? h('p', { class: 'pb-hint' }, T`Abgewiesene Mails liegen im Postfach im Ordner „Abgewiesen“, übernommene in „Abgelegt“. Der Absender bekommt keine Antwort.`) : null));
}
