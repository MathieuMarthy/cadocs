// Shows the word count of the open page in its top bar, and keeps it up to date.

function words(node) {
  if (node.type === "text") return node.text.split(/\s+/).filter(Boolean).length;
  return (node.content ?? []).reduce((sum, child) => sum + words(child), 0);
}

export default function (cadocs) {
  const word = cadocs.lang === "fr" ? "mot" : "word";
  cadocs.status({
    render(page) {
      const count = words(page.doc);
      return `${count} ${word}${count === 1 ? "" : "s"}`;
    },
  });
}
