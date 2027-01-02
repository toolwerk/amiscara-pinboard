// Set-up and sign-in: one form each, sent as JSON.
import { T } from './i18n.js';
import { knowsPasskeys, signIn } from './passkey.js';
import { codeField, offerView, codesView } from './second.js';

const form = document.getElementById('access');
const error = document.getElementById('error');
// Why the outside sign-in service did not work out.
const reasons = {
  abgebrochen: T`Die Anmeldung wurde abgebrochen oder hat zu lange gedauert. Bitte versuch es noch einmal.`,
  rolle: T`Dein Konto hat keine Berechtigung für dieses Pinboard. Bitte wende dich an die Verwaltung.`,
  adresse: T`Für deine E-Mail-Adresse gibt es hier schon ein Konto. Bestätige die Adresse im Anmeldedienst, dann werden beide verbunden.`,
  gesperrt: T`Dieses Konto ist gesperrt.`,
  dienst: T`Der Anmeldedienst antwortet nicht richtig. Der Grund steht im Protokoll des Servers.`,
};
const reason = reasons[new URLSearchParams(location.search).get('fehler')];
if (reason) { error.textContent = reason; error.hidden = false; }

const show = (text) => { error.textContent = text; error.hidden = false; };
const passkey = document.getElementById('passkey');
if (passkey && knowsPasskeys()) {
  passkey.hidden = false;
  passkey.addEventListener('click', async () => {
    error.hidden = true;
    passkey.disabled = true;
    try { if (await signIn()) { location.href = '/'; return; } } catch (e) { show(e.message); }
    passkey.disabled = false;
  });
}

/** After the right password: the code, or first the set-up of the app. */
function second({ second: what, offer }) {
  const fields = form.querySelector('.pb-form');
  for (const f of fields.querySelectorAll('.fieldset')) f.hidden = true;
  form.querySelectorAll('.form-foot ~ *').forEach((e) => e.remove());
  form.querySelector('h1').textContent = what === 'code' ? T`Zweiter Faktor` : T`Zweiten Faktor einrichten`;
  fields.append(what === 'code' ? codeField(T`Die sechs Ziffern aus deiner Authenticator-App oder ein Notfallcode`) : offerView(offer));
  document.getElementById('code').focus();
}

form.addEventListener('submit', async (e) => {
  e.preventDefault();
  const button = form.querySelector('button[type=submit]');
  button.disabled = true;
  error.hidden = true;
  try {
    const r = await fetch(form.dataset.target, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(Object.fromEntries(new FormData(form))),
    });
    const answer = await r.json();
    if (r.ok && answer.second) {
      // Again only when the time for the first try was over.
      if (!document.getElementById('code')) second(answer);
      button.disabled = false;
      return;
    }
    if (r.ok && answer.codes?.length) {
      form.querySelector('h1').textContent = T`Notfallcodes`;
      form.querySelector('.form-foot').remove();
      form.querySelector('.pb-form').replaceChildren(codesView(answer.codes, T`Zum Pinboard`, () => { location.href = '/'; }));
      return;
    }
    if (r.ok) { location.href = '/'; return; }
    error.textContent = answer.error.message;
  } catch {
    error.textContent = T`Der Server antwortet nicht. Bitte versuch es noch einmal.`;
  }
  error.hidden = false;
  button.disabled = false;
  const code = document.getElementById('code');
  if (code) { code.value = ''; code.focus(); }
});
