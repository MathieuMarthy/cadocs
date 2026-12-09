# When things fail

This page is for whoever runs the server and watches it. At its end, a monitor tells you when cadocs cannot store edits, and you know what people see when a part fails.

## Watch `/health`

cadocs answers `GET /health` with `200` while it can write its data, and `503` while it cannot. Point your monitor, or your orchestrator's health check, at it from outside the container, as the image has no shell to run one inside:

```sh
curl -s -o /dev/null -w '%{http_code}\n' http://127.0.0.1:3000/health
```

You see `200`. On `503`, look at the disk first: `df -h` on the data folder.

## What people see

- `storage failing, retrying` in the top bar of a page: cadocs cannot save. Edits wait in memory and in the browsers, and are saved once the disk works again. A crash or restart in that state loses what no browser still holds, so free space before restarting.
- `offline, retrying`: the browser cannot reach cadocs, or the proxy blocks the WebSocket. See [Fix a problem](./troubleshooting).
- An upload that fails with `500`: the disk is full, or S3 does not answer. Nothing is kept of it.

## Every failure

<!--@include: ../../docs/OPERATIONS.md#failure-behaviour-->
