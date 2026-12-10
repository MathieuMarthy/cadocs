# Set up spaces and their access

This page is for workspace admins, and for anyone made `admin` of a space. At its end, each space has the people it should, each with the right to read, comment or write.

A space is a tree of pages with one list of who reaches it. Split the workspace into spaces where access differs, such as `Handbook` for everyone and `Board` for a few. Within a space, every page has the same access.

## Create a space

You need the `admin` or `owner` role in the workspace.

1. In the sidebar, click the `new space` button, the `+` beside `spaces`.
2. Type a name in `space name` and press `Enter`.

The space shows in the sidebar. Nobody but the workspace admins reaches it yet: give it a default role or grants, as below.

## Open the settings of a space

In the sidebar, point at the space's name: its buttons show at the end of the line. Click `more actions for <space>`, then `settings`. The page is titled `<space> settings`. Every reader of the space can open it to see who has access. Only its admins change anything, and the others read `only space admins change these settings.`

## Choose the default role

Under `space`, the `default role` is what every member of the workspace gets in this space when they have no grant:

- `none: grants only`: only those you name below reach the space. A new space starts this way.
- `viewer`, `commenter` or `editor`: every member reaches it, with that role, unless a grant says otherwise.

Pick one, change `name` or `description` if you wish, and click `save`.

## Give access to people and groups

Under `access`, the page lists the workspace's groups, then its members.

![The access of a space: the group Writers is editor, Grace is editor through it, Linus has the default role](/screens/space-access-light.png){.light-only}
![The access of a space: the group Writers is editor, Grace is editor through it, Linus has the default role](/screens/space-access-dark.png){.dark-only}

- Beside a member, pick a role: `viewer`, `commenter`, `editor` or `admin`. The first choice, `default: <role>`, removes their grant, and they go back to the default role.
- Beside a group, pick the role its members get, or `no grant`. Groups are made in the workspace settings ([use groups](./groups)).

Each change applies at once and shows `access changed`, in the open tabs of those it touches too.

What the roles allow, in short:

- `viewer` reads pages, their history and comments, and exports them.
- `commenter` also writes comments.
- `editor` also writes, moves and trashes pages, imports, and makes [public links](./shares).
- `admin` also changes these settings, deletes pages from the trash for good, and trashes the space.

[Who can do what](./roles) has the details.

### How cadocs picks a member's role

- A workspace `admin` or `owner` is `admin` of every space, whatever the grants. Their line shows `workspace admin`, with nothing to pick.
- A member with grants, their own or their groups', gets the highest of them. Their line shows `<role> through <group>` when a group gives them one.
- That grant takes the place of the default role, even when it is lower. To keep one person to `viewer` in a space whose default role is `editor`, grant them `viewer`.
- A member with no grant gets the default role, or no access when it is `none: grants only`. The space does not show in their sidebar.

## Trash a space

Under `trash`, click `move to trash`. The space leaves the sidebar for everyone, with all its pages, and the notice offers `undo`. A space admin restores it later from the workspace settings ([restore a trashed space](./workspace#restore-a-trashed-space)). After the trash's time, 30 days unless the server sets `CADOCS_TRASH_DAYS`, it is deleted for good.
