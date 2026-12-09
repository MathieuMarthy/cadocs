# Write a theme

This page is for developers. At its end, a theme of yours changes the colours and the page width of cadocs, in light and dark, for each person who turns it on.

A theme is a `user` plugin with a stylesheet and no module. You need a test server and the steps of [write a plugin](./write).

## Steps

1. Make the folder `data/plugins/wide-blue/1.0.0/` and its `plugin.json`:

   ```json
   {
     "id": "wide-blue",
     "version": "1.0.0",
     "family": "user",
     "api": 1,
     "name": { "en": "wide blue theme", "fr": "thème bleu large" },
     "css": "theme.css"
   }
   ```

2. Write `theme.css` beside it. It sets the app's tokens again on `:root`: a blue accent in place of the orange, its highlight, and pages 960 pixels wide in place of 700.

   ```css
   /* A blue accent, and pages wider than the default 700px. */
   :root {
     --accent: light-dark(#2563eb, #4d7cff);
     --accent-text: light-dark(#1d4ed8, #8fb0ff);
     --mark: light-dark(#d6e2ff, #1b2a4f);
     --measure: 960px;
   }
   ```

   `--accent-text` is text, so it keeps 4.5:1 against `--bg` and `--panel`: here 6.1:1 and 5.6:1 in light, 9.0:1 and 8.5:1 in dark. The tokens, with their default values, are in [`web/src/tokens.css`](https://github.com/MathieuMarthy/cadocs/blob/main/web/src/tokens.css).

3. Restart the server. In your account, under `plugins`, tick `use wide blue theme`, then reload the page. The accent turns from orange to blue, and pages widen. In dark, the theme takes the second colour of each `light-dark()`.

## Rules for a theme

<!--@include: ../../docs/PLUGINS.md#a-theme-->

The built-in `sepia` theme is a longer example: it changes every colour ([built-in plugins](./built-in)).
