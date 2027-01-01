// The second factor: what to scan, and the codes for an emergency. Used by
// the settings and, without anything else of the page, by the sign-in.
import { h } from './ui.js';

const SVG = 'http://www.w3.org/2000/svg';
/** Dark on white in every theme, or a camera does not know it. */
function picture({ size, path }) {
  const svg = document.createElementNS(SVG, 'svg'), dots = document.createElementNS(SVG, 'path');
  // Four empty dots around it belong to the code.
  svg.setAttribute('viewBox', `-4 -4 ${size + 8} ${size + 8}`);
  svg.setAttribute('class', 'pb-qr');
  svg.setAttribute('role', 'img');
  svg.setAttribute('aria-label', 'QR-Code für die Authenticator-App');
  dots.setAttribute('d', path);
  svg.append(dots);
  return svg;
}

export const codeField = (hint) => h('div', { class: 'fieldset' }, h('label', { class: 'fieldset-legend', for: 'code' }, 'Code'),
  h('input', { class: 'input w-full', id: 'code', name: 'code', type: 'text', autocomplete: 'one-time-code', autocapitalize: 'characters', spellcheck: 'false', maxlength: 20, required: true }), h('p', { class: 'label' }, hint));

/** What to do with the app, up to its first code. */
export const offerView = (offer) => h('div', { class: 'pb-cards' },
  h('p', {}, 'Scanne das Bild mit einer Authenticator-App. Das kann auch dein Passwortmanager sein.'), picture(offer.qr),
  h('details', { class: 'pb-offer' }, h('summary', {}, 'Ohne Kamera'), h('p', { class: 'pb-hint' }, 'Gib diesen Schlüssel in der App ein, zeitbasiert, sechs Ziffern:'), h('div', { class: 'pb-secret' }, offer.secret.match(/.{1,4}/g).join(' ')),
    h('a', { class: 'btn btn-sm', href: offer.uri }, 'In der App auf diesem Gerät öffnen')),
  codeField('Die sechs Ziffern, die die App jetzt zeigt'));

function save(codes) {
  const url = URL.createObjectURL(new Blob([`Notfallcodes für ${location.host}\nJeder gilt einmal.\n\n${codes.join('\n')}\n`], { type: 'text/plain' }));
  h('a', { href: url, download: 'pinboard-notfallcodes.txt' }).click();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
}
export const codesView = (codes, next, run) => h('div', { class: 'pb-cards' },
  h('p', {}, 'Ist das Handy weg, kommst du mit einem dieser Codes hinein. Jeder gilt einmal. Sie erscheinen nur jetzt, heb sie getrennt vom Handy auf.'),
  h('ul', { class: 'pb-codes' }, codes.map((c) => h('li', {}, c))),
  h('div', { class: 'pb-actions' }, h('button', { type: 'button', class: 'btn', onclick: () => save(codes) }, 'Als Datei sichern'), h('span', { class: 'flex-1' }), h('button', { type: 'button', class: 'btn btn-primary', onclick: run }, next)));
