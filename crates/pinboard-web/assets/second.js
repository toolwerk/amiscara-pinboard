// The second factor: what to scan, and the codes for an emergency. Used by
// the settings and, without anything else of the page, by the sign-in.
import { T } from './i18n.js';
import { h } from './ui.js';
import { qr } from './qr.js';

export const codeField = (hint) => h('div', { class: 'fieldset' }, h('label', { class: 'fieldset-legend', for: 'code' }, 'Code'),
  h('input', { class: 'input w-full', id: 'code', name: 'code', type: 'text', autocomplete: 'one-time-code', autocapitalize: 'characters', spellcheck: 'false', maxlength: 20, required: true }), h('p', { class: 'label' }, hint));

/** What to do with the app, up to its first code. */
export const offerView = (offer) => h('div', { class: 'pb-cards' },
  h('p', {}, T`Scanne das Bild mit einer Authenticator-App. Das kann auch dein Passwortmanager sein.`), qr(offer.qr, T`QR-Code für die Authenticator-App`),
  h('details', { class: 'pb-offer' }, h('summary', {}, T`Ohne Kamera`), h('p', { class: 'pb-hint' }, T`Gib diesen Schlüssel in der App ein, zeitbasiert, sechs Ziffern:`), h('div', { class: 'pb-secret' }, offer.secret.match(/.{1,4}/g).join(' ')),
    h('a', { class: 'btn btn-sm', href: offer.uri }, T`In der App auf diesem Gerät öffnen`)),
  codeField(T`Die sechs Ziffern, die die App jetzt zeigt`));

function save(codes) {
  const url = URL.createObjectURL(new Blob([T`Notfallcodes für ${location.host}\nJeder gilt einmal.\n\n${codes.join('\n')}\n`], { type: 'text/plain' }));
  h('a', { href: url, download: 'pinboard-notfallcodes.txt' }).click();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
}
export const codesView = (codes, next, run) => h('div', { class: 'pb-cards' },
  h('p', {}, T`Ist das Handy weg, kommst du mit einem dieser Codes hinein. Jeder gilt einmal. Sie erscheinen nur jetzt, heb sie getrennt vom Handy auf.`),
  h('ul', { class: 'pb-codes' }, codes.map((c) => h('li', {}, c))),
  h('div', { class: 'pb-actions' }, h('button', { type: 'button', class: 'btn', onclick: () => save(codes) }, T`Als Datei sichern`), h('span', { class: 'flex-1' }), h('button', { type: 'button', class: 'btn btn-primary', onclick: run }, next)));
