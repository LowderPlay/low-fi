# Low-fi

Low-fi plays personal Subsonic libraries on Android and desktop, primarily from Navidrome.
NEVER edit AGENTS.md without explicit permission.

## Ownership

Use Svelte 5, TypeScript and Vite. Follow Feature-Sliced Design in src/ (docs/architecture/frontend.md).
Import other slices only through lower-layer public APIs, e.g. widgets/player → features/queue. NEVER import sibling slices.
The player persists snapshots and queue occurrences in IndexedDB. Queue ordering in src/features/queue/ MUST work without Tauri or a server.
Rust owns Subsonic requests, credentials and media storage. Sync Tauri 2 commands with src/shared/api/. Kotlin and Media3 own Android playback and advance. Desktop uses HTML audio.
Design Android first. Provide visible gesture alternatives, e.g. Play next in track menus. Verify narrow screens and desktop keyboard access.

## Records

Read PRODUCT.md first. Use English only unless asked otherwise.
Keep the root README.md to a few short, simply formatted paragraphs on purpose and quick start, e.g. `pnpm tauri dev`. NEVER expand it or add internal details unless asked.
Group separate Markdown files by category under docs/. Link every category from docs/README.md, e.g. `[Architecture](architecture/)`.
Keep product decisions and listener benefits in PRODUCT.md, e.g. resuming a queue offline. Keep UI, UX and writing standards in docs/design/, e.g. gesture guidance in interaction.md. NEVER mix implementation details into either.
Document architecture, decisions and solutions by module or feature under docs/architecture/. Subdivide as needed. Update affected Markdown with implementation changes, e.g. playback.md when playback ownership changes.
Keep plans, workflow decisions, audits, experiments, benchmarks, measurements and test results in docs/plan/. Split large efforts into dedicated directories, e.g. offline/plan.md and offline/findings.md.
Reserve docs/decisions/ for lasting constraints. Write one ADR per file with a sequential numeric prefix, e.g. 0001-playback-ownership.md. Include context, decision, rationale and consequences. NEVER overwrite a superseded decision. Link the original ADR to its replacement.

## Code

MUST minimize code and boilerplate while preserving features, performance, domain boundaries and separation of concerns. Prefer idiomatic reuse. NEVER extract a trivial one-use expression like `queue.length > 0` into a helper.
In Rust, MUST use idiomatic macros for repeated boilerplate, e.g. `#[derive(serde::Serialize)]` for command responses. NEVER add macro tooling solely to satisfy this rule.
Use short, precise names like `trackId` that make code readable without comments. NEVER use vague names like `data` or cryptic abbreviations like `tid` for a track ID.
Refactor before commenting. Explain only non-obvious constraints, e.g. duplicate tracks need distinct queue IDs. Document public APIs when requested or required.

Make ownership clear in the directory hierarchy. Prefer small feature modules like downloads. Split crowded directories by responsibility, e.g. src/widgets/player/model/ and src/widgets/player/ui/.
NEVER import another module’s internals. Use public APIs or extract shared code.
Apply domain-driven design. Keep business rules independent of frameworks, transport and storage. NEVER put persistence calls in queue ordering or queue policy in IndexedDB adapters.
Validate inputs and translate requests, responses and stored rows in adapters, e.g. src-tauri/src/server/.
Use domain types and invariants to make invalid states unrepresentable. Model lifecycles as explicit state machines wherever feasible, e.g. Pending → Fetching → Ready or Failed. NEVER encode lifecycle state with flags or detached variables.
Keep fixed rules in the domain. NEVER make them configurable or evict explicit downloads. Gate optional actions like sonic paths on capability.

## Compatibility

Regenerate contracts from source. NEVER hand-edit generated files.
Identify affected consumers and stored data, e.g. Tauri callers and saved IndexedDB queues. Before breaking compatibility, explain the impact and ask the user whether to migrate, provide another compatibility mechanism or accept the break. MUST wait for their decision.
NEVER add compatibility code or bump protocols without a concrete need for affected consumers. For unreleased changes confined to one checkout with no affected consumers or stored data, update both ends together, e.g. Rust commands and src/shared/api/.
Prefer one migration per worktree. Fold related unapplied changes together.

## Failures

Distinguish invalid input, invalid state, external failures and bugs. Map them consistently across boundaries, e.g. from Rust through Tauri to src/shared/api/. NEVER swallow failures or discard causes or diagnostic context.
Show only actionable messages like “Reconnect to download”. Keep other failures in internal logs. NEVER expose raw infrastructure errors or log secrets or signed URLs.
Log concise context at appropriate levels, e.g. WARN for timeouts. Deduplicate failures and suppress costly production debug logs.

## Checks

MUST follow project style. Install and configure these tools during setup and maintain root pnpm 11 scripts for Oxfmt, rustfmt, Oxlint, svelte-check and Clippy. Use `pnpm format`, `pnpm format:check` and `pnpm lint` (includes layer checks). NEVER bypass checks or rely on editor settings alone.
MUST test every new feature through real use cases and failures. Run focused checks across affected layers and assert observable outcomes, e.g. partial downloads stay unavailable after disconnect. Run `pnpm test` (tsx and node:test) and `cargo test --manifest-path src-tauri/Cargo.toml`. NEVER test internals or solely assert a deleted feature stays absent. Remove obsolete tests.
See docs/plan/build.md for builds and tests/README.md for the fixture. Record results in docs/plan/validation.md.
MUST reuse existing libraries when they meet the need without unnecessary overhead, e.g. idb-keyval for IndexedDB snapshots. If the need or library choice is unclear, explain the trade-offs and ask the user to choose. NEVER add the dependency while awaiting a decision.
Prefer lightweight maintained dependencies. NEVER add unmaintained ones. Flag existing ones, update touched packages, remove unused ones and sync pnpm-lock.yaml and src-tauri/Cargo.lock.
Ignore build output, dependencies, secrets, IDE and OS files in .gitignore, e.g. target/, node_modules/, .env, .idea/ and .DS_Store. NEVER commit these artifacts or local settings.
MUST use Conventional Commits. Use only established scopes or omit scope, e.g. `docs: map offline playback states`.
