# Vendored: @misty-step/aesthetic law gate

`index.ts` and `invariants.ts` are byte-identical copies of
`misty-step/aesthetic`'s `law/` directory at tag **v0.25.0**.

## v0.25.0 refresh (2026-07-13)

The law sources remain byte-identical to v2.17.1; this refresh advances the
consumer pin across Aesthetic's documented version reset and keeps the gate
paired with Curb's v0.25.0 stylesheet.

## v2.17.1 refresh (2026-07-04)

Upstream PR [misty-step/aesthetic#17](https://github.com/misty-step/aesthetic/pull/17)
fixed a latent bug in `index.ts` that this vendored copy had inherited from
v2.16.0: `assertLaw`'s failure branch called `expect.fail(...)`, importing
`expect` from `@playwright/test` — but Playwright's `expect` has no `.fail()`
method (that's a Jest/Vitest API). Every real law violation threw a raw
`TypeError: expect.fail is not a function` instead of the intended named-offender
`Error` message (`✗ law violation: <invariant>\n  offenders:\n    ...`). The fix
drops the `expect` import (now `import type { Page } from '@playwright/test'`)
and replaces `expect.fail(...)` with `throw new Error(...)`. `invariants.ts` did
not change between v2.16.0 and v2.17.1 — only `index.ts` changed.

## Why vendored instead of a package dependency

The law gate is designed to be installed as `@misty-step/aesthetic` and
imported straight from `node_modules` (see the package's own
`law/README.md`), since it ships as `.ts` with no build step — Playwright's
test runner is supposed to transform it at require-time.

That works inside aesthetic's own repo (its `package.json` has no
`"type": "module"`, so Node treats it as CommonJS and Playwright's
require-time transform can patch it). It does **not** work in an ESM
consumer package (`"type": "module"`, as `curb-ui` is): Node's native loader
raises `Unknown file extension ".ts"` for the `node_modules` copy, and its
`--experimental-strip-types` flag explicitly refuses to strip types for
anything under `node_modules` ("Stripping types is currently unsupported for
files under node_modules"). Playwright's own TS transform does not reach
into `node_modules` either. Confirmed locally 2026-07-03 against
`@misty-step/aesthetic@v2.16.0` — reproducible with a plain
`npm install github:misty-step/aesthetic#v2.16.0` +
`import { assertLaw } from '@misty-step/aesthetic/law'` in any ESM package.

Vendoring the two files (same pattern this repo already uses for
`ui/src/aesthetic.css`) sidesteps the node_modules restriction: the files
live in the consumer's own source tree, so Playwright's transform applies
normally.

## Upgrading

Replace both files with the `law/` directory contents from the desired
`misty-step/aesthetic` tag, verbatim (no edits) — diff against upstream to
confirm. Update the version note here and in the CI job description.

## Reported upstream

This gap was a candidate fix for `@misty-step/aesthetic` backlog 015 (ship a
form of the law gate that actually works when installed into an ESM
consumer's `node_modules` — e.g. pre-compiled `.js` output alongside the
`.ts` source, or documentation steering consumers to vendor instead of
install). Upstream shipped a compiled ESM build in
[misty-step/aesthetic#17](https://github.com/misty-step/aesthetic/pull/17)
(v2.17.1), which may resolve the underlying `node_modules` restriction this
vendoring works around — worth a follow-up spike to check whether curb can
drop the vendored copy entirely in favor of a package import. Not attempted
in this PR; scoped strictly to refreshing the vendored files to the current
upstream fix.
