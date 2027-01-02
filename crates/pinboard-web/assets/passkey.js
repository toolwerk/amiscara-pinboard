import { T } from './i18n.js';
// Passkeys: the browser and the device do the work, here the bytes only
// change their form.
const text = (buffer) => btoa(String.fromCharCode(...new Uint8Array(buffer))).replaceAll('+', '-').replaceAll('/', '_').replaceAll('=', '');
const bytes = (s) => Uint8Array.from(atob(s.replaceAll('-', '+').replaceAll('_', '/')), (c) => c.charCodeAt(0));

export const knowsPasskeys = () => Boolean(window.PublicKeyCredential && window.isSecureContext);

async function post(path, body = {}) {
  let r;
  try {
    r = await fetch(`/api/passkey/${path}`, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body) });
  } catch {
    throw new Error(T`Der Server antwortet nicht. Bitte versuch es noch einmal.`);
  }
  const out = await r.json();
  if (!r.ok) throw new Error(out.error.message);
  return out;
}

/** The person closed the window of the device, or it took too long. */
const stopped = (e) => e.name === 'NotAllowedError' || e.name === 'AbortError';

/** False: the person has changed their mind. */
export async function signIn() {
  const ask = await post('login/start');
  let made;
  try {
    made = await navigator.credentials.get({ publicKey: { challenge: bytes(ask.challenge), rpId: ask.rp_id, userVerification: 'required', timeout: 240000 } });
  } catch (e) {
    if (stopped(e)) return false;
    throw new Error(T`Dieses Gerät kann hier keinen Passkey benutzen.`);
  }
  const a = made.response;
  await post('login', { id: made.id, client_data: text(a.clientDataJSON), authenticator_data: text(a.authenticatorData), signature: text(a.signature) });
  return true;
}

export async function newPasskey(name, password) {
  const ask = await post('create/start', { password });
  let made;
  try {
    made = await navigator.credentials.create({ publicKey: {
      challenge: bytes(ask.challenge), rp: ask.rp, user: { ...ask.user, id: bytes(ask.user.id) },
      pubKeyCredParams: ask.algorithms.map((alg) => ({ type: 'public-key', alg })),
      excludeCredentials: ask.known.map((id) => ({ type: 'public-key', id: bytes(id) })),
      authenticatorSelection: { residentKey: 'required', requireResidentKey: true, userVerification: 'required' }, attestation: 'none', timeout: 240000,
    } });
  } catch (e) {
    if (stopped(e)) return false;
    throw new Error(e.name === 'InvalidStateError' ? T`Auf diesem Gerät gibt es schon einen Passkey für dein Konto.` : T`Dieses Gerät kann hier keinen Passkey anlegen.`);
  }
  const a = made.response, key = a.getPublicKey?.();
  if (!key) throw new Error(T`Dieser Browser ist zu alt für Passkeys.`);
  await post('create', { id: made.id, name, client_data: text(a.clientDataJSON), authenticator_data: text(a.getAuthenticatorData()), public_key: text(key), algorithm: a.getPublicKeyAlgorithm() });
  return true;
}
