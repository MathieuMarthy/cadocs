# Add menu entries and shortcuts

This page is for developers. At its end, a plugin of yours adds an entry to each page's `more actions` menu and a shortcut, which count the words of the page.

It is a `user` plugin with a module. You need a test server and the steps of [write a plugin](./write).

The catalogue's `word-count` ([plugin catalogue](../configure/catalogue)) started as this plugin. Since version 1.1.0 it shows the count in the page's top bar with `status` instead, described in [the module and its API](#the-module-and-its-api), and its files are in [`plugins/word-count/`](https://github.com/MathieuMarthy/cadocs/tree/main/plugins/word-count) of the repository. Yours is `my-word-count`, so a server can hold both.

## Steps

1. Make the folder `data/plugins/my-word-count/1.0.0/` and its `plugin.json`:

   ```json
   {
     "id": "my-word-count",
     "version": "1.0.0",
     "family": "user",
     "api": 1,
     "name": { "en": "my word count", "fr": "mon nombre de mots" },
     "js": "index.js"
   }
   ```

2. Write `index.js` beside it. Its default function gets the API, `cadocs`, and adds a button and a shortcut that share one `run`. `run` gets the page, whose `doc` is its content as ProseMirror JSON: a tree of nodes, whose text sits in nodes of type `text`.

   ```js
   // Counts the words of the open page, from the page menu or with Mod-Shift-k.

   function words(node) {
     if (node.type === "text") return node.text.split(/\s+/).filter(Boolean).length;
     return (node.content ?? []).reduce((sum, child) => sum + words(child), 0);
   }

   export default function (cadocs) {
     const label = { en: "count words", fr: "compter les mots" };
     const run = (page) => {
       const count = words(page.doc);
       alert(cadocs.lang === "fr" ? `${count} mots` : `${count} words`);
     };
     cadocs.button({ label, run });
     cadocs.shortcut({ keys: "Mod-Shift-k", label, run });
   }
   ```

   `Mod` is `Ctrl`, or `⌘` on a Mac.

3. Restart the server. In your account, under `plugins`, tick `use my word count`, then reload the page.

4. Open a page and type `One two three four five`. In the page's `more actions` menu, `count words` shows above `move to trash`. Click it: the browser says `5 words`. Press `Ctrl+Shift+K` (`⌘⇧K` on a Mac): the same. Press `?` outside the text: `count words` is in the list of shortcuts.

To save a file instead, call `export` with an `extension`, and return the file's text from `run`: the built-in `text-export` plugin does so ([built-in plugins](./built-in)).

## The module and its API

<!--@include: ../../docs/PLUGINS.md#the-module-->
