// A progress bar, the example content block of docs/PLUGINS.md: `data` is `{ value }`, from 0 to
// 100, and `text` says it in words for wherever the plugin does not run.

export default function (cadocs) {
  const word = cadocs.lang === "fr" ? "avancement" : "progress";
  // French puts a narrow no-break space before `:` and `%`, so a line never breaks there.
  const percent = (value) => (cadocs.lang === "fr" ? `${value}\u202f%` : `${value}%`);
  const say = (value) => (cadocs.lang === "fr" ? `${word}\u202f: ` : `${word}: `) + percent(value);
  // `data` is whatever the document holds: another version, or a hand edit, may have written it.
  const valueOf = (data) => Math.min(100, Math.max(0, Math.round(Number(data?.value)) || 0));

  cadocs.block({
    kind: "bar",
    label: { en: "progress bar", fr: "barre d'avancement" },
    keywords: ["progress", "avancement", "percent"],
    create: () => ({ data: { value: 0 }, text: say(0) }),
    view({ dom, data, editable, set }) {
      const input = document.createElement("input");
      input.type = "range";
      input.min = "0";
      input.max = "100";
      input.step = "1";
      input.disabled = !editable;
      input.setAttribute("aria-label", word);
      const output = document.createElement("output");
      // The slider already tells its value to assistive tools.
      output.setAttribute("aria-hidden", "true");
      const draw = (value) => {
        input.value = String(value);
        output.textContent = percent(value);
      };
      input.addEventListener("input", () => (output.textContent = percent(input.value)));
      // Written once the hand lets go, so a drag is one change in the history.
      input.addEventListener("change", () => set({ value: Number(input.value) }, say(input.value)));
      // A wrapper of its own: `dom` is the app's, and shows the `text` again if the plugin goes.
      const block = document.createElement("div");
      block.className = "progress-block";
      block.append(input, output);
      dom.append(block);
      draw(valueOf(data));
      return { update: (next) => draw(valueOf(next)) };
    },
  });
}
