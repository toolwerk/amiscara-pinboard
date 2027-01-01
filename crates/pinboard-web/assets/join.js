// The pages behind a link to take part: the form, and a sheet with the code.
import { h, icon } from './ui.js';
import { qr } from './qr.js';

const home = location.pathname.split('/').slice(0, 3).join('/');
const KEY = 'pinboard.join';
const known = () => { try { return localStorage.getItem(KEY) || ''; } catch { return ''; } };

async function ask(path, body) {
  const r = await fetch(home + path, body && { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body) }).catch(() => { throw new Error('Keine Verbindung. Versuch es bitte noch einmal.'); });
  const out = await r.json().catch(() => null);
  if (!r.ok) throw new Error(r.status === 429 ? 'Gerade kommen sehr viele Beiträge an. Versuch es in einer Minute noch einmal.' : out?.error?.message || 'Das hat nicht geklappt. Versuch es bitte noch einmal.');
  return out;
}

function form(main, call) {
  const text = h('textarea', { class: 'textarea w-full', id: 'text', rows: 4, maxlength: 1000, required: true, oninput: () => { left.textContent = text.value.length > 800 ? `Noch ${1000 - text.value.length} Zeichen` : ''; } });
  const name = h('input', { class: 'input w-full', id: 'name', maxlength: 60, autocomplete: 'name', value: known() });
  const trap = h('input', { name: 'website', tabindex: -1, autocomplete: 'off' });
  const left = h('p', { class: 'pb-hint' }), error = h('div', { role: 'alert', class: 'alert alert-error alert-soft', hidden: true }), button = h('button', { type: 'submit', class: 'btn btn-primary' }, icon('send'), 'Absenden');
  const look = call.board ? h('a', { class: 'btn', href: call.board }, icon('square-kanban'), 'Board ansehen') : null;
  const card = h('section', { class: 'admin-card' });
  const write = () => {
    card.replaceChildren(h('div', { class: 'admin-card-head' }, h('h1', { class: 'pb-card-title' }, call.title)), h('form', { class: 'pb-form', onsubmit: async (e) => {
      e.preventDefault();
      button.disabled = true;
      error.hidden = true;
      try {
        await ask('/beitrag', { text: text.value, name: name.value, website: trap.value });
        try { if (call.ask_name) localStorage.setItem(KEY, name.value); } catch { /* only a convenience */ }
        text.value = '';
        thanks();
      } catch (x) { error.textContent = x.message; error.hidden = false; } finally { button.disabled = false; }
    } }, error, call.intro ? h('p', { class: 'pb-join-intro' }, call.intro) : null,
    h('div', { class: 'fieldset' }, h('label', { class: 'fieldset-legend', for: 'text' }, 'Dein Beitrag'), text, left),
    call.ask_name ? h('div', { class: 'fieldset' }, h('label', { class: 'fieldset-legend', for: 'name' }, 'Dein Name, wenn du magst'), name) : null,
    h('div', { class: 'pb-trap', 'aria-hidden': 'true' }, trap),
    h('div', { class: 'pb-actions' }, look, h('span', { class: 'flex-1' }), button),
    h('p', { class: 'pb-hint' }, `Dein Beitrag wird gelesen, bevor er auf der Tafel erscheint. Gespeichert werden ${call.ask_name ? 'Text, Name' : 'der Text'} und Zeit, sonst nichts.`)));
    left.textContent = '';
    text.focus();
  };
  const thanks = () => {
    const more = h('button', { type: 'button', class: 'btn btn-primary', onclick: write }, icon('plus'), 'Noch einen Beitrag');
    card.replaceChildren(h('div', { class: 'admin-card-head' }, h('h1', { class: 'pb-card-title', role: 'status' }, 'Danke, ist angekommen')), h('div', { class: 'pb-form' }, h('p', {}, 'Dein Beitrag erscheint auf der Tafel, sobald ihn jemand freigegeben hat.'), h('div', { class: 'pb-actions' }, look, h('span', { class: 'flex-1' }), more)));
    more.focus();
  };
  write();
  main.append(card);
}

function poster(main, call) {
  main.replaceChildren(h('h1', {}, call.title), call.intro ? h('p', { class: 'pb-join-intro' }, call.intro) : '', qr(call.picture, `QR-Code für ${call.address}`),
    h('p', {}, 'Mit der Kamera des Handys scannen, Beitrag schreiben, absenden.'), h('p', { class: 'pb-poster-address' }, call.address),
    h('button', { type: 'button', class: 'btn btn-primary', onclick: () => print() }, icon('printer'), 'Drucken'));
}

const main = document.getElementById('join') || document.getElementById('poster');
ask('/daten').then((call) => { document.title = `${call.title} · Pinboard`; (main.id === 'join' ? form : poster)(main, call); })
  .catch((e) => main.append(h('div', { role: 'alert', class: 'alert alert-error' }, e.message)));
