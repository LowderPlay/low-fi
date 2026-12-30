# Low-fi

Low-fi plays personal Subsonic libraries on Android and desktop, with Navidrome as the primary server.
Use Svelte for adaptive views, Rust for shared behavior and Tauri for platform integration.
This checkout starts with design research. No build, lint, formatting or test commands are verified.
NEVER edit AGENTS.md without an explicit request.

## Project records

Write in English. Keep README.md short. Link categories from docs/README.md.
Update relevant docs with changes, e.g. docs/architecture/discovery.md for recommendation fallbacks and docs/design/ for player interactions.
Keep experiments and test results in docs/plan/, e.g. offline.md.
Reserve sequential docs/decisions/ ADRs for lasting constraints, e.g. 0001-playback-ownership.md. Include context, decision, rationale, consequences and supersession links.

## Boundaries

Prefer small feature modules with public APIs, e.g. queue and downloads. NEVER reach into another module's internals.
Keep domain rules independent of frameworks, transport and storage. Validate server responses in adapters. Queue ordering MUST work without Tauri or a server.
Model exclusive states with types, e.g. Pending → Fetching → Ready or Failed. Keep explicit downloads safe from cache eviction.
Gate optional actions on capability, e.g. hide sonic paths on unsupported servers.
Regenerate generated contracts from source. Change unreleased consumers together. Avoid speculative compatibility layers and version bumps. Fold related unapplied schema changes into one migration.
Prefer precise names like trackId, minimal code and idiomatic reuse. Explain non-obvious constraints only, e.g. why queue entries need identities separate from tracks.
Distinguish invalid input, invalid state, external failures and bugs. Preserve causes. Show actionable messages like “Reconnect to download”. NEVER log credentials or signed stream URLs. Deduplicate repeated network failures.

## Checks

Design for Android first. Provide visible alternatives to gestures, e.g. Play next in the track menu. Verify narrow screens and desktop keyboard access.
During implementation setup, configure the selected formatter and linter, expose scripts and record verified commands. Prefer maintained dependencies. Keep lockfiles synchronized and remove unused packages.
MUST test observable behavior and failure paths across affected layers, e.g. disconnect mid-download and verify the partial track stays unavailable. Avoid tests of internals. Remove obsolete tests with deleted features.
MUST use Conventional Commits with established scopes only, e.g. `docs: map offline playback states`.
