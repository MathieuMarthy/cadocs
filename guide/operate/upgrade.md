# Upgrade

This page is for whoever runs the server. At its end, cadocs runs a newer release, with a backup to go back to.

Every release upgrades from any earlier one. The new release changes the database at its first start, and an older release cannot open it afterwards: the way back is the backup you take first. You need [backups set up](./backup).

## Upgrade with Docker Compose

1. Read what the release changes on the [releases page](https://github.com/MathieuMarthy/cadocs/releases).

2. Take a backup, from the folder of `compose.yaml`:

   ```sh
   docker compose exec cadocs cadocs backup /backup/before-upgrade
   ```

3. Pull the new image and recreate the container:

   ```sh
   docker compose pull
   docker compose up -d
   ```

   Docker prints `Container cadocs-cadocs-1 Recreated`, then `Started`.

4. Check the log. It ends with `listening`, and the footer of the login screen shows the new version, such as `agpl-3.0 · 0.3.2`.

With `image: ghcr.io/mathieumarthy/cadocs:latest`, each `pull` takes the newest release. To choose when you upgrade, name a version instead, such as `ghcr.io/mathieumarthy/cadocs:0.3.2`, and change it in step 3.

## Upgrade the binary

1. Take a backup, as in [Back up the binary](./backup#back-up-the-binary).
2. Download and check the new archive, and install it, as in steps 1 and 2 of [Run the release binary](../install/binary).
3. Restart the service and read its log:

   ```sh
   sudo systemctl restart cadocs
   journalctl -u cadocs -n 5
   ```

## After the upgrade

The commands, such as `cadocs backup`, refuse a database the server has not upgraded yet: run them once the server has started.

A browser that has a page open keeps working. If the release changes what pages can hold, the page says `cadocs was updated since this tab opened. reload to edit this page.` Reloading the tab is enough.

## Go back

There is no downgrade: an older release refuses the upgraded database, and its log ends with an error such as this one, whose number varies:

```
Error: migration error: migration 13 was previously applied but is missing in the resolved migrations
```

To go back, put the previous version back in `compose.yaml` or `/usr/local/bin`, then restore the backup of step 2 as in [Restore](./backup#restore). What changed since that backup is lost.

## Reference

<!--@include: ../../docs/OPERATIONS.md#upgrades-->
