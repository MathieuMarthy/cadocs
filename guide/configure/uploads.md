# Turn on plugin uploads

This page is for whoever runs the server. At its end, the instance admin installs and removes plugins from the admin screen, with no shell on the server and no restart.

Uploads are off by default. While they are off, plugins are installed on the server only, as in [install plugins](./plugins), and the admin screen says `this screen installs no plugin: the operator turns that on with CADOCS_PLUGIN_UPLOAD=true.`

## The risk

A plugin's JavaScript runs in the browser of everyone who loads it, on your wiki's address and with their session. With uploads on, whoever holds an instance admin's password can install code that takes over every account that loads it. Turn uploads on only if you trust every instance admin as you trust someone with a shell on the server. Installing and removing ask for the admin's password each time, so a stolen session alone installs nothing.

## Steps

1. Set the variable, as in [set a variable](./#set-a-variable):

   ```yaml
       environment:
         CADOCS_PLUGIN_UPLOAD: "true"
   ```

   With the binary, add `CADOCS_PLUGIN_UPLOAD=true` to `/etc/cadocs.env`.

2. Let cadocs write to `plugins/` in its data folder. With the binary, it already can. With Docker, keep the plugins in the data volume: if `compose.yaml` mounts a folder of yours over `/data/plugins`, as [install plugins](./plugins) does, delete that line, so `volumes:` holds the data volume only:

   ```yaml
       volumes:
         - cadocs-data:/data
   ```

   Plugins already in `./plugins` must then be installed again, from the screen. Their zips are in the [plugin catalogue](./catalogue), or with their authors.

3. Recreate the container with `docker compose up -d`, or restart the service with `sudo systemctl restart cadocs`.

4. Log in as the instance admin and open `admin` in the sidebar. Under `plugins`, the sentence that names `CADOCS_PLUGIN_UPLOAD` gives way to `drop the zip of a plugin version here, or` and a `pick a zip` button. The admin installs plugins as [install plugins from the admin screen](../administer/install-plugins) says.

A plugin installed from the screen lives in the data folder, so [a backup](../operate/backup) holds it and a restore brings it back.

## When it fails

- The screen still names `CADOCS_PLUGIN_UPLOAD`: the server did not get the variable. With Compose, `docker compose up -d` recreates the container with it, `docker compose restart` does not.
- cadocs stops at start with `invalid CADOCS_PLUGIN_UPLOAD: "yes", expected true or false`: the value is `true`, or `false` to keep uploads off.
- An install says `cannot write into /data/plugins/word-count: read-only file system (os error 30)`: a read-only folder is mounted over `/data/plugins`. Remove that mount, as in step 2. With `permission denied (os error 13)`, a folder that does not belong to the user cadocs runs as is mounted there: on a named volume, that user is `65532`. Remove that mount too.
- To turn uploads off again, remove the variable and restart. Plugins installed from the screen stay and serve. Remove them first from the screen if you do not want them, or delete their folders in `plugins/` and restart.
