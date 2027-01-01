// Boards from a file: an export of this or another Pinboard, Trello, Deck.
import { h, icon, dialog } from './ui.js';

/** `parent`: notes for the new boards lie there afterwards. */
export function importDialog(parent, made) {
  const say = h('p', { class: 'pb-hint', role: 'status' });
  const file = h('input', { type: 'file', class: 'file-input w-full', id: 'import-file', accept: '.zip,.json,application/zip,application/json', required: true });
  const send = h('button', { type: 'submit', class: 'btn btn-primary' }, icon('upload'), 'Importieren');
  const way = (title, ...text) => h('div', {}, h('strong', {}, title), h('p', { class: 'pb-hint' }, ...text));
  const d = dialog('Boards importieren', h('form', { class: 'pb-cards', onsubmit: async (e) => {
    e.preventDefault();
    send.disabled = true;
    say.className = 'pb-hint';
    say.textContent = 'Die Datei wird gelesen.';
    try {
      const query = new URLSearchParams({ utc_offset: -new Date().getTimezoneOffset(), ...(parent ? { parent } : {}) });
      const r = await fetch(`/import?${query}`, { method: 'POST', headers: { 'content-type': 'application/octet-stream' }, body: file.files[0] }).catch(() => { throw new Error('Der Server antwortet nicht. Bitte versuch es noch einmal.'); });
      const out = await r.json();
      if (!r.ok) throw new Error(out.error.message);
      result(out);
    } catch (error) {
      say.className = 'text-error';
      say.textContent = error.message;
      send.disabled = false;
    }
  } },
  h('div', { class: 'fieldset' }, h('label', { class: 'fieldset-legend', for: 'import-file' }, 'Datei'), file),
  h('div', { class: 'pb-ways' },
    way('Pinboard', 'Die ZIP-Datei aus „Exportieren“, mit Bildern, Dateien und Unterboards.'),
    way('Trello', 'Im Menü des Boards unter Drucken und Exportieren die JSON-Datei wählen und speichern.'),
    way('Nextcloud Deck', 'Auf dem Server: ', h('code', {}, 'occ deck:export NAME > deck.json'), '. Alle Boards dieses Kontos kommen mit.')),
  say, h('div', { class: 'pb-actions' }, h('span', { class: 'flex-1' }), send)));
  const result = (out) => {
    const top = out.boards.find((b) => b.top) || out.boards[0], people = out.unknown_people;
    d.querySelector('form').replaceWith(h('div', { class: 'pb-cards' },
      h('ul', { class: 'pb-made' }, out.boards.map((b) => h('li', {}, h('strong', {}, b.title), `, ${b.notes === 1 ? 'ein Zettel' : `${b.notes} Zettel`}`))),
      people.length ? h('p', { class: 'pb-hint' }, `Hier ohne Konto oder ohne Zugriff auf das Board: ${people.join(', ')}. Ihre Namen stehen jetzt im Text der Zettel.`) : null,
      out.missing_files ? h('p', { class: 'pb-hint' }, `Dateien, die im Export fehlen: ${out.missing_files}.`) : null,
      h('div', { class: 'pb-actions' }, h('span', { class: 'flex-1' }), h('button', { type: 'button', class: 'btn btn-primary', onclick: () => d.close() }, parent ? 'Fertig' : 'Board öffnen'))));
    d.addEventListener('close', () => made(top), { once: true });
  };
}
