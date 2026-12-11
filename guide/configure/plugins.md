# Install plugins

This page is for whoever runs the server. At its end, a plugin you got from its author serves from your data folder, and people can turn it on.

A plugin is a folder with a `plugin.json` and its files: a theme, an entry in the page menu, a shortcut, or a kind of block. It runs in the browser only. Three come built in, and serve without any step here: a sepia theme, a plain text export and a progress bar block.

To let the instance admin install plugins from the admin screen instead, with no shell and no restart, see [turn on plugin uploads](./uploads). The steps below work either way.

You need the plugin's folder, named after its version, such as `1.1.0`, and the plugin's id, which is the `id` in its `plugin.json`.

## Steps

1. Put the folder in the data folder, under `plugins/`, then the id, then the version. Here, version 1.1.0 of `sepia`, which takes the place of the built-in 1.0.0:

   ```
   data/plugins/sepia/1.1.0/plugin.json
   data/plugins/sepia/1.1.0/theme.css
   ```

   With Docker, keep plugins in a folder beside `compose.yaml` and mount it, read only, over the one in the volume:

   ```yaml
       volumes:
         - cadocs-data:/data
         - ./plugins:/data/plugins:ro
   ```

   then put the folder in `./plugins/sepia/1.1.0/`. With uploads on, leave this mount out: the admin screen cannot write into a read-only folder. Install from the screen instead ([turn on plugin uploads](./uploads)).

2. Restart cadocs. cadocs reads plugins at start only. The log names each plugin that serves, and where from:

   ```
   INFO cadocs_server::plugins: plugin sepia serves version 1.1.0, on disk
   ```

3. Log in as the instance admin and open `admin` in the sidebar. Under `plugins`, the plugin shows with its version and its family, `user` or `content`.
4. Tell people. A `user` plugin is turned on by each person, with `use` in their account's `plugins`. A `content` plugin is offered by a workspace admin in the workspace's settings, with `offer`. Each member then keeps its blocks in their slash menu or not, with `in my slash menu`.

## When it fails

- The log shows `plugin folder ... skipped:`, then the rule it broke, such as ``plugin.json is invalid, missing field `id` ``. Fix the folder, or ask its author for a fixed version, then restart.
- `skipped: no plugin.json file`: the folder is one level too deep, as in `plugins/sepia/sepia-main/1.1.0/`. Move the version folder up.
- No line names the plugin at all: `plugin.json` sits right under `plugins/<id>/`, with no version folder between. Move the files into `plugins/<id>/<version>/`.
- `skipped: a built-in plugin has this version`: the folder holds a built-in plugin's own version. To replace a built-in plugin, give the folder a higher version.
- People still see the plugin as it was after you changed its files: browsers keep a version's files a year. Put the new files in a new version folder.

## Upgrade, remove, and families

<!--@include: ../../docs/PLUGINS.md#installing-->

<!--@include: ../../docs/PLUGINS.md#families-->
