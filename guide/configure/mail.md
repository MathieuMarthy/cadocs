# Send mail

This page is for whoever runs the server. At its end, cadocs sends mail through your relay: people reset their own password, sign up with a code sent to their address, and may turn on a second factor by mail.

You need an SMTP relay that accepts mail from the server: the one of your mail provider, or a Postfix beside cadocs. Note its host name, its port, whether it wants TLS from the first byte or `STARTTLS`, and the login it asks for, if any. You also need a sender address the relay may send from, such as `wiki@example.org`.

Without mail, cadocs works as well: people come in by invitation, and an instance admin makes reset links.

## Steps

1. Set the relay, the sender, and the login if the relay asks for one. For a provider's relay on port 587 with `STARTTLS`:

   ```yaml
       environment:
         CADOCS_SMTP_HOST: smtp.example.org
         CADOCS_SMTP_FROM: Team wiki <wiki@example.org>
         CADOCS_SMTP_USERNAME: wiki@example.org
         CADOCS_SMTP_PASSWORD: the-password
   ```

   For a relay on port 465, add `CADOCS_SMTP_TLS: tls`. For a Postfix on the same Docker network, `CADOCS_SMTP_HOST: postfix` and `CADOCS_SMTP_TLS: none`, with no login. The port follows `CADOCS_SMTP_TLS`: 587, 465, or 25 with `none`. For a relay on another port, add `CADOCS_SMTP_PORT`, such as `CADOCS_SMTP_PORT: "1025"`.

2. Restart cadocs. The log shows that the relay answers:

   ```
   INFO cadocs: the mail relay smtp.example.org:587 answers
   ```

3. Send yourself a test message:

   ```sh
   docker compose exec cadocs cadocs test-mail you@example.org
   ```

   cadocs prints what the relay said, such as `smtp.example.org:587 took a message for you@example.org`. A message titled `cadocs test message` reaches your inbox.

4. Open the login screen. It now shows `forgot your password?` and `create an account`.

Anyone can now make an account with an address they can read mail at. It belongs to no workspace until someone invites them, but by default they can create their own workspace and upload to it. To let only instance admins create workspaces, set `CADOCS_WORKSPACE_CREATION: admins`, and bound each workspace's files with `CADOCS_WORKSPACE_QUOTA_MB`. To keep mail for recovery alone, set `CADOCS_REGISTRATION: closed`.

## When it fails

- `STARTTLS is not supported on this server`: the relay speaks plain text on that port. Use its TLS port with `CADOCS_SMTP_TLS: tls`, or, for a relay on the same host or a private network, `CADOCS_SMTP_TLS: none`.
- `Connection refused`: nothing listens at that host and port. Check `CADOCS_SMTP_PORT`, and that the relay accepts connections from the server.
- At start, `the mail relay ... cannot be used for now`, followed by the reason: cadocs starts anyway, and each message fails until the relay answers. `test-mail` gives the same reason at once.
- `mail is off: set CADOCS_SMTP_HOST and CADOCS_SMTP_FROM`: `test-mail` ran without the server's settings. Run it inside the container, or with the service's environment file.
- A message is accepted but never arrives: look in the spam folder, then at the relay's own log. cadocs keeps no copy and does not try again.

## How mail works

<!--@include: ../../docs/OPERATIONS.md#mail-->
