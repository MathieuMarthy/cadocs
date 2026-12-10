# Write together

This page is for anyone who writes in cadocs. At its end, you know who else is on a page, where they type, and what the line beside the page's title says about your connection.

There is nothing to set up and no save button. Everyone who opens a page edits the same text, and each change reaches the others as it is typed.

## Who is here

On a page someone else has open too, the top bar shows a letter for each person on it, you included. Hover a letter to read the name. Each person shows in one of three colors, the one the others on the page use least.

A person who writes shows as a caret in their color with their name above it, and what they select shows in the same color. Their changes appear at their caret as they type. Two people can type in the same paragraph: neither loses what they wrote.

## The status line

The top bar says how the page is connected:

| You see | It means |
| --- | --- |
| `connecting…`, then `syncing…` | The page is opening. |
| `synced · 2 online` | The page is connected, and changes go both ways as they are typed. The number counts the open tabs on the page, yours included. |
| `synced · 1 online · read only` | Your role is `viewer` or `commenter`: you read, and others' changes still arrive. |
| `offline, retrying` | The connection dropped. You can keep typing: your changes stay in the tab and go out when it comes back. Closing the tab before that loses them. |
| `role changed, reconnecting` | Someone changed your role in the space. The page opens again with the new one. |
| `storage failing, retrying` | The server could not save. Keep the tab open: it sends again. |
| `rejected by the server` | The server refused a change, such as a paste over its size limit. Undo it. If the line stays, copy what you wrote, then reload. |

## When the page asks for a reload

- `cadocs was updated since this tab opened. reload to edit this page.` The server runs a new release. Click `reload`.
- `this page holds content this version cannot show. reload to edit it.` Someone wrote with a newer release, or with a plugin this tab lacks. Click `reload`.

Until you reload, the page shows what it had, and nothing you type there is sent.

## When the page goes

- `access revoked`: you can no longer read the page's space.
- `page deleted`: someone moved the page, or one above it, to the trash. `open the parent page` leads back up the tree.

If `offline, retrying` stays while the rest of cadocs works, the server's proxy may not pass WebSockets: tell whoever runs it ([troubleshooting](../operate/troubleshooting)).
