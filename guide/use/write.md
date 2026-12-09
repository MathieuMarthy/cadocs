# Write a page

This page is for anyone who writes in cadocs. At its end, you add any block from the slash menu or by typing its Markdown, format text from the keyboard, and change a block by editing its Markdown in place.

You need the `editor` or `admin` role in the page's space. With `viewer` or `commenter`, the page is read only: the top bar says `read only` after `synced`, and none of what follows works. A workspace admin gives the roles ([who can do what](../administer/roles)).

A page is a list of blocks: paragraphs, headings, lists, tables, code and the others of this section. What you type is saved as you go, and the others on the page see it as you type.

## Add a block from the slash menu

1. At the start of a line, or after a space, type `/`. The `commands` menu opens under the caret, with every block it can make.
2. Type a few letters to narrow it: `/tab` leaves `table` and `table of contents`. A command matches on any word of its name or on other words for it, so `/todo` finds `task list` and `/latex` finds `math block` and `inline math`.
3. Pick one with the arrow keys and Enter, or click it. The line becomes that block, or the block goes in at the caret.

The Markdown shortcut that makes the same block shows at the right of each command. Escape closes the menu and leaves `/` and what you typed as text. When nothing matches, the menu says `no match`.

![The slash menu open on an empty line, with each block and its Markdown shortcut](/screens/slash-menu-light.png){.light-only}
![The slash menu open on an empty line, with each block and its Markdown shortcut](/screens/slash-menu-dark.png){.dark-only}

The menu does not open inside a code block, where `/` is code.

## Type Markdown

At the start of an empty line, type a block's Markdown followed by a space, and the line becomes that block:

| Type | You get |
| --- | --- |
| `# ` to `###### ` | heading 1 to 6 |
| `- `, `* ` or `+ ` | bullet list |
| `1. ` | numbered list |
| `[ ] ` or `[x] ` | task list, the box empty or checked |
| `> ` | quote |
| ` ``` ` then a space or Enter | code block, ` ```js ` for code in a language ([code, math and diagrams](./code)) |
| ` ```math ` then a space | math block |
| ` ```mermaid ` then a space | diagram |
| `---` | divider |

Within a line, Markdown around a word formats it as soon as you type the closing sign:

| Type | You get |
| --- | --- |
| `**bold**` or `__bold__` | **bold** |
| `*italic*` or `_italic_` | *italic* |
| `~~struck~~` | ~~struck~~ |
| `` `code` `` | `code` |
| `$x^2$` | a formula ([inline math](./code#inline-math)) |
| `[text](https://example.org)` | a link ([links](./links)) |

Underline has no Markdown: use Ctrl U. Tables, callouts and toggles have no Markdown shortcut either: make them from the slash menu.

## Change a block by its Markdown

A block you made keeps its Markdown, and you edit it as text.

When the caret is in a heading or a quote, its sign shows in the margin: `##`, `>`. In a code block, the fence shows on the line above, such as ` ```js `.

1. Put the caret at the start of the block and press the left arrow, or click the sign. The block's Markdown is written into it as text: `## Title`, `[ ] task`, `- item`, ` ```js `. Outside code blocks, Backspace at the start does the same, and then removes the last character of that Markdown.
2. Edit it as text: `###` for a smaller heading, `[x]` to check a task, `js` to `python` on the fence. Deleting the Markdown altogether turns the block back into a paragraph.
3. Move the caret out of the block. It becomes what its text now says.

A divider the caret lands on turns into the text `---`, which you can delete like any text.

While the Markdown is written out, the others on the page see it as text, `## Title`, until you leave the block.

Each heading shows a number in the margin, `01`, `01.1`, counted from the highest level of the page. You do not type it, and it is not part of the text.

## Format with the keyboard

On a Mac, ⌘ stands for Ctrl and ⌥ for Alt.

| Keys | Does |
| --- | --- |
| Ctrl B, Ctrl I, Ctrl U | bold, italic, underline |
| Ctrl Shift S | strikethrough |
| Ctrl E | inline code |
| Ctrl Alt 0 | text |
| Ctrl Alt 1 to Ctrl Alt 6 | heading 1 to 6 |
| Ctrl Shift 8, Ctrl Shift 7, Ctrl Shift 9 | bullet, numbered or task list |
| Ctrl Shift B | quote |
| Ctrl Alt C | code block |
| Shift Enter | a line break within the block |
| Ctrl Z | undo |
| Ctrl Shift Z or Ctrl Y | redo |
| Tab, Shift Tab | indent or outdent a list item, or the lines of a code block |
| Escape, then Tab | leave the editor for the next control |

Press `?` anywhere outside the text, or click your name and pick `keyboard shortcuts`, to see these shortcuts and those of the rest of the interface.

Undo takes back your own changes only, never those of the others on the page.
