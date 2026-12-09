# Create and run a workspace

This page is for whoever owns or runs a workspace. At its end, you have a workspace with the right name and language, you know who its members are and what role each has, and you know how to leave it or delete it.

A workspace holds spaces, and spaces hold pages. Its members see only the spaces they have access to ([spaces and their access](./spaces)). The first account gets a workspace at [first-run setup](../install/first-run): you may need no other.

## Create a workspace

1. At the top of the sidebar, click the name of the current workspace, then `new workspace`.
2. Type a name in `workspace name` and click `create workspace`. You land in the new workspace, which you own.

`new workspace` is missing when the server keeps workspace creation to instance admins (`CADOCS_WORKSPACE_CREATION=admins`, in [all variables](../configure/variables#content)). Ask an instance admin to create it, then to make you its `owner`.

The address of a workspace, `/w/<name>`, comes from its first name and never changes, even when you rename it.

## Name and language

1. In the sidebar, under `settings`, click `workspace`. The page is titled `<name> settings`.
2. Under `workspace`, change `name` or `language`, then click `save`.

The language tells search how to match words: in English, a search for `running` also finds `run`. Pick the language most pages are written in. An invitation mail is in that language when cadocs writes mail in it, else in English. Other mail follows each person's own language.

Members who are not admins see the language and `only workspace admins change these settings.`

## Members and their roles

Under `members`, the page lists every member, with their address. Below come `groups` ([use groups](./groups)) and `invitations` ([invite people](./invite)).

![The members of a workspace, its groups and its invitations](/screens/workspace-members-light.png){.light-only}
![The members of a workspace, its groups and its invitations](/screens/workspace-members-dark.png){.dark-only}

A workspace role is one of three:

- `member` reaches the spaces their access gives them, as a reader or a writer, and changes nothing of the workspace.
- `admin` also changes the settings, invites people, makes groups and spaces, and is `admin` of every space.
- `owner` is an `admin` who also manages the other owners, and alone deletes the workspace.

To change a role, pick it in the list beside the member. It applies at once, in their open tabs too. To remove a member, click `remove`, then `remove <name>`: they lose access to every space of the workspace, and leave its groups. Their pages and comments stay.

An admin changes members and admins. Only an owner changes an owner, or makes someone `owner`. Nobody changes their own role here: an owner who wants to step down makes another owner first, who then changes theirs.

A `disabled` badge marks an account the instance admin disabled. It cannot log in, and still counts as a member until you remove it.

## Restore a trashed space

When a space admin moves a space to the trash, it shows under `trashed spaces` on this page, for those who can restore it. Click the `restore` button beside it: the space comes back, with its pages and access as they were. A space stays in the trash as long as pages do, 30 days unless the server sets `CADOCS_TRASH_DAYS`, then it is deleted for good.

## Leave the workspace

Under `leave`, click `leave the workspace`, then `leave`. You lose access to its spaces until someone invites you again.

## Delete the workspace

Only an owner sees this part. It deletes every space, page and invitation of the workspace, for everyone, for good. Take a [backup](../operate/backup) first if anyone may want a page back.

1. Under `delete`, type the workspace's name, exactly, in `type the workspace name to confirm`.
2. Click `delete the workspace`.

## When it fails

- `this account is the last owner of a workspace`: a workspace always keeps one owner who can log in. Make another member `owner`, then leave, step down or remove the last one. Or delete the workspace.
- `delete the workspace` stays grey: the name you typed is not exactly the workspace's, capital letters included.
