// Help from a language model. It only proposes: nothing hangs on the board
// before somebody has looked at it.
import { h, icon, api, toast, dialog, COLORS } from './ui.js';

const sleep = (ms) => new Promise((r) => { setTimeout(r, ms); });
/** Whether the buttons are of use on this board. */
export const canAsk = (board) => Boolean(board?.ai?.on && board.ai.host);
const where = (board) => h('p', { class: 'pb-hint pb-ai-where' }, icon('sparkles'), h('span', {}, `Der Inhalt geht dafür an ${board.ai.host}.`));

/** Asks and waits. null: the dialog was closed in the meantime. */
async function answer(d, args) {
  const { job } = await api('ai_start', args);
  for (let n = 0; d.open; n += 1) {
    await sleep(n < 10 ? 700 : 2000);
    if (!d.open) return null;
    const r = await api('ai_result', { job });
    if (r.status === 'ready') return r;
    if (r.status === 'failed') throw new Error(r.error);
  }
  return null;
}
/** Shows that it works, then what came out, or what went wrong. */
async function run(d, body, args, show) {
  const again = [...body.childNodes];
  body.replaceChildren(h('div', { class: 'pb-ai-wait', role: 'status' }, h('span', { class: 'loading loading-spinner', 'aria-hidden': 'true' }), h('div', {}, 'Die KI denkt nach.', h('small', {}, 'Je nach Modell dauert das ein paar Sekunden bis wenige Minuten.'))));
  try {
    const r = await answer(d, args);
    if (r) show(r);
  } catch (e) {
    body.replaceChildren(h('div', { role: 'alert', class: 'alert alert-error alert-soft' }, e.message), ...again);
  }
}

const target = (board) => {
  const columns = board.arrangement === 'free' ? [] : board.columns, areas = board.arrangement === 'columns' ? [] : board.areas;
  return h('select', { class: 'select w-full', id: 'ai-where' }, board.arrangement === 'columns' ? null : h('option', { value: '' }, 'frei auf die Tafel'),
    columns.length ? h('optgroup', { label: 'In eine Spalte' }, columns.map((c, i) => h('option', { value: `column ${c.id}`, selected: i === 0 }, c.title))) : null,
    areas.length ? h('optgroup', { label: 'In einen Bereich' }, areas.map((a) => h('option', { value: `area ${a.id}` }, a.title))) : null);
};

/** The proposals, to choose from and to change. */
function choose(d, body, board, proposals, { act, note }) {
  const fits = [], rows = proposals.map((p) => {
    const box = h('input', { type: 'checkbox', class: 'checkbox', checked: true, 'aria-label': 'Übernehmen', onchange: () => count() });
    // As high as its text: nothing is cut off on a phone.
    const fit = () => { title.style.height = 'auto'; title.style.height = `${title.scrollHeight + 2}px`; };
    const title = h('textarea', { class: 'textarea w-full', rows: 1, maxlength: 200, 'aria-label': 'Titel', oninput: fit, onkeydown: (e) => { if (e.key === 'Enter') e.preventDefault(); } }, p.title);
    fits.push(fit);
    return { p, box, title, el: h('div', { class: 'pb-ai-row' }, box, h('div', {}, title, p.body ? h('p', {}, p.body) : null, p.tags?.length ? h('small', {}, p.tags.join(', ')) : null)) };
  });
  const place = target(board), color = h('select', { class: 'select w-full', id: 'ai-color' }, Object.entries(COLORS).map(([v, t]) => h('option', { value: v }, t)));
  const left = () => rows.filter((r) => r.box.checked && r.title.value.trim());
  const make = h('button', { type: 'button', class: 'btn btn-primary', onclick: async () => {
    const [kind, id] = place.value.split(' ');
    const notes = left().map((r) => ({ title: r.title.value.trim(), body: r.p.body || '', tags: r.p.tags || [] }));
    await act('notes_create', { board: board.id, notes, color: color.value, ...(id ? { [kind]: id } : {}) }, notes.length === 1 ? 'Ein Zettel angelegt' : `${notes.length} Zettel angelegt`);
    d.close();
  } });
  const list = note ? h('button', { type: 'button', class: 'btn', onclick: async () => {
    const now = await api('note_get', { note: note.id });
    const items = left().map((r) => `- [ ] ${r.title.value.trim()}`).join('\n');
    await act('note_update', { note: note.id, body: `${now.body.trimEnd()}\n\n${items}`.trim(), expected_body: now.body }, 'Checkliste ergänzt');
    d.close();
  } }, icon('list-checks'), 'Als Checkliste in den Zettel') : null;
  const count = () => { const n = left().length; make.textContent = n === 1 ? 'Einen Zettel anlegen' : `${n} Zettel anlegen`; make.disabled = !n; if (list) list.disabled = !n; };
  count();
  body.replaceChildren(h('p', { class: 'pb-hint' }, 'Ein Vorschlag der KI. Sie kann sich irren: Nimm heraus, was nicht passt, und ändere, was anders heißen soll.'),
    h('div', { class: 'pb-ai-list' }, rows.map((r) => r.el)),
    h('div', { class: 'pb-two' }, h('div', { class: 'fieldset' }, h('label', { class: 'fieldset-legend', for: 'ai-where' }, 'Neue Zettel kommen'), place), h('div', { class: 'fieldset' }, h('label', { class: 'fieldset-legend', for: 'ai-color' }, 'Farbe'), color)),
    h('div', { class: 'pb-actions' }, list, h('span', { class: 'flex-1' }), make));
  fits.forEach((fit) => fit());
}

/** Splits a note into tasks. */
export function splitDialog(board, note, act) {
  const body = h('div', { class: 'pb-cards' }), d = dialog(`„${note.title}“ in Aufgaben zerlegen`, body);
  const go = h('button', { type: 'button', class: 'btn btn-primary', onclick: () => run(d, body, { kind: 'split', note: note.id }, (r) => choose(d, body, board, r.result.tasks, { act, note })) }, icon('sparkles'), 'Vorschlag holen');
  body.append(h('p', {}, 'Die KI liest Titel und Text des Zettels und schlägt Aufgaben vor. Du entscheidest, was daraus wird.'), where(board), h('div', { class: 'pb-actions' }, h('span', { class: 'flex-1' }), go));
  go.focus();
}

function textDialog(board, act) {
  const text = h('textarea', { class: 'textarea w-full', id: 'ai-text', rows: 10, maxlength: 40000, placeholder: 'Protokoll, Mail, Ideensammlung' });
  const body = h('div', { class: 'pb-cards' }), d = dialog('Aus einem Text Zettel machen', body);
  body.append(h('div', { class: 'fieldset' }, h('label', { class: 'fieldset-legend', for: 'ai-text' }, 'Text'), text), where(board),
    h('div', { class: 'pb-actions' }, h('span', { class: 'flex-1' }), h('button', { type: 'button', class: 'btn btn-primary', onclick: () => { if (!text.value.trim()) { text.focus(); return; } run(d, body, { kind: 'notes', board: board.id, text: text.value }, (r) => choose(d, body, board, r.result.notes, { act })); } }, icon('sparkles'), 'Vorschlag holen')));
  text.focus();
}

function summaryDialog(board, act, edit) {
  const body = h('div', { class: 'pb-cards' }), d = dialog(`„${board.title}“ zusammengefasst`, body);
  run(d, body, { kind: 'summary', board: board.id }, (r) => {
    const text = h('div', { class: 'pb-body' });
    // Made from Markdown and cleaned by the server, like the text of a note.
    text.innerHTML = r.html;
    text.querySelectorAll('a[href^="http"]').forEach((a) => { a.target = '_blank'; a.rel = 'noopener noreferrer'; });
    body.replaceChildren(text, h('p', { class: 'pb-hint' }, 'Von der KI geschrieben. Sie kann sich irren.'), h('div', { class: 'pb-actions' },
      h('button', { type: 'button', class: 'btn', onclick: async () => { await navigator.clipboard.writeText(r.result.text); toast('Kopiert'); } }, icon('copy'), 'Kopieren'), h('span', { class: 'flex-1' }),
      edit ? h('button', { type: 'button', class: 'btn btn-primary', onclick: async () => { const day = new Date().toLocaleDateString('de-DE'); await act('notes_create', { board: board.id, color: 'white', notes: [{ title: `Stand vom ${day}`, body: r.result.text }] }, 'Ein Zettel angelegt'); d.close(); } }, 'Als Zettel anlegen') : null));
  });
}

/** The way in from the menu of the board. */
export function aiDialog(board, { act, edit, admin }) {
  const manage = board.role === 'manage', on = canAsk(board);
  const row = (name, text, sub, go) => h('button', { type: 'button', class: 'pb-row pb-ai-go', onclick: () => { d.close(); go(); } }, icon(name), h('div', {}, text, h('small', {}, sub)), icon('chevron-right'));
  const d = dialog('KI', h('div', { class: 'pb-cards' },
    on ? h('div', {}, row('file-text', 'Board zusammenfassen', 'Worum es geht, was hängt und was als Nächstes kommt', () => summaryDialog(board, act, edit)),
      edit ? row('sticky-note', 'Aus einem Text Zettel machen', 'Zum Beispiel aus einem Protokoll oder einer Mail', () => textDialog(board, act)) : null,
      edit ? h('p', { class: 'pb-hint mt-4' }, 'Einen einzelnen Zettel zerlegst du über sein Menü in Aufgaben.') : null)
      : h('p', {}, !board.ai.host ? 'Auf diesem Server ist keine KI eingerichtet.' : 'Die KI kann Zettel in Aufgaben zerlegen, das Board zusammenfassen und aus einem Text Zettel machen. Für dieses Board ist sie ausgeschaltet.'),
    !board.ai.host && admin ? h('div', { class: 'pb-actions' }, h('a', { class: 'btn', href: '/einstellungen/ki' }, 'Einrichten')) : null,
    board.ai.host && manage ? h('label', { class: 'pb-row cursor-pointer' }, h('input', { type: 'checkbox', class: 'checkbox', checked: board.ai.on, onchange: async () => { await act('board_update', { board: board.id, ai: !board.ai.on }); d.close(); } }),
      h('div', {}, 'KI auf diesem Board erlauben', h('small', {}, `Wer fragt, schickt Inhalte dieses Boards an ${board.ai.host}: Titel, Texte, Kommentare und Namen. Bilder und Dateien nicht.`))) : on ? where(board) : null));
}

/** Settings for the whole server. */
export async function aiPage(page, card) {
  const now = await api('ai_get');
  const field = (id, label, hint, props) => h('div', { class: 'fieldset', 'data-for': id }, h('label', { class: 'fieldset-legend', for: `ai-${id}` }, label), h('input', { class: 'input w-full', id: `ai-${id}`, name: id, autocomplete: 'off', ...props }), h('p', { class: 'label' }, hint));
  const kind = h('select', { class: 'select w-full', id: 'ai-kind', name: 'kind', onchange: () => fit() }, [['off', 'Keiner'], ['anthropic', 'Claude (Anthropic)'], ['openai', 'Anderer Dienst, auch im eigenen Netz']].map(([v, t]) => h('option', { value: v, selected: v === (now.kind || 'off') }, t)));
  const url = field('url', 'Adresse', 'Mit /v1 am Ende, wie bei OpenAI, Ollama, LM Studio oder vLLM.', { type: 'url', value: now.kind === 'openai' ? now.url : '', placeholder: 'http://ollama:11434/v1' });
  const model = field('model', 'Modell', '', { value: now.model || '' });
  const key = field('key', 'API-Schlüssel', '', { type: 'password', placeholder: now.has_key ? 'ist hinterlegt' : '' });
  const fit = () => {
    const v = kind.value;
    url.hidden = v !== 'openai'; model.hidden = key.hidden = v === 'off';
    model.querySelector('.label').textContent = v === 'anthropic' ? 'Leer: claude-sonnet-5-6' : 'So, wie der Dienst es nennt, zum Beispiel qwen3.';
    key.querySelector('.label').textContent = `${v === 'anthropic' ? 'Aus der Claude Console.' : 'Bei einem Dienst im eigenen Netz meist leer.'} Er liegt verschlüsselt in der Datenbank.`;
  };
  fit();
  const result = h('p', { class: 'pb-hint', role: 'status' });
  const save = async (e) => {
    e.preventDefault();
    const v = Object.fromEntries(new FormData(e.target)), same = v.kind === now.kind;
    await api('ai_set', { kind: v.kind, ...(v.kind === 'openai' ? { url: v.url } : {}), ...(v.kind !== 'off' && v.model ? { model: v.model } : {}), ...(v.kind !== 'off' && (v.key || !same) ? { key: v.key } : {}) });
    toast('Gespeichert');
    await aiPage(page, card);
  };
  const probe = async () => {
    result.textContent = 'Die Probe läuft.';
    try { await answer({ open: true }, { kind: 'check' }); result.textContent = 'Die KI antwortet.'; } catch (e) { result.textContent = e.message; }
  };
  page(h('div', { class: 'pb-cards' }, card('Dienst', now.on ? h('button', { type: 'button', class: 'btn btn-sm', onclick: probe }, 'Probe') : null,
    h('form', { class: 'pb-cards p-5', onsubmit: save }, h('div', { class: 'fieldset' }, h('label', { class: 'fieldset-legend', for: 'ai-kind' }, 'Wer antwortet?'), kind), url, model, key, h('div', { class: 'pb-actions' }, result, h('span', { class: 'flex-1' }), h('button', { type: 'submit', class: 'btn btn-primary' }, 'Speichern')))),
  h('p', { class: 'pb-hint' }, 'Damit kann die KI Zettel in Aufgaben zerlegen, Boards zusammenfassen und aus einem Text Zettel machen. Sie schlägt nur vor und ändert nichts von selbst.'),
  h('p', { class: 'pb-hint' }, 'Inhalte verlassen den Server erst, wenn jemand fragt, und nur von Boards, auf denen die KI erlaubt ist. Das schaltet ein, wer das Board verwaltet. Im Verlauf des Boards steht jede Anfrage.')));
}
