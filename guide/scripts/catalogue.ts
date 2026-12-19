// The plugin catalogue (ADR 0036): zips each official plugin of `plugins/<id>/<version>/` into
// `public/plugins/<id>-<version>.zip`, then writes the rows of `configure/catalogue.md`, the
// built-in plugins included, to `.vitepress/catalogue.json`. Both are built, never committed.

import { mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";

import { zip } from "../../web/e2e/zip.ts";

const root = resolve(import.meta.dirname, "../..");
const out = resolve(import.meta.dirname, "../public/plugins");

/** Each version folder of `dir`, with its manifest. */
function versions(dir: string) {
  return readdirSync(dir).sort().flatMap((id) =>
    readdirSync(join(dir, id)).sort().map((version) => {
      const folder = join(dir, id, version);
      return { folder, manifest: JSON.parse(readFileSync(join(folder, "plugin.json"), "utf8")) };
    }),
  );
}

rmSync(out, { recursive: true, force: true });
mkdirSync(out, { recursive: true });
const rows = [];
for (const [dir, builtin] of [
  [join(root, "plugins"), false],
  [join(root, "crates/cadocs-server/plugins"), true],
] as const) {
  for (const { folder, manifest } of versions(dir)) {
    const { id, version, family, name, description } = manifest;
    let file = null;
    if (!builtin) {
      file = `${id}-${version}.zip`;
      const files = readdirSync(folder, { recursive: true, withFileTypes: true })
        .filter((entry) => entry.isFile())
        .map((entry) => join(entry.parentPath, entry.name));
      const entries = Object.fromEntries(
        files.map((path) => [path.slice(folder.length + 1), readFileSync(path)]),
      );
      writeFileSync(join(out, file), zip(entries));
    }
    rows.push({ id, name: name.en, family, version, description: description?.en, zip: file });
  }
}
writeFileSync(resolve(import.meta.dirname, "../.vitepress/catalogue.json"), JSON.stringify(rows, null, 2));
console.log(`catalogue: ${rows.length} plugins, ${rows.filter((row) => row.zip).length} zipped`);
