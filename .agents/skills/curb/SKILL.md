---
name: curb
description: |
  Operate Curb, a local turn-spend watchdog for AI coding agents, over its CLI,
  local API, or as an embedded curb-core governor. Use when checking agent
  spend/status, configuring watch vs enforce policy, diagnosing why a session
  can't be stopped, adding a provider adapter, or embedding curb-core's
  GovernorEngine in another runtime (e.g. Olympus). Trigger phrases: "Curb",
  "turn spend", "agent watchdog", "runaway agent", "curb status", "curb
  watch", "GovernorEngine", "sealed termination target".
---

# Curb

Curb is a local watchdog that answers one question: how many tokens has each
AI coding agent on this machine spent since the operator last typed something?
Read `VISION.md` before changing product scope, `AGENTS.md` before touching
gates or the termination-boundary invariant, and `docs/product-principles.md`
for the deeper doctrine. This skill is the agent-facing map of the CLI,
provider adapters, and the governor embedding contract — it does not
duplicate those files.

## The Signal: Turn Spend, Not Wall Clock

The canonical risk measure is **fresh turn spend** — uncached input +
cache-creation + output + reasoning tokens since the last human message —
not runtime duration. An agent can idle for hours spending nothing, or burn a
budget in one autonomous loop; wall-clock time is supporting evidence only,
never the primary signal. Every session carries `turn_tokens`, a
`working`/`idle` state, and an `alert` level (`ok`, `warn`, `kill`).

## Watch vs Enforce

Three modes, two practical postures:

- **Visibility** and **Alert** ("watch") — detect, record, notify. Never
  terminate a process, no matter how far over the kill line a session runs.
- **Enforcement** ("enforce") — everything watch does, plus: after a
  correlated live worker crosses the kill line and a grace period elapses,
  Curb may stop it.

Enforcement is a privilege, not a default. A "kill threshold crossed but
cannot stop" state is a *successful* safety outcome when the process is
uncorrelated, watch-only (e.g. a desktop app root), acknowledged, or the mode
isn't enforcement — the UI/CLI must show that state, not hide it.

## The Sealed-Termination-Target Invariant

This is the one invariant that must never regress: **termination APIs never
accept a bare PID or integer.** The only path to stopping a process is a
sealed `TerminationTarget` built from PID *plus* process start time, owner,
and executable/app identity, revalidated immediately before the stop. OS-level
kill mechanics (`SIGTERM`/`SIGKILL`/`taskkill`, `libc::kill`, `nix::signal`)
are isolated to `curb-core/src/platform/termination.rs` — nowhere else in the
production tree may call them directly. `scripts/check-termination-boundary.sh`
enforces this statically (also run inside `scripts/validate.sh`); if you add a
new stop/kill/terminate-shaped function, expect it to reject a bare PID or
integer parameter and any OS-kill pattern outside that one file.

Desktop app roots (Codex Desktop, Claude Desktop) are watch-only by design —
enforcement targets only correlated worker/CLI processes, never the app root.

## Provider Adapters

Curb meters turn spend from local, metadata-only sources — never prompt,
response, screenshot, keystroke, or file content:

- **Codex** — `~/.codex/sessions` (live) and `~/.codex/archived_sessions`.
- **Claude Code** — `~/.claude/projects`.
- **Pi** — `~/.pi/agent/sessions` (JSONL).
- **OpenCode** — `~/.local/share/opencode/opencode.db` (SQLite; reads
  `message.data` JSON scalar fields only — role, provider/model, tokens,
  timing, session/project id — never `part.data` content-bearing keys).

Each adapter lives behind `curb-core/src/usage/{codex,claude,pi,opencode}.rs`
so provider-specific parsing (and any content-bearing fields it must ignore)
stays out of the shared scan loop. A new provider adapter is chosen from local
source evidence (a stable metadata-only ledger proving token spend), not brand
positioning — see `docs/provider-adapter-research.md` for the evaluation
method and the current accepted/rejected candidates (Antigravity CLI and Grok
CLI were rejected: their local stores are content-bearing, not metadata-only
token ledgers).

## CLI Surface

Normal product flow:

```sh
curb config              # show active config, policy, agents, ledger path
curb config observe      # preset: record only
curb config reasonable   # preset: notify only, warn after 90m
curb config aggressive   # preset: enforcement, warn 30s / kill 60s (testing)
curb config set --mode enforcement --warn-after 2m --kill-after 4m --grace 30s
curb app                 # serve + open the embedded dashboard (normal UI entry)
curb serve               # same local API + dashboard, no browser open
curb serve --headless    # API/runtime only, no embedded UI
curb watch                # run the policy loop (alias: run, start)
curb watch --once         # one scan and exit
curb status               # current status from the Rust read model
curb runs --state attention   # sessions filtered by state
curb ack codex:session-id --extend 30m
curb usage --since 24h    # safest first command post-install; scans provider logs
curb tail                 # stream new local usage events
curb doctor                # local config + platform capability check
curb scan                  # print configured process matches once
curb validate-config <path>
```

Session states worth knowing when triaging: `active`, `warn`, `stop`,
`uncorrelated` (crossed a threshold, no live process matched), `watch-only`
(matched process isn't an enforcement target), `idle-high` (historically
expensive, not currently spending), `idle`.

Acknowledgement and action handles use usage session keys such as
`codex:session-id` — legacy ledger run ids are event metadata, not the action
handle.

## Embedding curb-core (Governor)

`curb-core` is published as the policy surface for embedders (Olympus is the
first consumer): `GovernorEngine`, `PolicySession`, `AgentTarget`,
`StopToken`, `Enforcer`, `StopResolution`. An embedder builds a
`PolicySession` per governable run, attaches an opaque `StopToken`, implements
`Enforcer` for its own stop primitive, and calls
`GovernorEngine::scan(...)` — Curb never inspects the token or the embedder's
run identity, only the policy state machine (thresholds, warning dedupe,
grace, terminated-session memory, ledger projection).

Certification is mandatory before an embedder ships against a new
`curb-core` version: use `curb_core::governor::certification` fixtures
(`CertificationFixture::olympus_like`) to prove `scan_started` does not stop
before grace and `scan_after_grace` delivers the original token to the
embedder's `stop`. The committed reference implementation is
`examples/olympus-governor-certification`:

```sh
cargo test --manifest-path examples/olympus-governor-certification/Cargo.toml
```

Any change to `GovernorEngine`, `PolicySession`, `AgentTarget`, `StopToken`,
`Enforcer`, `StopResolution`, or the certification fixture version is a policy
surface change — it must update `CHANGELOG.md` and either preserve the current
certification example or bump `CERTIFICATION_VERSION` with a replacement
oracle. See `docs/olympus-governor-integration.md` for the full field mapping
and the crates.io (`curb-core = "=0.1.0"`) / git-tag (`curb-core-vX.Y.Z`)
publish contract.

## Cold-Start Smoke

Before trusting a build or config change, run the read-only loop against real
local session data:

1. `curb validate-config <config>` — confirm the config loads and reports
   mode/agent count/ledger path.
2. `curb status --config <config>` — confirm it reports current mode and
   agent/session counts without error.
3. `curb watch --once --config <config>` — confirm one scan completes and
   writes to the configured ledger without any termination (visibility/alert
   modes never kill; this is your no-op safety proof).
4. `curb runs --config <config>` — confirm sessions surfaced by the scan are
   listed with a state.

Use `configs/curb.example.yaml` for a clean run, or a real per-user config at
`curb config path` for a live picture of this machine's agent sessions.

## Gate

```sh
scripts/validate.sh
```

Runs, in order: UI asset embed check, `cargo fmt --check`, `cargo clippy
--all-targets -- -D warnings`, `cargo test`, the backlog-006 demo dry-run, UI
typecheck/lint/test, and the fixture-backed dashboard browser smoke.
`scripts/check-termination-boundary.sh` and `scripts/check-fast.sh` are faster
focused checks worth running first during iteration; see `AGENTS.md` for the
full ladder.
