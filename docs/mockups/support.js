// Minimal viewer for the mockups (*.dc.html): fills the {{placeholders}},
// handles sc-if, sc-for, dc-import and the click and drag handlers.
// Only for looking at the drafts; the app does not use it.
'use strict';
class DCLogic {
  constructor(props) { this.props = props; this.state = {}; }
  setState(change) { Object.assign(this.state, typeof change === 'function' ? change(this.state) : change); this.redraw?.(); }
  forceUpdate() { this.redraw?.(); }
}
const pick = (path, vars) => {
  const p = path.trim();
  if (p === 'true' || p === 'false') return p === 'true';
  return p.split('.').reduce((o, k) => o?.[k], vars);
};
const whole = /^\s*\{\{([^}]*)\}\}\s*$/;
const fill = (text, vars) => text.replace(/\{\{([^}]*)\}\}/g, (_, p) => pick(p, vars) ?? '');

async function draw(node, vars, into) {
  if (node.nodeType === 3) { into.append(fill(node.data, vars)); return; }
  if (node.nodeType !== 1) return;
  const tag = node.localName, get = (name) => { const m = whole.exec(node.getAttribute(name) || ''); return m ? pick(m[1], vars) : node.getAttribute(name); };
  const inside = async (v, to) => { for (const c of node.childNodes) await draw(c, v, to); };
  if (tag === 'helmet') return;
  if (tag === 'sc-if') { if (get('value')) await inside(vars, into); return; }
  if (tag === 'sc-for') { for (const x of get('list') || []) await inside({ ...vars, [node.getAttribute('as')]: x }, into); return; }
  if (tag === 'dc-import') {
    const doc = new DOMParser().parseFromString(await (await fetch(`${node.getAttribute('name')}.dc.html`)).text(), 'text/html');
    const box = document.createElement('div');
    into.append(box);
    await mount(doc, { dark: get('dark') }, box);
    return;
  }
  const el = node.cloneNode(false);
  for (const a of [...node.attributes]) {
    const m = whole.exec(a.value), v = m ? pick(m[1], vars) : fill(a.value, vars);
    if (/^on/.test(a.name)) { el.removeAttribute(a.name); if (typeof v === 'function') el[a.name] = v; } else if (v === false || v == null) el.removeAttribute(a.name);
    else el.setAttribute(a.name, v === true ? '' : v);
  }
  into.append(el);
  await inside(vars, el);
}

async function mount(doc, props, box) {
  const script = doc.querySelector('script[data-dc-script]')?.textContent || 'class Component extends DCLogic {}';
  const logic = new (new Function('DCLogic', `${script}; return Component;`)(DCLogic))(props);
  const template = doc.querySelector('x-dc');
  logic.redraw = async () => {
    const next = document.createElement('div');
    await draw({ nodeType: 1, localName: 'sc-if', getAttribute: () => '{{true}}', childNodes: template.childNodes }, logic.renderVals?.() || {}, next);
    box.replaceChildren(...next.childNodes);
  };
  await logic.redraw();
}

addEventListener('DOMContentLoaded', async () => {
  const source = new DOMParser().parseFromString(await (await fetch(location.href)).text(), 'text/html');
  document.head.append(...source.querySelectorAll('helmet > *'));
  const box = document.createElement('div');
  document.body.replaceChildren(box);
  await mount(source, {}, box);
  document.body.dataset.ready = '1';
});
