// The rules of a board: a list, and one form for a new or a changed one.
import { T } from './i18n.js';
import { h, icon, api, toast, dialog, COLORS } from './ui.js';
import { swatches } from './board.js';
import { helperPicker } from './talk.js';

const WHEN = [['column', T`in eine Spalte kommt`], ['created', T`neu auf dem Board ist`], ['done', T`erledigt wird`], ['tag', T`ein Schlagwort bekommt`], ['overdue', T`überfällig ist`], ['soon', T`bald fällig ist`], ['resting', T`in einer Spalte liegen bleibt`]];
/** The time sets these off; the word stands before the number of days. */
const WAITS = { overdue: T`Seit so vielen Tagen`, soon: T`In so vielen Tagen, 0 am Tag selbst`, resting: T`Seit so vielen Tagen` };
const words = (text) => text.split(',').map((t) => t.trim()).filter(Boolean);
const field = (label, id, control, hint) => h('div', { class: 'fieldset' }, h('label', { class: 'fieldset-legend', for: id }, label), control, hint ? h('p', { class: 'pb-hint' }, hint) : null);

/** `again` draws the board anew. */
export async function rulesDialog(board, edit, again) {
  const body = h('div', {}), d = dialog(T`Regeln für „${board.title}“`, body);
  const act = async (op, args, text) => {
    try { await api(op, args); if (text) toast(text, false, { text: T`Rückgängig`, run: async () => { await api('undo', { board: board.id }); await again(); if (d.open) await list(); } }); } finally { await again(); }
  };

  async function list() {
    const { rules } = await api('rule_list', { board: board.id });
    body.replaceChildren(
      rules.length ? h('div', {}, rules.map((r) => h('div', { class: `pb-row pb-rule${r.enabled ? '' : ' is-off'}` },
        h('input', { type: 'checkbox', class: 'checkbox checkbox-sm', checked: r.enabled, disabled: !edit, 'aria-label': T`Regel gilt: ${r.when_text}`, onchange: async (e) => { await act('rule_update', { id: r.id, enabled: e.target.checked }).catch((x) => toast(x.message, true)); await list(); } }),
        h('div', {}, r.when_text, h('small', {}, icon('arrow-right', 'size-3.5'), r.then_text), r.problem ? h('small', { class: 'text-error' }, r.problem) : null),
        edit ? [h('button', { type: 'button', class: 'btn btn-ghost btn-square btn-sm', 'aria-label': T`Regel ändern: ${r.when_text}`, title: T`Ändern`, onclick: () => form(r) }, icon('pencil')),
          h('button', { type: 'button', class: 'btn btn-ghost btn-square btn-sm', 'aria-label': T`Regel löschen: ${r.when_text}`, title: T`Löschen`, onclick: async () => { await act('rule_delete', { id: r.id }, T`Regel gelöscht`); await list(); } }, icon('trash-2'))] : null)))
        : h('p', { class: 'pb-hint' }, T`Noch keine Regeln. Ein Beispiel: Wenn ein Zettel in „In Arbeit“ kommt, wird zuständig, wer ihn dorthin schiebt.`),
      h('div', { class: 'pb-actions mt-4' }, rules.length ? h('p', { class: 'pb-hint flex-1' }, T`Gelten für alle, egal ob im Browser, per Command Line oder durch eine KI. Regeln nach Zeit laufen von selbst.`) : h('span', { class: 'flex-1' }),
        edit ? h('button', { type: 'button', class: 'btn btn-primary', onclick: () => form(null) }, icon('plus'), T`Regel anlegen`) : null));
  }

  function form(r) {
    const then = r?.then || {}, columns = board.arrangement === 'free' ? [] : board.columns;
    const option = (value, text, now) => h('option', { value, selected: value === (now ?? '') }, text);
    const when = h('select', { class: 'select w-full', id: 'rule-when', onchange: () => show() }, WHEN.filter(([v]) => (v !== 'column' && v !== 'resting') || columns.length).map(([v, t]) => option(v, t, r?.when)));
    const at = h('select', { class: 'select w-full', id: 'rule-column', onchange: () => show() }, columns.map((c) => option(c.id, c.title, r?.column?.id)));
    const tag = h('input', { class: 'input w-full', id: 'rule-tag', maxlength: 40, value: r?.tag || '', list: 'rule-tags' });
    const atField = field(T`Spalte`, 'rule-column', at), tagField = field(T`Schlagwort`, 'rule-tag', tag);
    const days = h('input', { type: 'number', class: 'input w-24', id: 'rule-days', min: 1, max: 365, value: r?.days ?? 3 }), daysField = field(T`Tage`, 'rule-days', days);
    const who = h('select', { class: 'select w-full', id: 'rule-who', onchange: () => show() }, option('', T`Nicht ändern`, then.assign), option('actor', T`Wer es tut`, then.assign), option('none', T`Niemand`, then.assign),
      board.members.map((m) => option(m.id, m.name, then.assign)), then.assign && !['actor', 'none'].includes(then.assign) && !board.members.some((m) => m.id === then.assign) ? option(then.assign, T`${r.account.name} (kein Zugriff)`, then.assign) : null);
    const due = h('input', { type: 'number', class: 'input w-24', id: 'rule-due', min: 0, max: 3650, value: then.due_in ?? '', oninput: () => show() });
    const over = h('input', { type: 'checkbox', class: 'checkbox checkbox-sm', checked: Boolean(then.overwrite) });
    const overField = h('label', { class: 'flex gap-3' }, over, h('span', {}, T`Auch ersetzen, was schon da ist`, h('small', { class: 'pb-hint block' }, T`Sonst bleibt, wer schon zuständig ist, und ein Datum, das schon dransteht.`)));
    const to = h('select', { class: 'select w-full', id: 'rule-to' }, option('', T`Nicht verschieben`, then.column), columns.map((c) => option(c.id, c.title, then.column)));
    const toField = field(T`In die Spalte`, 'rule-to', to);
    const add = h('input', { class: 'input w-full', id: 'rule-add', value: (then.add_tags || []).join(', '), list: 'rule-tags' });
    const gone = h('input', { class: 'input w-full', id: 'rule-gone', value: (then.remove_tags || []).join(', '), list: 'rule-tags' });
    const everyone = [{ id: 'actor', name: T`Wer es tut` }, ...board.members];
    let helpers = (then.add_helpers || []).map((id) => everyone.find((p) => p.id === id) || r.helpers.find((p) => p.id === id));
    const help = h('div');
    const paintHelp = () => help.replaceChildren(helperPicker(helpers, everyone.filter((p) => p.id !== 'actor' || !WAITS[when.value]), (ids) => { helpers = ids.map((id) => helpers.find((p) => p.id === id) || everyone.find((p) => p.id === id)); paintHelp(); }));
    let color = then.color || null;
    const colors = h('div', { class: 'pb-rule-colors' });
    const paint = () => colors.replaceChildren(swatches(color, (c) => { color = c === color ? null : c; paint(); }), h('span', { class: 'pb-hint' }, color ? COLORS[color] : T`Nicht ändern`));
    const show = () => {
      const waits = WAITS[when.value], actor = who.querySelector('[value=actor]');
      atField.hidden = !['column', 'resting'].includes(when.value); tagField.hidden = when.value !== 'tag';
      at.required = !atField.hidden; tag.required = !tagField.hidden;
      daysField.hidden = !waits; days.required = Boolean(waits); days.min = when.value === 'soon' ? 0 : 1;
      if (waits) { daysField.querySelector('label').textContent = waits; helpers = helpers.filter((p) => p.id !== 'actor'); if (who.value === 'actor') who.value = ''; }
      // Nobody does anything when the time sets a rule off.
      actor.disabled = Boolean(waits);
      paintHelp();
      // What is done stays in its column.
      toField.hidden = !columns.length || (when.value === 'done' && board.columns.some((c) => c.marks_done));
      overField.hidden = (!who.value || who.value === 'none') && due.value === '';
    };
    const wrong = h('p', { class: 'text-error', role: 'alert', hidden: true });
    body.replaceChildren(h('form', { class: 'pb-cards', onsubmit: async (e) => {
      e.preventDefault();
      const rule = { when: when.value, ...(atField.hidden ? {} : { column: at.value }), ...(tagField.hidden ? {} : { tag: tag.value }), ...(daysField.hidden ? {} : { days: Number(days.value) }),
        then: { ...(who.value ? { assign: who.value } : {}), ...(color ? { color } : {}), add_helpers: helpers.map((p) => p.id), add_tags: words(add.value), remove_tags: words(gone.value), ...(due.value === '' ? {} : { due_in: Number(due.value) }), ...(to.value && !toField.hidden ? { column: to.value } : {}), overwrite: over.checked && !overField.hidden } };
      try { await act(r ? 'rule_update' : 'rule_create', r ? { id: r.id, rule } : { board: board.id, rule }); } catch (x) { wrong.textContent = x.message; wrong.hidden = false; return; }
      await list();
    } },
    h('div', { class: 'pb-rule-part' }, h('h3', {}, T`Wenn ein Zettel …`), h('div', { class: 'fieldset' }, h('label', { class: 'sr-only', for: 'rule-when' }, T`Wenn ein Zettel`), when), atField, tagField, daysField),
    h('div', { class: 'pb-rule-part' }, h('h3', {}, T`Dann …`), h('div', { class: 'pb-rule-grid' }, field(T`Zuständig`, 'rule-who', who), field(T`Fällig in Tagen`, 'rule-due', due), h('div', { class: 'fieldset' }, h('span', { class: 'fieldset-legend' }, T`Hilft mit`), help), toField,
      h('div', { class: 'fieldset' }, h('span', { class: 'fieldset-legend' }, T`Farbe`), colors), field(T`Schlagworte dazu`, 'rule-add', add), field(T`Schlagworte weg`, 'rule-gone', gone)), overField),
    h('datalist', { id: 'rule-tags' }, [...new Set(board.notes.flatMap((n) => n.tags))].map((t) => h('option', { value: t }))), wrong,
    h('div', { class: 'pb-actions' }, h('button', { type: 'button', class: 'btn btn-ghost', onclick: list }, T`Abbrechen`), h('span', { class: 'flex-1' }), h('button', { type: 'submit', class: 'btn btn-primary' }, r ? T`Speichern` : T`Regel anlegen`))));
    paint(); show(); when.focus();
  }
  await list();
}
