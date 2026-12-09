# Invite people

This page is for workspace admins. At its end, the person you invited is a member of your workspace, with the role you chose.

You need the `admin` or `owner` role in the workspace. Whether cadocs mails the invitation depends on the server: with [mail](../configure/mail) set up it does, without it you send the link yourself. The `invitations` section says which, in its first line.

## Steps

1. In the sidebar, under `settings`, click `workspace`, then go to `invitations`.
2. Type the person's address in `email`. Once you type 3 characters, accounts of this server whose name or address match show below the field, under `people`: click one to take its address. Any other address works too.
3. Pick a `role`: `member`, or `admin` to let them run the workspace with you. You can change it once they joined ([members and their roles](./workspace#members-and-their-roles)).
4. Click `invite`. The `invitation link` shows, for this address, once. With mail, cadocs also sends it to the address. Without mail, copy it with the button beside it and send it to the person, by chat or mail of your own.

The invitation then shows in the list below the form, with its role and when it `expires`. A link works once, for 7 days.

## What the person sees

The link opens `join <workspace>`, with `invitation for <address>, as <role>.`

- Someone with no account types a `name` and a `password`, then clicks `join <workspace>`. Their account is made with the invited address, and they land in the workspace.
- Someone whose address has an account reads `this email has an account.` and clicks `log in`. Once logged in, they click `join <workspace>`.
- Someone logged in with another account reads that the invitation is for another account, and logs out first.

An account that holds the invited address, and proved it by a code sent by mail or through a [provider](../configure/oidc), also finds the invitation without the link: at the top of the sidebar, the workspace menu shows `1 invitation`, and a `join <workspace>` line to click, or the `decline` button beside it. On a server without mail, addresses are seldom proven, so send the link.

A new member reaches only the spaces whose default role lets them in, or that grant them access. If no space does, they see `no spaces yet`. Set a default role or a grant in each space they need ([spaces and access](./spaces#choose-the-default-role)).

## Revoke or resend

- To revoke an invitation, click the `×` button beside it in the list, `revoke`. Its link stops working at once.
- To resend one, invite the same address again. The new link replaces the old one, which stops working.

An invitation ends with its sender's right to invite: when the admin who sent it becomes a `member`, leaves, or is removed, disabled or deleted, its link stops working. Invite again from an admin account.

## When it fails

- The `email` field says `member`: that address already belongs to a member of the workspace.
- The person reads `this link is no longer valid.`: the link was used, replaced, revoked or expired, or its sender is no longer an admin. Invite again.
- The person reads `email taken` when joining: an account was made with that address after you invited it. They reload the page, which now asks them to `log in`.
- No mail arrives: look in the spam folder, then at [mail does not arrive](../operate/troubleshooting#mail-does-not-arrive). cadocs sends an address 3 messages at once, then one per 10 minutes: past that, the invitation is made, with no mail. The link still shows to you: send it yourself.
