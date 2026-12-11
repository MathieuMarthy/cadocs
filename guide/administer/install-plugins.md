# Install plugins from the admin screen

This page is for instance admins. At its end, a plugin from the [plugin catalogue](../configure/catalogue), or one an author sent you as a zip, serves to everyone, with no restart, and you know how to remove a version.

You need an instance admin account and the zip of one plugin version, such as `word-count-1.1.0.zip` from the catalogue, which the `plugins` section of the admin screen links to. Whoever runs the server must have turned uploads on ([turn on plugin uploads](../configure/uploads)). If the `plugins` section of the admin screen says `this screen installs no plugin: the operator turns that on with CADOCS_PLUGIN_UPLOAD=true.`, ask them.

Install only plugins you trust: a plugin's code runs in the browser of everyone who uses it, with their account.

## Steps

1. In the sidebar, under `settings`, click `admin`, then scroll to `plugins`.
2. Drag the zip onto `drop the zip of a plugin version here, or`, or click `pick a zip` and pick it.
3. The screen asks `install <file>? the next page loads get it, open tabs keep their version until they reload.` Type your password in `current password` and click `install`.

   ![the install prompt for word-count-1.1.0.zip, with the password typed](/screens/plugin-install-light.png){.light-only}
   ![the install prompt for word-count-1.1.0.zip, with the password typed](/screens/plugin-install-dark.png){.dark-only}

   An account with no password, which logs in through a provider or a passkey, sees no password field. It needs a login of the last 10 minutes: if the screen says so, log out and in again, then install.

4. The prompt closes and the plugin shows in the list, with its name, its id and the version that serves, what it does and how to use it when its author says so, its family, `user` or `content`, and below, each version installed. A version you installed has a bin icon beside it, which says `remove` on hover; a version that comes with cadocs says `built-in`.

   ![the plugins list, word count 1.1.0 installed beside the built-in plugins](/screens/plugin-versions-light.png){.light-only}
   ![the plugins list, word count 1.1.0 installed beside the built-in plugins](/screens/plugin-versions-dark.png){.dark-only}

5. Tell people. Pages opened from now on get the plugin; tabs already open get it once reloaded. A `user` plugin, such as `word count`, is turned on by each person, with `use` in their account's `plugins`. Then, for `word count`, each page's top bar shows its word count, such as `5 words`, beside the sync status, and keeps it up to date as the page changes. A `content` plugin is offered by a workspace admin, with `offer` in the workspace's `plugins` ([offer content plugins](./plugins)).

## Upgrade a plugin

Install the zip of the new version the same way. Both versions show under the plugin, and the highest serves. Keep the old one a while: a tab open since before still runs it until it reloads.

To replace a built-in plugin, install a higher version of it, such as `progress` 1.1.0 over the built-in 1.0.0.

## Remove a version

Click the bin icon beside the version. The screen asks `remove <id> <version>? the version below it serves again, if there is one.` Type your password and click `remove`. The version below it serves again, if there is one, else the plugin leaves the list. The blocks of a removed content plugin show their text, such as `progress: 40%`, and come back as they were if you install it again. A built-in version cannot be removed.

## When it fails

The prompt stays open and names what went wrong. Nothing is installed.

- `wrong`, under `current password`: type your password again. After several tries, `too many attempts, retry in <n>s`.
- `this version is already installed`: the list already has this version. To change a plugin, its author makes a new version.
- `a built-in plugin has this version`: install a higher version to replace a built-in plugin.
- `plugin.json must be at the root of the zip, or in one folder that holds everything`: the zip holds more than one plugin version, or something beside its folder. Ask its author for the zip of one version.
- `plugin.json breaks a rule:`, then the rule, such as `the plugin API 2 is not supported`: this version is not for this cadocs. Ask its author for a fixed one.
- `the zip is over 10 MiB, the most a plugin may weigh`: ask its author for a smaller one.
- `this is not a zip file`, `the zip holds a link`, `a name in the zip is refused`, `the zip holds more than 500 entries`, `the plugin unpacks to more than 50 MiB`, `its family differs from the installed versions of this plugin`: the zip breaks a rule of [packaging](../extend/write#package-it-as-a-zip). Send the message to its author.
- `cannot write into /data/plugins/<id>:`, then `read-only file system` or `permission denied`: the server cannot write its plugins folder. Whoever runs it fixes that ([turn on plugin uploads](../configure/uploads#when-it-fails)).
