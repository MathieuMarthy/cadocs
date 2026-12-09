# Set up the first account

This page is for whoever just started cadocs. At its end, you have the first account, which runs the instance, a workspace, a space and a first page.

You need the setup link the server logged at its start: [Docker](./docker) and [the binary](./binary) show where to read it. The link holds a code, so only someone who can read the log can create the first account. The code changes at each start of the server: use the link from the last start.

## Steps

1. Open the setup link in a browser. The `first run` form opens.
2. Fill in `name`, `email`, `password` (8 characters at least) and `workspace name`, then click `create workspace`.

   This account owns the workspace and is the instance admin. Everyone else comes in by invitation, or signs up when registration is open ([Configure](../configure/)).

3. You land in the workspace, which shows `no spaces yet`. Click `new space`, type a name such as `Handbook`, and press `Enter`. The space appears in the sidebar under `spaces`. Only workspace admins reach it until you give it a default role or grants ([spaces and access](../administer/spaces#choose-the-default-role)).
4. Click `new page` on the workspace's home, below `no pages yet`, or the `+` beside the space in the sidebar. The page opens, `untitled`: click that title, type yours, press `Enter`, then write the text.

The top bar shows `synced · 1 online`: the page is connected, and what you type reaches the server as you go. Everyone who opens the page edits the same text at the same time.

## When it fails

- The form asks for a `setup code`: the code of the link is from an earlier start. Read the last setup line of the log, and paste the part after `/setup/`.
- The setup link opens nothing: the address of the link is `CADOCS_PUBLIC_URL`. Open it from a machine that reaches that address, or set the variable to the address you use and restart.
- The page stays grey and the top bar shows `offline, retrying`: the browser cannot open the page's WebSocket. Behind a proxy, see [Put it behind a reverse proxy](./reverse-proxy).
- `create workspace` answers `forbidden`: the address in the browser's bar is not `CADOCS_PUBLIC_URL`, even if it reaches the same server. `http://127.0.0.1:3000` and `http://localhost:3000` are two addresses. Open the link exactly as the log shows it.
