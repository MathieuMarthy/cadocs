# Page history

This page is for anyone who writes in cadocs. At its end, you read an earlier version of a page, see what changed since, and bring it back.

Reading the history needs only to read the page. Restoring needs the `editor` or `admin` role in the space.

## How revisions are kept

cadocs keeps a revision of a page once editing pauses for two minutes, and at least every ten minutes while people keep writing. There is nothing to save by hand. Every revision is kept for 30 days. After that, one per day remains. Whoever runs the server can change these times ([all variables](../configure/variables#content)).

## Read a revision

1. In the page's `more actions` menu, click `history`.
2. The list on the left shows each revision, the last first: its number, the title it had, when, and who wrote since the revision before. Past the first ones, click `more`.
3. Click a revision. Its content shows on the right, read-only.

A new page shows `no revision yet. one is kept once editing pauses.` until its first pause.

## Compare two revisions

With a revision open, pick another under `compare with`. The blocks added since that one show with a plain bar at their left, those taken out in red, struck through, with a dashed bar. `nothing` shows the revision alone again.

## Restore a revision

1. Open the revision.
2. Click `restore`, then `restore revision 3` to confirm.
3. `revision 3 restored` shows. The page has that title and content again, for everyone who has it open.

Restoring loses nothing: the content you replaced is kept as a revision first, and the restore is itself a change in the history, which you can undo by restoring the one before.
