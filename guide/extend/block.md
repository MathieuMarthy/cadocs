# Add a block

This page is for developers. At its end, a plugin of yours adds a status block to the slash menu, which shows `to do`, `in progress` or `done`. Each reader sees the list in their own language; its text stays in the language of whoever set it last.

It is a `content` plugin. You need a test server, the steps of [write a plugin](./write), and the `admin` role in a workspace of it, to offer the plugin.

## Steps

1. Make the folder `data/plugins/status/1.0.0/` and its `plugin.json`. `kinds` names the plugin's blocks, here one, `badge`:

   ```json
   {
     "id": "status",
     "version": "1.0.0",
     "family": "content",
     "api": 1,
     "name": { "en": "status", "fr": "statut" },
     "js": "index.js",
     "css": "style.css",
     "kinds": ["badge"],
     "enabled_by_default": true
   }
   ```

2. Write `index.js`. The block keeps its state in `data`, as `{ state }`, and says it in words in `text`, which is all that public pages, exports and search see. `view` draws a list to pick from inside `dom`, and calls `set` once a choice is made.

   ```js
   // A status badge: `data` is `{ state }`, one of STATES, and `text` says it in words.

   const STATES = ["todo", "doing", "done"];
   const NAMES = {
     en: { todo: "to do", doing: "in progress", done: "done" },
     fr: { todo: "à faire", doing: "en cours", done: "terminé" },
   };

   export default function (cadocs) {
     const names = NAMES[cadocs.lang];
     const word = cadocs.lang === "fr" ? "statut" : "status";
     // French puts a narrow no-break space before a colon.
     const say = (state) => (cadocs.lang === "fr" ? `statut\u202f: ` : "status: ") + names[state];
     // Anything may sit in `data`: fall back to the first state.
     const stateOf = (data) => (STATES.includes(data?.state) ? data.state : "todo");

     cadocs.block({
       kind: "badge",
       label: { en: "status", fr: "statut" },
       keywords: ["status", "statut", "state"],
       create: () => ({ data: { state: "todo" }, text: say("todo") }),
       view({ dom, data, editable, set }) {
         const select = document.createElement("select");
         select.className = "status-badge";
         select.disabled = !editable;
         select.setAttribute("aria-label", word);
         for (const state of STATES) select.add(new Option(names[state], state));
         const draw = (data) => {
           select.value = stateOf(data);
           select.dataset.state = select.value;
         };
         select.addEventListener("change", () => {
           select.dataset.state = select.value;
           set({ state: select.value }, say(select.value));
         });
         dom.append(select);
         draw(data);
         return { update: (data) => draw(data) };
       },
     });
   }
   ```

3. Write `style.css`, with the app's tokens, so a theme reaches the block too:

   ```css
   .status-badge {
     font-family: var(--font-mono);
     padding: var(--space-1) var(--space-2);
     border: 1px solid var(--ink);
     background: var(--bg);
     color: var(--ink);
   }

   .status-badge[data-state="doing"] {
     background: var(--mark);
   }

   .status-badge[data-state="done"] {
     color: var(--ok);
     border-color: var(--ok);
   }
   ```

4. Restart the server. In the workspace settings, under `plugins`, tick `offer` beside `status`. `status in my slash menu` shows, ticked, as the manifest's `enabled_by_default: true` asks. Without that line it starts unticked, and the block stays out of the slash menu until you tick it.

5. In a page, type `/status` and press `Enter`. The block shows `to do`. Pick `in progress`. Others on the page see the change at once.

6. Check what everyone else sees: `export as markdown` in the page's `more actions` menu writes the block as its `text`, `status: in progress`. Untick `offer`: the block shows that text in the page. Tick it again: the list comes back, on `in progress`.

## Rules for a block

<!--@include: ../../docs/PLUGINS.md#a-content-block-->

The built-in `progress` plugin is another example: a slider from 0 to 100 % ([built-in plugins](./built-in)).
