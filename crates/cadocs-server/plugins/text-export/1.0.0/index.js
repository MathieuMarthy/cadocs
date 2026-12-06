// Saves the open page as plain text: its title, then one line per text block, marks left out,
// as the server's search text does (`cadocs-content`, `text.rs`).

const TEXT_BLOCKS = new Set(["paragraph", "heading", "codeBlock", "detailsSummary"]);

function inline(node) {
  if (node.type === "text") return node.text;
  if (node.type === "hardBreak") return "\n";
  if (node.type === "inlineMath") return node.attrs.latex;
  // A page link or a mention holds an id only.
  return "";
}

function lines(node, out) {
  if (TEXT_BLOCKS.has(node.type)) out.push((node.content ?? []).map(inline).join(""));
  else if (node.type === "plugin") out.push(node.attrs.text);
  else if (node.type === "file") out.push(node.attrs.name ?? "");
  else if (node.type === "image") {
    if (node.attrs.alt) out.push(node.attrs.alt);
  } else for (const child of node.content ?? []) lines(child, out);
}

export default function (cadocs) {
  cadocs.export({
    label: { en: "export as plain text", fr: "exporter en texte brut" },
    extension: "txt",
    run(page) {
      const out = [page.title, ""];
      lines(page.doc, out);
      return out.join("\n").trimEnd() + "\n";
    },
  });
}
