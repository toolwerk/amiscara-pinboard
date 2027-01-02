# Signing in with a passkey

![Sign-in page with the button for passkeys](bilder/anmelden.png)

A passkey replaces the password when signing in. You confirm with your finger, face or the code of your device. There is nothing to type and nothing a fake page could catch.

## Setting it up

![My access with one passkey](bilder/zugang.png)

1. Settings, “My access”, “Create passkey”.
2. Give it a name and enter your password once more. So nobody can secretly create one of their own in an open browser.
3. Confirm on the device.

From then on “Sign in with a passkey” is ready on the sign-in page. You don't need your email address for it.

Whether the passkey is also on your other devices depends on where you keep your passwords: iCloud Keychain, Google Password Manager and 1Password, for example, sync it. Otherwise create one per device, up to 20 per account.

## Good to know

- The **password stays valid**. It is the way in if a device is missing.
- **Lost a device:** delete the passkey under “My access”. It stops working immediately. On the device itself you remove it in its passwords.
- The password can be protected with a [second factor](zweiter-faktor.md). With a passkey you are not asked for it, it is already both.
- If the administration **resets your password**, all your passkeys disappear and you create them again. If you change your password yourself, they stay.
- Whoever signs in through [Keycloak](keycloak.md) and has no password here sets up passkeys there.

## What it needs

- The page runs with **HTTPS** under a name, and `PINBOARD_PUBLIC_URL` is exactly this address. It doesn't work with an IP address, browsers don't allow that.
- A passkey belongs to this address. **If the name of the server changes**, the old ones are no longer valid and must be created again. You still get in with the password.
- To try it out, `http://localhost` works too as long as no public address is set.

If the button is missing, one of these conditions isn't met. “My access” then says which.

## Command line

```sh
pinboard passkey list
pinboard passkey delete <id>
```

Creating only works in the browser, because only there can the device be asked.
