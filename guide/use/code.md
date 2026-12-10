# Code, math and diagrams

This page is for anyone who writes in cadocs. At its end, you write highlighted code, formulas in LaTeX and diagrams in Mermaid, each drawn on the page as you type.

You need the `editor` or `admin` role in the page's space.

## Code blocks

1. Type ` ```js ` and a space at the start of a line, or ` ``` ` and a space for code in no set language. `/code` from the slash menu also makes one.
2. Type the code. Enter starts a new line within the block.
3. To leave it, press Enter three times at its end, or the down arrow on its last line, or Ctrl Enter.

The code is colored for Bash, C, CSS, diff, Dockerfile, Go, INI, Java, JavaScript, JSON, Markdown, Python, Rust, shell, SQL, TypeScript, XML and HTML, and YAML, under their usual names and short forms (`js`, `py`, `sh`, `html`). Code in another language, or in none, is colored as the closest of those it looks like. A block with no language shows `auto` in place of one.

To set or change the language, put the caret in the block: its fence shows on the line above, such as ` ```js `. Click it, change the language as text, then move the caret out ([change a block by its Markdown](./write#change-a-block-by-its-markdown)).

In a code block, Tab indents every line of the selection by two spaces and Shift Tab outdents them. To move the focus out of the editor from there, press Escape, then Tab.

## Math blocks

1. Type ` ```math ` and a space, or `/math block`.
2. Write the formula in LaTeX, such as `E = mc^2` or `\sum_{i=1}^{n} i = \frac{n(n+1)}{2}`.

The formula shows drawn below its source, centered, as you type. Readers see the drawn formula only.

## Inline math

For a formula within a sentence, type it between dollar signs: `$x^2$`. As soon as you type the closing `$`, it becomes the drawn formula. There is no space just inside the dollars: `$ x $` stays text, as in Markdown, so prices like `$5 and $10` stay text too.

To change it, click it. A `formula` field opens with its LaTeX: Enter or a click elsewhere keeps the change, Escape keeps the formula as it was, and emptying the field removes it. `/inline math` opens the same field for a new formula.

## Diagrams

1. Type ` ```mermaid ` and a space, or `/diagram`.
2. Write the diagram in [Mermaid](https://mermaid.js.org/intro/), such as:

   ```
   graph LR
     Draft --> Review --> Published
   ```

The diagram draws below its source once you stop typing for a moment. Mermaid's flowcharts, sequence, class and state diagrams, Gantt charts and the others all work. Readers see the diagram only.

![A Mermaid diagram and a math block, each drawn below its source](/screens/math-diagram-light.png){.light-only}
![A Mermaid diagram and a math block, each drawn below its source](/screens/math-diagram-dark.png){.dark-only}

The diagram's colors follow the theme the page had when it opened: after a change of theme, reload the page to redraw it.

### When it fails

- A diagram shows `diagram error`: Mermaid cannot read its source. Check it on [mermaid.live](https://mermaid.live). Readers then see the source as well as the error.
- A formula shows in red: KaTeX cannot read it, often a `\` command it does not know, or a `{` left open.
