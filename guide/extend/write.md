# Write a plugin

This page is for developers. At its end, a plugin of yours runs on a test server, you know how to change it and see the change, and you have a version folder ready to hand to whoever runs cadocs.

A plugin is a folder of files the browser loads: a stylesheet, an ES module, or both. It runs in the web app only, never on the server, on public pages, in the server's exports or in search. It comes in two families. A `user` plugin is a theme, an entry in a page's `more actions` menu or a shortcut, and each person turns it on for themselves. A `content` plugin adds a kind of block to pages, and a workspace admin offers it to the workspace.

You need a cadocs server you can restart and whose data folder you can write to: the release binary on your machine is the easiest ([release binary](../install/binary)). You need no build tool: the files are served as you write them.

## Steps

1. Make the folder `data/plugins/<id>/<version>/` in the server's data folder. Here, version `1.0.0` of a plugin with the id `word-count`:

   ```
   data/plugins/word-count/1.0.0/plugin.json
   data/plugins/word-count/1.0.0/index.js
   ```

2. Write its `plugin.json`, the manifest, by the rules [below](#the-manifest):

   ```json
   {
     "id": "word-count",
     "version": "1.0.0",
     "family": "user",
     "api": 1,
     "name": { "en": "word count", "fr": "nombre de mots" },
     "js": "index.js"
   }
   ```

3. Write the files it names. The pages that follow each build a whole plugin: [a theme](./theme), [menu entries and shortcuts](./page-menu), [a block](./block).

4. Restart the server. The log names your plugin:

   ```
   INFO cadocs_server::plugins: plugin word-count serves version 1.0.0, on disk
   ```

   A line with `skipped:` names the rule the folder broke instead, such as `the plugin API 2 is not supported` ([install plugins](../configure/plugins#when-it-fails) lists more).

5. Turn it on. Under `admin`, the instance admin sees it under `plugins`, with its id, version and family. A `user` plugin: in your account, under `plugins`, tick `use word count`, then reload the page. A `content` plugin: in the workspace settings, under `plugins`, tick `offer`, then `<name> in my slash menu` if it is not ticked already: it is when the manifest sets `enabled_by_default` to `true`.

## Change it and see the change

The server reads `plugin.json` at start only: after a change to it, restart. The other files it reads from disk at each request, so a change to them needs no restart.

Browsers keep the files of a version a year, so a reload of your usual window still runs the old code. Open the app in a new private window to see the change, and close it before the next one.

Errors show in the browser's console. Only a `run` that fails, or the `create` of a block, shows a notice on screen:

- `plugin word-count failed to load`, then the error: the module threw, at import or in its default function, or broke a rule of the API, such as `plugin word-count: button needs a label { en, fr }`. The plugin adds nothing, and the others run.
- `plugin word-count: Mod-Shift-k is already taken`: the app or an earlier plugin holds that key press. The rest of the plugin runs.
- `plugin status failed to show status/badge`: a block's `view` or `update` threw. The block shows its `text`.
- `the plugin word count ran into an error`, on screen: a `run` or a `create` threw. The console holds the error.

## Hand it over

Give whoever runs the server the version folder, and its id. They install it as [install plugins](../configure/plugins) says. Once installed somewhere, a version never changes: browsers would keep its old files. A fix is a new version, in a new folder beside the old one, such as `1.0.1`, with the same `version` in its `plugin.json`.

## The manifest

<!--@include: ../../docs/PLUGINS.md#the-manifest-->
