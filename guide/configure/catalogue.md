<script setup>
import { withBase } from "vitepress";
import plugins from "../.vitepress/catalogue.json";
</script>

# Plugin catalogue

This page is for whoever runs the server and for the instance admin. It lists the plugins the cadocs project maintains: the built-in ones, which every binary carries, and the others, each a zip ready to install.

<table>
  <thead>
    <tr><th>plugin</th><th>family</th><th>version</th><th>what it does</th><th>zip</th></tr>
  </thead>
  <tbody>
    <tr v-for="plugin in plugins" :key="plugin.id">
      <td>{{ plugin.name }} (<code>{{ plugin.id }}</code>)</td>
      <td>{{ plugin.family }}</td>
      <td>{{ plugin.version }}</td>
      <td>{{ plugin.description }}</td>
      <td>
        <a v-if="plugin.zip" :href="withBase(`/plugins/${plugin.zip}`)" download>{{ plugin.zip }}</a>
        <template v-else>included</template>
      </td>
    </tr>
  </tbody>
</table>

A plugin marked included serves with no step. To install one of the others:

- If the operator set `CADOCS_PLUGIN_UPLOAD=true` ([turn on plugin uploads](./uploads)), the instance admin opens `admin` in the sidebar and, under `plugins`, clicks `pick a zip`, picks the file, types their password and clicks `install`. It serves on the next page loads, with no restart ([install plugins from the admin screen](../administer/install-plugins)).
- Otherwise, whoever runs the server unzips it and restarts cadocs, as in [install plugins](./plugins). The zip holds the plugin's files with no folder of its own, so it goes into a new folder named after its id and version. With the [systemd service](../install/binary), whose data folder is `/var/lib/cadocs`, copy the zip where the `cadocs` user can read it, such as `/tmp`, then:

  ```sh
  sudo -u cadocs mkdir -p /var/lib/cadocs/plugins/word-count/1.0.0
  sudo -u cadocs unzip /tmp/word-count-1.0.0.zip -d /var/lib/cadocs/plugins/word-count/1.0.0
  sudo systemctl restart cadocs
  ```

  With Docker, in the `./plugins` folder that [install plugins](./plugins) mounts, beside `compose.yaml`:

  ```sh
  mkdir -p plugins/word-count/1.0.0
  unzip word-count-1.0.0.zip -d plugins/word-count/1.0.0
  docker compose restart
  ```

Then people turn it on, as with any plugin: a `user` plugin with `use` in their account's `plugins`, a `content` plugin once a workspace admin offers it.
