# Lists, callouts and other blocks

This page is for anyone who writes in cadocs. At its end, you know each block the editor offers besides text, tables and code, and how to make and change it.

You need the `editor` or `admin` role in the page's space. Every block here comes from the slash menu: type `/` and its name ([write a page](./write#add-a-block-from-the-slash-menu)).

## Lists and tasks

- `bullet list` (`- `) and `numbered list` (`1. `): Enter starts the next item, Enter on an empty item ends the list. Tab nests the item under the one above it, Shift Tab brings it back out.
- `task list` (`[ ] `): each item starts with `[ ]`. Click it to check the task, which then shows `[x]` and its text struck through; click again to uncheck it. A task nests other tasks with Tab, as a list item does.

To turn a bullet into a task, or a task back into a bullet, edit its Markdown in place: put the caret at the start of the item, press the left arrow, and change `- ` into `[ ] ` ([change a block by its Markdown](./write#change-a-block-by-its-markdown)).

## Quotes and dividers

- `quote` (`> `) sets text apart, with a bar at its left. Enter on an empty line of the quote ends it.
- `divider` (`---`) draws a line across the page.

## Callouts

A callout frames a few blocks the reader must not miss, under a label that says how much it matters.

1. Type `/callout`. The callout shows with `note` at its top, the caret inside.
2. Write in it. It holds any block: lists, code, even another callout.
3. To change its kind, pick `note`, `warning` or `danger` in the list at its top. Each kind has its own color.

## Toggles

A toggle hides blocks under a summary line, for details most readers can skip.

1. Type `/toggle`. A line with `▸` before it shows: write the summary there.
2. Click `▸` to open it, then write what it hides below the summary.

Opening or closing a toggle changes only your view: the others on the page see it as they left it, and it is closed again for you on the next visit.

## Table of contents

Type `/table of contents`. A `contents` box lists the headings of the page, each a link to its heading, and follows them as they change. With no heading yet, it says `no headings yet`.

## Images and files

1. Type `/image` or `/file`, then pick one or more files on your computer. An image must be AVIF, GIF, JPEG, PNG or WebP; a file can be of any kind.
2. A notice says `uploading <name>…`, and the block shows at the caret once the file is up.

You can also paste a file or an image, or drop it on the page where you want it. An image becomes an image block, any other file a file block that downloads it when clicked.

The largest file the server takes is 25 MB, unless the person who runs it chose otherwise ([all variables](../configure/variables)).

### When it fails

- The notice says `<name>: the file is over the upload limit`, or `<name>: the workspace has no room left for this file`. The limit and the room are set by the person who runs cadocs: ask them, or make the file smaller.
- An image shows `image not found`, or a file `not found`: its file is gone from the server. Upload it again.
