# Signing in through Keycloak

If you like, people sign in through Keycloak, in addition to email address and password. Technically it is OpenID Connect, other services with this standard should work too. Keycloak 26.4 has been tested.

## In Keycloak

1. Create a client in the realm: type “OpenID Connect”, client ID `pinboard`, “Client authentication” on, only “Standard flow”.
2. As “Valid redirect URI” enter exactly `https://pinboard.example.org/oidc/callback`.
3. Copy the client secret under “Credentials”.
4. Optionally create roles, for example `pinboard` and `pinboard-admin`, and assign them to people. Roles of the realm and roles of this client both count.
5. Optionally take over groups: in the client under “Client scopes” open the entry `pinboard-dedicated`, “Add mapper”, “By configuration”, “Group Membership”. Enter `groups` as “Token Claim Name”.

## In Pinboard

In `.env`, then `docker compose up -d`:

```sh
PINBOARD_PUBLIC_URL=https://pinboard.example.org
PINBOARD_OIDC_ISSUER=https://id.example.org/realms/club
PINBOARD_OIDC_CLIENT_ID=pinboard
PINBOARD_OIDC_CLIENT_SECRET=…
PINBOARD_OIDC_ROLE=pinboard
PINBOARD_OIDC_ADMIN_ROLE=pinboard-admin
PINBOARD_OIDC_GROUPS=groups
```

| Variable | Meaning |
|---|---|
| `PINBOARD_OIDC_ISSUER` | Address of the realm, must begin with `https://`. Empty: Keycloak is off |
| `PINBOARD_OIDC_NAME` | Name on the button, default “Keycloak” |
| `PINBOARD_OIDC_ROLE` | Only whoever has this role may get in. **Empty: every person of the realm** |
| `PINBOARD_OIDC_ADMIN_ROLE` | Whoever has this role belongs to the administration |
| `PINBOARD_OIDC_GROUPS` | Name of the claim with the groups, default `groups` |

## Behaviour

- The first account is always created during set-up in the browser, with a password. So there is a way in if Keycloak fails.
- The first sign-in through Keycloak creates an account. If the email address already exists, both are joined, but only if it is confirmed in Keycloak.
- The administrator role is checked at every sign-in. Accounts with their own password don't lose administration through this.
- A session lasts 12 hours. So a block in Keycloak takes effect after that time at the latest. “Block account” in Pinboard takes effect at once and also makes the tokens of the account invalid.
- Signing out only ends the session in Pinboard, not the one in Keycloak.
- Groups from Keycloak appear in Pinboard as soon as the first member signs in. After that boards can be shared with them. Subgroups are named like their path, for example `Team/External`.
- Membership is checked at every sign-in. Whoever drops out of a group in Keycloak loses access at the next sign-in, after 12 hours at the latest. Until then tokens of the account keep the old groups.
- Groups from Keycloak and groups created here exist side by side. The administration can add somebody to a group from Keycloak, for example a service.
- Command line, MCP and scripts still use tokens from Pinboard.
- The certificate of Keycloak must come from a publicly trusted authority, such as Let's Encrypt. A certificate authority of your own is not supported yet.
