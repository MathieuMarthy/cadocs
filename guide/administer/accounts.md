# Manage accounts

This page is for instance admins. At its end, you know how to make another instance admin, shut an account out, give someone a way back in, and delete an account.

The instance admin runs the accounts of the whole server, and nothing inside the workspaces. You see no workspace, space or page you are not a member of, and the admin screen lists none. To help with a workspace, ask one of its admins for an invitation.

## Open the admin screen

In the sidebar, under `settings`, click `admin`. Only instance admins have it.

Under `users`, every account of the server shows, oldest first, with its name and address. `(you)` marks yours, an `admin` badge each instance admin, a `disabled` badge each disabled account. Past 50 accounts, click `load more`.

Each line has a `more actions for <name>` button, with the actions below. On your own line it has only `new reset link`.

## Make another instance admin

Click `make admin`. The account gets the `admin` badge and the `admin` screen. Make a second one early: if the only instance admin loses their password, only the server's `cadocs reset-password` command lets them back in ([troubleshooting](../operate/troubleshooting#login-says-wrong-email-or-password)).

`remove admin` takes the role back. You cannot remove your own: another instance admin does it.

## Shut an account out

Click `disable`. The person is logged out of every device at once and cannot log in again, by password, passkey or provider. Their reset link stops working. Their account stays a member of its workspaces, with a `disabled` badge in their members list, and everything they wrote stays.

`enable` lets them log in again. They log in anew: their sessions and their reset link do not come back.

## Give someone a way back in

When someone forgot their password and the server sends no mail, or they cannot reach their mail:

1. Click `new reset link`. A `one-time link` shows below their line.
2. Click the `copy` button beside it and send it to the person yourself, by a channel you trust: whoever opens it sets the password of that account.

The link works once, for one hour. A new link replaces the last one. Setting a new password also removes the account's passkeys. A disabled account gets no link: enable it first.

## Delete an account

1. Click `delete`. `delete <name> for good?` shows below their line.
2. Click `delete`.

The account goes, with its memberships, grants, sessions, passkeys and the invitations it sent. Its pages, comments and files stay in their workspaces, with no author. Public links it made stop working. To delete your own account, use `delete` in your account, which asks for your password.

## Installed plugins

Under `plugins`, the admin screen lists each plugin the server serves, with its id, version and family: `user` for those each person turns on in their account, `content` for those a workspace admin offers ([offer content plugins](./plugins)). `built-in` marks those that come with cadocs. Below each plugin, every version installed shows, `built-in` for those that come with cadocs. Once whoever runs the server turns uploads on, you install and remove versions here ([install plugins from the admin screen](./install-plugins)). Until then, the screen says `this screen installs no plugin: the operator turns that on with CADOCS_PLUGIN_UPLOAD=true.`, and installing one is a task for whoever runs the server ([install plugins](../configure/plugins)).

## Who can create workspaces

By default any account creates workspaces. The server can keep that to instance admins, with `CADOCS_WORKSPACE_CREATION=admins` ([all variables](../configure/variables#content)): you then create each workspace, and make its first owner from inside it ([members and their roles](./workspace#members-and-their-roles)), after inviting them.

## When it fails

- `this account is the last owner of a workspace` when deleting: a workspace must keep an owner. The person makes another member `owner` of each workspace they own, or deletes it, then you delete the account. A disabled account cannot: enable it for that time.
- `this account is disabled` when asking for a reset link: enable the account first.
