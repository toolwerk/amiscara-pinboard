// Set-up and sign-in: one form each, sent as JSON.
import { knowsPasskeys, signIn } from './passkey.js';

const form = document.getElementById('access');
const error = document.getElementById('error');
// Why the outside sign-in service did not work out.
const reasons = {
  abgebrochen: 'Die Anmeldung wurde abgebrochen oder hat zu lange gedauert. Bitte versuch es noch einmal.',
  rolle: 'Dein Konto hat keine Berechtigung für dieses Pinboard. Bitte wende dich an die Verwaltung.',
  adresse: 'Für deine E-Mail-Adresse gibt es hier schon ein Konto. Bestätige die Adresse im Anmeldedienst, dann werden beide verbunden.',
  gesperrt: 'Dieses Konto ist gesperrt.',
  dienst: 'Der Anmeldedienst antwortet nicht richtig. Der Grund steht im Protokoll des Servers.',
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
    if (r.ok) { location.href = '/'; return; }
    error.textContent = (await r.json()).error.message;
  } catch {
    error.textContent = 'Der Server antwortet nicht. Bitte versuch es noch einmal.';
  }
  error.hidden = false;
  button.disabled = false;
});
