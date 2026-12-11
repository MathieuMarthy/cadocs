# Back up and restore

This page is for whoever runs the server. At its end, cadocs writes a backup every night into a folder of your choice, and you know how to bring a backup back.

A backup holds the database, the attached files and the installed plugins. With [files in S3](../configure/s3), it holds the database and the plugins only: back up the bucket on the S3 side. A backup runs while cadocs serves, with no downtime. A restore needs cadocs stopped.

## Back up with Docker Compose

1. In the folder of `compose.yaml`, make a folder for backups, and give it to the user cadocs runs as:

   ```sh
   mkdir backup
   sudo chown 65532:65532 backup
   ```

   65532 is the user of the image on the named volume of the [quick start](../install/docker). If your data is a `./data` folder of your own instead, skip the `chown`: cadocs runs as you.

2. Mount it in the container, under `volumes:` of the service, and recreate it with `docker compose up -d`:

   ```yaml
       volumes:
         - cadocs-data:/data
         - ./backup:/backup
   ```

3. Take a backup into a folder named after the day:

   ```sh
   docker compose exec cadocs cadocs backup /backup/$(date +%F)
   ```

   cadocs prints where it wrote and how many files it copied, such as `backed up to /backup/2026-12-09: the database and 12 new files`. The folder holds `cadocs.db` and `files/`, and `plugins/` once a plugin is installed.

4. Run it every night. Add this line with `crontab -e`, with the path of your folder:

   ```
   0 3 * * * cd ~/cadocs && docker compose exec -T cadocs cadocs backup /backup/$(date +\%F)
   ```

   Backups pile up, one folder a day. The files belong to user 65532, so remove old folders with `sudo rm -r`.

Without the `chown` of step 1, the backup fails with `cannot create /backup/2026-12-09`, then `Permission denied`.

## Back up the binary

For an install as in [the binary's page](../install/binary), make the folder for the `cadocs` user, then run the command with the service's settings:

```sh
sudo install -d -o cadocs -g cadocs /srv/backups/cadocs
sudo -u cadocs sh -c 'set -a; . /etc/cadocs.env; CADOCS_DATA_DIR=/var/lib/cadocs cadocs backup /srv/backups/cadocs/$(date +%F)'
```

To run it every night, save this line as `/etc/cron.d/cadocs-backup`:

```
0 3 * * * cadocs sh -c 'set -a; . /etc/cadocs.env; CADOCS_DATA_DIR=/var/lib/cadocs /usr/local/bin/cadocs backup /srv/backups/cadocs/$(date +\%F)'
```

## Restore

A restore replaces all the data with the backup's: what changed since the backup is lost. Restore into an empty data folder: cadocs refuses one that holds a database.

With Docker Compose, from the folder of `compose.yaml`:

1. Stop cadocs and delete its volume. This deletes the current data:

   ```sh
   docker compose down -v
   ```

   With a `./data` folder instead of the volume, stop with `docker compose down`, move the folder away and make an empty one, so that it stays yours: `mv data data.old && mkdir data`.

2. Restore the backup of your choice, then start:

   ```sh
   docker compose run --rm cadocs restore /backup/2026-12-09
   docker compose up -d
   ```

   The restore prints `restored into /data: the database and 12 files`.

With the binary:

```sh
sudo systemctl stop cadocs
sudo mv /var/lib/cadocs /var/lib/cadocs.old
sudo install -d -o cadocs -g cadocs /var/lib/cadocs
sudo -u cadocs sh -c 'set -a; . /etc/cadocs.env; CADOCS_DATA_DIR=/var/lib/cadocs cadocs restore /srv/backups/cadocs/2026-12-09'
sudo systemctl start cadocs
```

People who had a page open while you restored keep their edits: their browser sends them again when it reconnects. To roll content back, ask them to close their tabs before you start cadocs again.

## When it fails

- `a backup and the data folder /data cannot hold each other`: the backup folder is inside the data folder, or holds it. Back up somewhere else.
- `/data already holds a database (cadocs.db): restore into an empty data folder`: the data folder is not empty. Delete the volume or move the folder, as in the steps.
- `is in use by another server`: cadocs still runs on that data folder. Stop it first.
- A restore of a backup from a newer cadocs is refused. Install that version first, as in [Upgrade](./upgrade).

## How backups work

<!--@include: ../../docs/OPERATIONS.md#backup-and-restore-->

## The data folder

<!--@include: ../../docs/OPERATIONS.md#data-folder-->
