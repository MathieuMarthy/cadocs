# Organize pages

This page is for anyone who writes in cadocs. At its end, you create pages and subpages, move them in the tree, copy them, and take them to the trash and back.

Creating, moving and trashing need the `editor` or `admin` role in the space. With `viewer` or `commenter`, you open pages from the tree and copy their links.

## The tree

The sidebar lists under `spaces` each space you can open, and under each space its pages. A page with subpages ends with `/` and has a `▸` in front: click it to unfold them, `▾` to fold them again. Past 100 pages at one level, click `more…`. The page on screen is marked, and the tree unfolds down to it.

The workspace's home, `home` in the sidebar, lists under `recent pages` the pages you can read, the last changed first.

## Create a page

- Hover a space and click its `+`: a new page goes last at the root of the space.
- Hover a page and click its `+`: a new subpage goes last under it.
- Press `Ctrl+Alt+N` (`⌘⌥N` on a Mac): a new page goes last at the level of the one on screen.

The new page opens. Type its title in place of `untitled`, then press Enter to go to its text. The title shows in the tree, the breadcrumb and the tab as you type.

## Move a page

Drag a page by its title in the tree:

- onto the middle of another page, to make it a subpage of that one;
- onto the top or bottom edge of a page, to put it before or after that one;
- onto a space's name, to put it last at the root of that space.

A line or frame shows where it will go. Its subpages move with it, and links to it keep working. A page cannot go under one of its own subpages, and a space where you are not `editor` takes nothing.

## Copy a link

In the page's `more actions` menu, or a row's menu in the tree, click `copy link`. `link copied` confirms. The link opens the page for anyone who can read it, and `page not found` for the others. To let people without an account read it, make a [public link](../administer/shares).

## Duplicate a page

1. In the page's `more actions` menu, click `duplicate`.
2. Under `copy into`, pick the space. `subpages and attachments are copied too`.
3. Click `duplicate`. The copy opens: in the same space it sits right after the page, in another space at its root.

The menu offers `duplicate` once you are `editor` of some space. Links from the copy to other pages still lead to the pages they named.

## Trash and restore

1. In the page's `more actions` menu, or a row's menu in the tree, click `move to trash`.
2. The page and its subpages leave the tree, for everyone. `moved to trash` shows, with `undo`, which brings them back.

To restore later:

1. Hover the space in the tree, open its `more actions` menu and click `open the trash`.
2. Click `restore` beside the page. `restoring a page also restores its subpages`.

A space `admin` also sees `delete forever`, which cannot be undone. Otherwise a page stays in the trash 30 days, then goes for good with its files. Whoever runs the server can change that delay ([all variables](../configure/variables#content)).

## Print

In the page's `more actions` menu, click `print`. The print leaves out the sidebar and menus, and writes each web link's address after its text.
