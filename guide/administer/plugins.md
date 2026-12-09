# Offer content plugins

This page is for workspace admins. At its end, the members of your workspace can add the blocks of a content plugin to their pages, such as a progress bar.

A content plugin adds a kind of block to pages. The person who runs the server installs it ([install plugins](../configure/plugins)); you choose whether your workspace offers it. One comes with cadocs: `progress`, a progress bar from 0 to 100 %.

You need the `admin` or `owner` role in the workspace.

## Steps

1. In the sidebar, under `settings`, click `workspace`, then go to `plugins`. Every installed content plugin shows, with its id and version. `no content plugin is installed.` means the server has none: ask whoever runs it.
2. Tick `offer` beside the plugin.
3. `in my slash menu` shows beside it, ticked unless the plugin asks to start off. In a page, type `/` and the plugin's blocks show in the menu.

Each member finds the same list under `plugins` in the workspace settings, with only the offered plugins. A member who does not want a plugin's blocks in their slash menu unticks `in my slash menu`: they still see the blocks others added.

## Withdraw a plugin

Untick `offer`. Its blocks leave the slash menu of every member. Blocks already in pages stay, and show their text, such as `progress: 40%`, until the plugin is offered again, when they show as before. Offering it again resets each member's `in my slash menu` to the plugin's default.

## User plugins

Themes and page menu entries are user plugins: each person turns them on for themselves, in their account, under `plugins`. A workspace admin has nothing to do for them.
