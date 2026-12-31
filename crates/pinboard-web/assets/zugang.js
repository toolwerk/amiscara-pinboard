// Set-up and sign-in: one form each, sent as JSON.
'use strict';
const form = document.getElementById('access');
const error = document.getElementById('error');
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
