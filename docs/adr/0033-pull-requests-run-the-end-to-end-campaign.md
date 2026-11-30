# ADR 0033: pull requests run the end-to-end campaign and the image

Status: accepted. Amends ADR 0031.

## Context

ADR 0031 left `e2e` and `image` on `main` only, "since no pull request runs them": a pull request learned of them after its merge. That happened with #58, whose `e2e` failed on `main` on 2026-11-29 at its first step, `tsc --noEmit -p e2e` (`passkeys.spec.ts`, a response typed `never`), and took #59 to fix. No ADR gave a reason to keep them off pull requests.

Measured on the runs of 2026-11-27 to 2026-11-30: `e2e` takes 5 to 6 minutes and `image` 3 to 4 on `main`, `rust` 4 to 6 on a pull request. The last 46 pull requests had 60 `ci.yml` runs, 56 of them finished, so 1.2 finished runs per pull request.

## Decision

`e2e` and `image` run on every pull request, with the same gate as `rust` and `web`: on a push to `main`, they run again only when the `tested` job finds a tree no pull request tested. A pull request run is successful only if `e2e` and `image` passed, so the check of ADR 0031 covers them unchanged. They need only `tested`, so they run beside `rust` and `web` instead of after them.

## Consequences

- A broken campaign, image or binary size fails the pull request instead of `main`.
- About 10 job minutes per finished pull request run instead of per merge: 12 per merged pull request against 10, and none on `main` for a tree its pull request tested.
- A pull request waits for its longest job, about 6 minutes, as it did for `rust`.
- A flaky end-to-end test now blocks a pull request until it is re-run.
- The limit of ADR 0031 now covers the campaign too: a change merged then reverted on `main` while a pull request was open merges a tree no run tested.
