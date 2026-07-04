# Changelog

All notable Curb changes that affect released packages or external embedders
must be recorded here. The `curb-core` policy surface is treated as public API
for orchestrator embedders.

## Unreleased

### Added

- Publish contract for `curb-core` as the canonical crates.io package with a
  matching `curb-core-vX.Y.Z` git tag fallback for self-hosted pins.
- `curb_core::governor::certification` fixtures for embedder tests that verify
  `PolicySession`, `StopToken`, and `Enforcer` wiring across the governor grace
  lifecycle.
- OpenCode usage metering from `~/.local/share/opencode/opencode.db` via
  metadata-only SQLite JSON scalar reads.

### Policy Surface

- Initial `curb-core` policy surface for embedders:
  `GovernorEngine`, `PolicySession`, `AgentTarget`, `StopToken`, `Enforcer`,
  `StopResolution`, and certification fixture version
  `curb-core-policy-session-v1`.
