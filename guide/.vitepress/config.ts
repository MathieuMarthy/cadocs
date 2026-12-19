import { defineConfig } from "vitepress";

// Pages of a section, in reading order, by file name.
const pages: Record<string, [string, string][]> = {
  install: [
    ["docker compose", "docker"],
    ["release binary", "binary"],
    ["from source", "source"],
    ["first account", "first-run"],
    ["reverse proxy", "reverse-proxy"],
    ["sizing", "sizing"],
  ],
  configure: [
    ["address and port", "address"],
    ["mail", "mail"],
    ["single sign-on", "oidc"],
    ["files in S3", "s3"],
    ["plugins", "plugins"],
    ["plugin uploads", "uploads"],
    ["plugin catalogue", "catalogue"],
    ["all variables", "variables"],
  ],
  operate: [
    ["backup and restore", "backup"],
    ["upgrade", "upgrade"],
    ["security", "security"],
    ["troubleshooting", "troubleshooting"],
    ["when things fail", "failures"],
  ],
  administer: [
    ["workspace", "workspace"],
    ["invite people", "invite"],
    ["spaces and access", "spaces"],
    ["groups", "groups"],
    ["public links", "shares"],
    ["content plugins", "plugins"],
    ["accounts", "accounts"],
    ["install plugins", "install-plugins"],
    ["who can do what", "roles"],
  ],
  use: [
    ["write a page", "write"],
    ["lists, callouts and more", "blocks"],
    ["tables", "tables"],
    ["code, math and diagrams", "code"],
    ["links and mentions", "links"],
    ["organize pages", "pages"],
    ["write together", "collaborate"],
    ["comments", "comments"],
    ["notifications", "notifications"],
    ["search", "search"],
    ["history", "history"],
    ["templates", "templates"],
    ["import and export", "import-export"],
    ["your account", "account"],
  ],
  extend: [
    ["write a plugin", "write"],
    ["a theme", "theme"],
    ["menu entries and shortcuts", "page-menu"],
    ["a block", "block"],
    ["built-in plugins", "built-in"],
  ],
};

const sections = [
  ["install", "/install/"],
  ["configure", "/configure/"],
  ["operate", "/operate/"],
  ["administer", "/administer/"],
  ["use", "/use/"],
  ["extend", "/extend/"],
];

export default defineConfig({
  title: "cadocs",
  description: "Install, run, administer and use cadocs, a lightweight self-hosted wiki.",
  lang: "en",
  // GitHub Pages serves the site under the repository's name (guide.yml).
  base: "/cadocs/",
  cleanUrls: true,
  srcExclude: ["CLAUDE.md"],
  themeConfig: {
    sidebar: sections.map(([text, link]) => ({
      text,
      link,
      items: pages[text]?.map(([page, file]) => ({ text: page, link: link + file })),
    })),
    // Brut's interface is lowercase (docs/DESIGN_SYSTEM.md#tone).
    outline: { label: "on this page" },
    docFooter: { prev: "previous page", next: "next page" },
    returnToTopLabel: "return to top",
    darkModeSwitchLabel: "appearance",
    sidebarMenuLabel: "menu",
    socialLinks: [{ icon: "github", link: "https://github.com/MathieuMarthy/cadocs" }],
  },
  // tokens.css and the included pages of docs/ live outside guide/.
  vite: { server: { fs: { allow: [".."] } } },
});
