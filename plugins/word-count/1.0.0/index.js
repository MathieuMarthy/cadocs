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
