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

- If the operator set `CADOCS_PLUGIN_UPLOAD=true`, the instance admin opens `admin` in the sidebar and, under `plugins`, clicks `pick a zip`, picks the file, types their password and clicks `install`. It serves on the next page loads, with no restart.
- Otherwise, whoever runs the server unzips it into `data/plugins/<id>/<version>/` and restarts cadocs, as in [install plugins](./plugins).

Then people turn it on, as with any plugin: a `user` plugin with `use` in their account's `plugins`, a `content` plugin once a workspace admin offers it.
