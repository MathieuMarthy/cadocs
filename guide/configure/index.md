# Configure

This section is for whoever runs the server. At its end, cadocs answers at the right address, sends mail, lets people log in through your identity provider, and keeps its files where you want.

cadocs reads its settings from environment variables only, at start. There is no file to edit and no setting in the interface that overrides them.

## Set a variable

With Docker Compose, add it under `environment:` in `compose.yaml`, then recreate the container:

```yaml
    environment:
      CADOCS_PUBLIC_URL: https://wiki.example.org
      CADOCS_MAX_UPLOAD_MB: "50"
```

```sh
docker compose up -d
```

With the binary, add a line such as `CADOCS_MAX_UPLOAD_MB=50` to `/etc/cadocs.env`, then `sudo systemctl restart cadocs`.

A value cadocs cannot read stops it at start, and the log names the variable and why, for example:

```
Error: invalid CADOCS_PUBLIC_URL: "https://wiki.example.org/wiki"

Caused by:
    must not have a path
```

The commands, such as `cadocs test-mail`, read the same variables. Run them where the server's environment is: `docker compose exec cadocs cadocs <command>`, or as in [the binary's page](../install/binary).

## Pages

Most instances need the first one, many the next three, few the rest.

1. [Set the address and the port](./address): the one setting cadocs needs, and the proxy in front of it.
2. [Send mail](./mail): password recovery by mail, sign-up, second factor.
3. [Log in through a provider](./oidc): Keycloak, Authentik or another OpenID Connect provider.
4. [Store files in S3](./s3): attachments in a bucket instead of the data folder.
5. [Install plugins](./plugins): themes, page menu entries and blocks.
6. [Turn on plugin uploads](./uploads): the instance admin installs plugins from the admin screen, with no restart.
7. [Plugin catalogue](./catalogue): the plugins the project maintains, ready to install.
8. [All variables](./variables): every setting with its default, limits and timings included.
