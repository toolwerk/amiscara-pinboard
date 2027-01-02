# Second factor

![Setting it up with a QR code and a field for the first code](bilder/zweiter-faktor.png)

With a second factor, signing in asks for a code from an app after the password. A password that was guessed or stolen elsewhere is then no longer enough.

A [passkey](passkey.md) is even safer and more convenient, since no fake page can catch it. Both together work: the passkey for every day, password with code as the way back.

## Setting it up

1. Settings, “My access”, “Second factor”, “Set up”, and enter your password once more.
2. Scan the image with an authenticator app. It can also be a password manager, the usual standard (TOTP) applies. Without a camera you enter the key by hand.
3. Type in the code the app shows. Only then is the second factor on.
4. Save the **ten recovery codes**, best not on the same phone.

![Ten recovery codes](bilder/notfallcodes.png)

## Signing in

After email address and password the page asks for the code. Each code is valid for about a minute and only once. After five wrong ones there is a pause of a quarter of an hour.

You are not asked when signing in with a passkey or through [Keycloak](keycloak.md), nor for tokens for command line, MCP and API. Whoever is already signed in stays signed in.

## Phone gone

- A **recovery code** instead of the code gets you in. Each one works once. “My access” shows how many are left, and you make new ones there.
- If those are gone too, the **administration** can “Reset second factor” under People. If it resets your password, the second factor is off as well. It should make sure first that the request really comes from you.
- If nobody from the administration gets in any more, [`reset-password`](einrichten.md#forgotten-password) helps on the server.

You can switch it off under “My access” with password and code.

## Requiring it for everybody

Whoever runs the server makes the second factor mandatory with a variable:

```sh
PINBOARD_REQUIRE_SECOND_FACTOR=true
```

After the restart every person who signs in with a password sets it up the next time they sign in. Whoever only had a password so far is signed out once for this. It can no longer be switched off then.

## Good to know

- The clock of the server must be right. If it is off by more than half a minute, no code fits.
- The key is stored encrypted in the database. If you restore a [backup](sicherung-und-export.md) without the matching `pinboard.key`, only recovery codes or the administration help.

## Command line

```sh
pinboard second-factor status
pinboard second-factor reset "Berta Example"   # only for the administration
```

Setting it up only works in the browser.
