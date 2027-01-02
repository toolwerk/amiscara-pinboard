# People, groups, services

Only members of the administration see these pages. The first account always belongs to it. Even so, the administration doesn't see other people's boards.

## People

![List of people](bilder/personen.png)

- **Create** with name, email address and first password. Every person gets an overview of their own.
- **Reset password**, change name and address, make an administrator: in the menu of the person.
- **Reset second factor** if phone and recovery codes of a person are gone, see [Second factor](zweiter-faktor.md#phone-gone).
- **Blocking** works at once, for tokens too. Boards and notes stay, and the block can be lifted. Accounts are not deleted, so that the history stays right.

Instead of a password people can also sign in [with a passkey](passkey.md) or [through Keycloak](keycloak.md). Resetting a password deletes the passkeys and the second factor of the person.

## Groups

![Two groups with their members](bilder/gruppen.png)

You share a board with a group just as with a person. Whoever joins the group sees all its boards, whoever leaves loses them. In comments `@group` calls all members. Groups from Keycloak appear by themselves.

## Services

![A service with its token](bilder/dienste.png)

An AI or a script gets an account of its own. So the history shows who it was, and the service only sees the boards shared with it. More under [MCP and API](mcp-und-api.md).

## My access

![Your own account and your own tokens](bilder/zugang.png)

Every person has this page. It shows which account you are signed in with and which groups you are in. Here you change your password and create [passkeys](passkey.md), a [second factor](zweiter-faktor.md) and tokens. A token works with your account and your permissions. It is shown only once and can be revoked at any time.

## Command line

```sh
echo 'first-password' | pinboard account person "Berta Example" berta@example.org
pinboard account list
pinboard account disable "Berta Example"
pinboard group add "Building team"
pinboard group join "Building team" "Berta Example"
pinboard member set "Garden shed" "Building team" edit --group
pinboard account service AI
pinboard token create "Evening routine" --account AI
```
