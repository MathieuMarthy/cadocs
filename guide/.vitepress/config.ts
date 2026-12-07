import { defineConfig } from "vitepress";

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
    sidebar: sections.map(([text, link]) => ({ text, link })),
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
