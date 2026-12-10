# Built-in plugins

This page is for developers and for whoever runs the server. It lists the plugins every cadocs binary carries, which serve with no step, and where to read their source as examples.

<!--@include: ../../docs/PLUGINS.md#built-in-plugins-->

Their source is in [`crates/cadocs-server/plugins/`](https://github.com/MathieuMarthy/cadocs/tree/main/crates/cadocs-server/plugins). To change one on your server, copy its folder into `data/plugins/`, give it a higher version, in its folder name and its `plugin.json`, and restart ([install plugins](../configure/plugins)).
