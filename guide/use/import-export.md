# Import and export

This page is for anyone who writes in cadocs. At its end, you bring Markdown files in as pages, and take a page out as Markdown, with its images and files if you want them.

Exporting needs only to read the page. Importing needs the `editor` or `admin` role in the space.

## Export a page

In the page's `more actions` menu:

- `export as markdown` downloads `<title>.md`. Its links to other pages and to files are full addresses of this server, which work for those who can open them.
- `export with attachments` downloads `<title>.zip`: the same Markdown at its root, and each image and file of the page under `attachments/`, linked from it.

The export starts with the title as a `#` heading. Subpages are not part of it: export each one.

## Import one Markdown file

1. Hover the space in the tree, open its `more actions` menu and click `import markdown`.
2. Pick a `.md` file, or a `.zip` that holds one `.md` file with its images.
3. The new page opens, last at the root of the space.

Its title is the file's first `#` heading, taken out of the text, or else the file's name. The file must be UTF-8. In a zip, images and files the Markdown links to become attachments of the page. A link to a page or file of this server becomes a page link, image or file again, so a page exported with its attachments comes back whole.

## Import a tree of pages

A zip of Markdown files and folders becomes a tree of pages:

```
Handbook.md
Handbook/
  Onboarding.md
  Onboarding/
    First week.md
  Tools.md
Meeting notes.md
```

Each `.md` file is a page. What a folder holds goes under the file of the same name beside it, and a folder with no such file becomes an empty page named after it. Pages at one level are in the order of their names. Links between the files become page links, and links to other files of the zip become attachments.

1. Hover the space, open its `more actions` menu and click `import a zip of pages`.
2. Under `zip of markdown files`, pick the zip.
3. Under `import under`, keep `the root of Handbook`, or pick a page, then a `subpage` of it, to go deeper.
4. Click `import`. `importing…` shows while it runs, then `5 pages imported`.

If it fails, `the import failed:` is followed by the file at fault and why, as in `the import failed: B.md: not_utf8` for a file that is not UTF-8. None of its pages stay in the tree: they are in the trash.

## Limits

These are the defaults. Whoever runs the server can raise the sizes ([all variables](../configure/variables#content)).

- A file or zip up to 100 MB, and a zip that unpacks to no more. A page's Markdown up to 2 MB, each image or file up to 25 MB.
- A tree import holds up to 1000 pages, 5000 entries (files and folders) and 100 levels of folders.
- Zip entries are stored or deflated. Another compression gets `compression is not supported, use deflate`.
- A zip given to `import markdown` with several `.md` files gets `several markdown files: import a zip of pages instead`.
