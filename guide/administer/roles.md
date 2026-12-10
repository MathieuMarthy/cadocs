# Who can do what

This page is for admins who want the exact rules. At its end, you can tell, for any person and any page, what they may do and why.

Three kinds of role decide it: one in the workspace, one in each space, and instance admin, which is about accounts only. What a role does not allow, cadocs refuses. The full matrix, as the developers keep it, is [PERMISSIONS.md](https://github.com/MathieuMarthy/cadocs/blob/main/docs/PERMISSIONS.md).

## How cadocs picks someone's role in a space

cadocs asks these questions in order, and the first answer decides:

1. Is the account disabled, or the person logged out? Then nothing.
2. Are they a member of the workspace? If not, nothing: they do not even see that the space exists.
3. Are they `admin` or `owner` of the workspace? Then `admin` of the space.
4. Do they have grants in the space, their own or through their groups? Then the highest of them. That role replaces the space's default role, even when it is lower.
5. Does the space have a default role? Then that one.
6. Otherwise, nothing: the space does not show for them.

## In a workspace

| They may | `member` | `admin` | `owner` |
| --- | --- | --- | --- |
| See the workspace, its members and groups, and search it | yes | yes | yes |
| Leave it | yes | yes | yes, unless the last owner |
| Rename it, change its language | no | yes | yes |
| Create spaces, and be `admin` of every space | no | yes | yes |
| Invite people, revoke invitations | no | yes | yes |
| Change the role of a `member` or an `admin`, remove them | no | yes | yes |
| Make, rename and delete groups, and change who is in them | no | yes | yes |
| Choose the content plugins the workspace offers | no | yes | yes |
| Keep an offered plugin in their own slash menu or not | yes | yes | yes |
| Change or remove an `owner`, make someone `owner` | no | no | yes |
| Delete the workspace | no | no | yes |

A workspace always keeps an owner who can log in.

## In a space

| They may | `viewer` | `commenter` | `editor` | `admin` |
| --- | --- | --- | --- | --- |
| See the space, its pages, and who has access | yes | yes | yes | yes |
| Read pages, their history and comments, export them, download files | yes | yes | yes | yes |
| See the templates of the space | yes | yes | yes | yes |
| Comment, reply, resolve and reopen, edit or delete their own comments | no | yes | yes | yes |
| Write, create, move, copy, trash and restore pages | no | no | yes | yes |
| See the trash, restore an earlier version, import | no | no | yes | yes |
| Save a page as a template, delete a template | no | no | yes | yes |
| Upload and delete files | no | no | yes | yes |
| Make and revoke public links | no | no | yes | yes |
| Edit or delete someone else's comment | no | no | no | yes |
| Delete a page from the trash for good | no | no | no | yes |
| Change the space's settings and access, trash and restore the space | no | no | no | yes |

Some actions touch two places:

- **Move a page to another space:** `editor` in both. Pages never move to another workspace.
- **Copy a page:** reading the page, and `editor` in the space the copy goes to, in the same workspace. So a `viewer` can copy a page into a space where they write.
- **Start a page from a template:** reading the template's space, and `editor` in the space the page goes to, in the same workspace.
- **Delete a file:** `editor` on every page that shows it, as it leaves them all.
- **A space in the trash:** nobody does anything in it until a space `admin` restores it.
- **A public link:** anyone with it reads the page, and only that, while its maker is still `editor` of the page ([public links](./shares)).

## On the server

| They may | any account | instance admin |
| --- | --- | --- |
| Change or delete their own account | yes | yes |
| Create a workspace, by default | yes | yes |
| Create a workspace, with `CADOCS_WORKSPACE_CREATION=admins` | no | yes |
| Turn user plugins on or off for themselves | yes | yes |
| List, disable, enable and delete accounts, make instance admins | no | yes |
| Make a password reset link for an account | no | yes |
| See every installed plugin | no | yes |

Being instance admin gives nothing inside a workspace: they reach it as a member, with their role there, or not at all. The server always keeps one instance admin who can log in. Installing plugins is not in the interface: whoever runs the server does it.

## When access changes

A change of role, grant, group or default role applies at once, in open tabs too. Someone who loses access to the page they have open stops seeing it, there and then. Someone who goes from `viewer` to `editor` can write without reloading.
