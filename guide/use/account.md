# Your account

This page is for anyone with an account. At its end, you have changed your name, email or password, added a second factor or a passkey, and set the language and theme you want.

Click your name at the bottom of the sidebar, then `account`. The account screen has a section for each of `profile`, `login and security`, `preferences`, `notifications`, `plugins` and `delete account`. `Ctrl+Alt+S` (`⌘⌥S` on a Mac) opens it from anywhere.

## Your name

Under `profile`, change `name`, then click `save`. Others see it in the members list, on your caret, comments and mentions.

## Email and password

Under `login and security`, in `email and password`:

1. Type a new `email`, or a `new password`, or both.
2. Type your `current password`.
3. Click `save`. `saved` confirms. A new password logs you out of your other devices.

When the server sends mail, a new email waits for a code: `a code is on its way to` the new address. Type it under `code`, then click `change email`. Until then, you log in with the old one.

Forgot your password? On the login screen, `forgot your password?` mails you a link, or tells you to ask an administrator for one ([manage accounts](../administer/accounts#give-someone-a-way-back-in)).

## A second factor

A second factor asks for a code after your password, so a stolen password is not enough. There are two, and you can turn on both.

**A code by mail**, offered when the server sends mail. Under `second factor`, click `turn on`, type the code mailed to you, then `turn on`. Each login then mails you a code. `turn off`, with your current password, ends it.

**An authenticator app** on your phone, such as one that shows six-digit codes:

1. Under `authenticator app`, type your `current password`, then click `set up`.
2. Scan the QR code with the app, or type the key into it.
3. Type the code the app shows under `code from the app`, then click `turn on`.
4. Ten recovery codes show, only now. Click `copy the codes` and keep them somewhere safe, then click `done`.

Each login then asks for the app's code, or one of the recovery codes, each of which works once. With both factors on, a login asks for the app's code. `new recovery codes` replaces the ten, and `turn off` ends the app's codes, each with your current password.

Lost the phone and the recovery codes? Ask whoever runs the server to turn the app off for you ([troubleshooting](../operate/troubleshooting#someone-lost-their-authenticator-app)). A reset link from an instance admin does not turn it off.

## Passkeys

A passkey logs you in with the lock of your device, such as a fingerprint or a PIN, with no password and no code.

1. Under `passkeys`, type a name for it, such as `laptop`, under `name of the new passkey`.
2. Type your `current password`, then click `add a passkey`.
3. Your browser or device asks you to confirm. The passkey shows in the list, with when it was added and last used.

On the login screen, click `use a passkey`. Rename or remove one in the list. Passkeys need the server on HTTPS, or on `localhost`, under a domain name: on an IP address the screen says `passkeys need a domain name, such as localhost, not an IP address`. A new password set by a reset link removes your passkeys and unlinks your providers: add and link them again.

## Single sign-on

When the server lets people log in through a provider, `single sign-on` lists it. Type your `current password`, then click `link`: after a login at the provider, it says `linked: you can log in with it from now on.` `unlink` takes it back. A login through the provider asks for the provider's own factors, not cadocs'.

## Language and theme

Under `preferences`:

- `language` sets the interface's language: `same as the browser`, `english` or `français`. Click `save`. It follows your account to every device.
- `theme` is `auto`, which follows your system, `light` or `dark`. It applies at once, to this browser only. The theme button of your name's menu switches it too.

## Plugins

Under `plugins`, turn on with `use` the plugins whoever runs the server installed for you: themes, exports and buttons. A change applies the next time the app loads.

## Delete your account

Under `delete account`, type your `current password`, then click `delete account`. It cannot be undone. What you wrote stays, with no author. If you are the last owner of a workspace, give another member the `owner` role first, or delete the workspace. The last instance admin cannot delete their account either: make another one first ([manage accounts](../administer/accounts#make-another-instance-admin)).
