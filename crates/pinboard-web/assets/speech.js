// Dictation with the speech recognition of the browser. The server only
// ever gets the finished text.
import { T, LANG, LOCALE } from './i18n.js';
import { h, toast } from './ui.js';

const Speech = window.SpeechRecognition || window.webkitSpeechRecognition;
/** Browsers without it, such as Firefox, still have the keyboard. */
export const canDictate = Boolean(Speech);
/** A long dictation ends by itself after so much silence. */
const SILENCE = 30000;

/** Whether this device can listen by itself: available, downloadable, … */
async function onDevice() {
  if (!Speech?.available || !('processLocally' in Speech.prototype)) return 'unavailable';
  const late = new Promise((r) => { setTimeout(() => r('unavailable'), 800); });
  return Promise.race([Speech.available({ langs: [LOCALE], processLocally: true }).catch(() => 'unavailable'), late]);
}

export const NOTHING = T`Ich habe nichts gehört. Drück auf das Mikrofon und versuch es noch einmal.`;
const WHY = {
  'not-allowed': T`Der Browser darf das Mikrofon hier nicht benutzen. Du kannst es neben der Adresse erlauben.`,
  'service-not-allowed': T`Dieser Browser lässt die Spracherkennung nicht zu.`,
  'audio-capture': T`Es ist kein Mikrofon da.`,
  'no-speech': NOTHING,
  network: T`Die Spracherkennung des Browsers ist gerade nicht erreichbar.`,
};
const ODD = T`Das Diktat hat nicht geklappt.`;

async function load(e) {
  e.target.disabled = true;
  e.target.textContent = T`Sprachpaket wird geladen`;
  const done = await Speech.install({ langs: [LOCALE], processLocally: true }).catch(() => false);
  toast(done ? T`Das Sprachpaket ist da. Diktate bleiben jetzt auf diesem Gerät.` : T`Das Sprachpaket ließ sich nicht laden.`, !done);
  e.target.remove();
}

/** Listens until the voice pauses, or with `long` until somebody stops it.
    `heard(text, final)` gets everything said so far, `ended(trouble)` comes
    once, `privacy` is the place for the line about where the voice goes.
    `stop` waits for the last words, `abort` does not call back any more. */
export function listen({ long = false, privacy, heard, ended }) {
  let live = true, ear = null, stopping = false, before = '', now = '', last = Date.now();
  const finish = (trouble = '') => { if (live) { live = false; ended(trouble); } };
  const join = (a, b) => [a, b.trim()].filter(Boolean).join(' ');

  function begin(local) {
    let trouble = '';
    const mine = ear = new Speech();
    mine.lang = LOCALE;
    mine.interimResults = true;
    mine.continuous = long;
    if (local) mine.processLocally = true;
    mine.onresult = (e) => {
      if (!live) return;
      const all = [...e.results];
      now = all.map((r) => r[0].transcript.trim()).join(' ');
      last = Date.now();
      heard(join(before, now), all.at(-1).isFinal);
    };
    mine.onerror = (e) => { if (!(long && e.error === 'no-speech')) trouble = WHY[e.error] || ODD; };
    mine.onend = () => {
      if (!live) return;
      before = join(before, now);
      now = '';
      // Browsers stop after a pause or a minute; a long dictation goes on.
      if (long && !stopping && !trouble && Date.now() - last < SILENCE) begin(local);
      else finish(trouble);
    };
    try { mine.start(); } catch { finish(ODD); }
  }

  if (!window.isSecureContext) setTimeout(() => finish(T`Diktieren geht nur, wenn die Adresse mit https:// beginnt.`));
  else {
    onDevice().then((state) => {
      if (!live) return;
      privacy.replaceChildren(...(state === 'available' ? [T`Die Spracherkennung läuft auf diesem Gerät.`] : [T`Dein Browser kann die Aufnahme zur Erkennung an seinen Hersteller schicken.`,
        state === 'downloadable' ? h('button', { type: 'button', class: 'btn btn-ghost btn-sm', onclick: load }, T`Sprachpaket für dieses Gerät laden`) : null].filter(Boolean)));
      if (stopping) finish(); else begin(state === 'available');
    });
  }
  return {
    stop() { stopping = true; ear?.stop(); },
    abort() { live = false; ear?.abort(); },
  };
}

// ---- spoken marks in a text
const GERMAN = [[/\s*\bKomma\b/gi, ','], [/\s*\bFragezeichen\b/gi, '?'], [/\s*\bAusrufezeichen\b/gi, '!'], [/\s*\bDoppelpunkt\b/gi, ':'],
  // „der Punkt“ and „Punkt 3“ are meant as words.
  [/(?<!\b(?:der|den|dem|des|ein|einen|einem|kein|keinen|dieser|diesen|diesem|jeder|jeden|jedem|am|im|zum|beim|nächste|nächsten|nächster|letzte|letzten|letzter|erste|ersten|erster|zweite|zweiten|zweiter|dritte|dritten|dritter|wichtige|wichtigen|wichtiger|wichtigste|wichtigsten))\s+Punkt\b(?!\s*\d)/gi, '.']];
const ENGLISH = [[/\s*\bcomma\b/gi, ','], [/\s*\bquestion mark\b/gi, '?'], [/\s*\bexclamation (?:mark|point)\b/gi, '!'], [/\s*\bcolon\b/gi, ':'],
  [/(?<!\b(?:a|the|this|that|to a|came to a))\s+full stop\b/gi, '.'],
  // „the period“ and „period 3“ are meant as words.
  [/(?<!\b(?:a|the|this|that|each|every|first|second|third|last|next|trial|time|grace))\s+period\b(?!\s*\d)/gi, '.']];
const MARKS = LANG === 'en' ? ENGLISH : GERMAN;
const BREAK = LANG === 'en' ? /\s*,?\s*\b(new line|new paragraph)\b[,.]?\s*/i : /\s*,?\s*\b(neue Zeile|neuer Absatz)\b[,.]?\s*/i;

/** Puts what was said into a text: spaces, spoken marks, new lines and
    capitals at the beginning of a sentence. A list goes on with its sign. */
export function weave(before, said, after = '') {
  let text = said.trim();
  for (const [word, mark] of MARKS) text = text.replace(word, mark);
  let out = before;
  text.split(BREAK).forEach((part, i) => {
    if (i % 2) {
      const sign = out.slice(out.lastIndexOf('\n') + 1).match(/^\s*[-*+] (?:\[[ xX]\] )?/)?.[0].replace(/\[[xX]\]/, '[ ]') || '';
      out = /absatz|paragraph/i.test(part) ? `${out.trimEnd()}\n\n` : `${out.trimEnd()}\n${sign}`;
    } else if (part) {
      const start = !out.trim() || /(?:[.!?]\s*|\n|^\s*[-*+] (?:\[[ xX]\] )?)$/.test(out.slice(out.lastIndexOf('\n') + 1) || '\n');
      const words = part.replace(/([.!?]\s+)(\p{Ll})/gu, (_, a, b) => a + b.toUpperCase());
      out += (out && !/\s$/.test(out) && !/^[,.!?:]/.test(words) ? ' ' : '') + (start ? words.charAt(0).toUpperCase() + words.slice(1) : words);
    }
  });
  return { text: out + (after && !/^[\s,.!?:]/.test(after) && !/\s$/.test(out) ? ' ' : '') + after, caret: out.length };
}
