# End-to-end tests

## Goal

Exercise the released `lsp-cli` binary against every supported language, every compatible
supported LSP server, and every top-level subcommand. Keep the suite useful both as a fast pull
request check and as an exhaustive compatibility check.

The tests validate user-visible behavior: exit status, stdout, stderr, filesystem effects, server
lifecycle, and semantically relevant LSP results. They do not depend on private Rust APIs.

## Scope

"Supported" means **detectable support**: real-server tests cover every filetype ID that has a
detection rule (a non-empty `extensions` or `patterns` list), every LSP config compatible with
those filetypes, and every resulting compatible language/server pair. A filetype configuration
with no detection rule is a configuration catalog entry only — it cannot drive a project-based E2E
test, so those entries are covered separately by parsing/catalog consistency checks, not real
queries.

The current inventory (detectable filetypes, relevant servers, compatible pairs) is derived
directly from the pinned `lsp-cli-data` submodule revision and drifts as that data changes; treat
`server-support/` (one YAML file per language ID) and `server-support/suite.yaml`
(`schema-version`, `coverage: complete`) as the source of truth for current counts rather than any
number written here.

Open product question (not yet decided): the full data catalog has more configured filetypes than
detectable ones. Whether "supported" should eventually mean every configured filetype (which would
require adding detection rules, test projects, and provisioning for the currently inactive catalog
entries) is a product-policy call, not an implementation fact.

## Non-goals

- Do not run a Cartesian product of every language, server, command, and option. Only configured
  language/server relationships are meaningful.
- Do not require a server to implement an optional LSP capability.
- Do not put language-specific parsing or source-code knowledge into production `lsp-cli` code.
- Do not make tracked playground files writable test state.
- Do not add a Rust dependency without explicit permission. The Linux harness uses the `nix`
  crate's safe process APIs; the same version is also used by `command-group`.

## Local dev environment

The real-server E2E targets (`test-e2e` and `test-e2e-smoke`) automatically install pinned Go,
Java, Node.js, .NET, Zig, Ruby, Nix, Lua, and LuaRocks
runtimes. Verified archives are cached under `.env/downloads/`, and immutable versioned
installations are cached under `.env/installations/`. Each test run builds its installer `PATH`
directly from those installations; it does not create an aggregate bin directory. The complete
managed environment supports Ubuntu 22.04 and 24.04 on x86-64; Ruby's upstream binary distribution
is the limiting dependency.

Java 21 remains the default `java`. JDTLS explicitly resolves the managed `java25` alias,
which the harness stages as `java` only inside its isolated cases. The Java 25 installation
exposes only that alias, so its other executables cannot replace default tools on the installer
`PATH`. This keeps LTeX 16 compatible with Java 21 while allowing current JDTLS to start.
The extra pinned JDK uses the same checksum validation and versioned cache as other runtimes.
When automatic setup is disabled, JDTLS cases require a Java 25 executable named `java25`
on the supplied `PATH` in addition to the default `java` used by other servers.

Lua 5.4 is compiled once from its checksum-pinned upstream source, including development headers
and a position-independent static library for native rocks. The LuaRocks launcher runs the pinned
upstream source with that interpreter and relocates with the runtime cache. Nix uses an official
static binary; Nil can query its builtins without installing a system-wide store or daemon.

Rust/Cargo, a C toolchain (including `ar`), Make, CMake, pkg-config, Bash, curl, `tar`, `xz`,
`unzip`, checksum utilities, Git, Python with pip/venv, Perl, and basic
system utilities remain host prerequisites. Set `E2E_AUTO_DOWNLOAD=0` to disable automatic setup
for an offline run which already supplies every required runtime on `PATH`. Normal tests never
remove completed downloads or installations, including versions no longer selected. Run
`make clean-e2e-dependencies` to remove the entire project-local `.env/` cache; it cannot be
recovered without downloading and extracting the runtimes again. Installations created by the old
shell bootstrap directly under `.env/` are ignored and remain there until the same cleanup target
is run.

Real-server contexts keep `HOME` isolated but preserve the host `CARGO_HOME`, `RUSTUP_HOME`, and an
explicit `RUSTUP_TOOLCHAIN` for Cargo package installation. When either home variable is unset, an
existing `.cargo` or `.rustup` directory under the original host home is used. The harness carries
this state through installer-specific variables which `lsp-cli` translates only for the Cargo
subprocess; Cargo and ambient server executables are not added to the server runtime `PATH`.

The harness always stages the intrinsic npm and NuGet runtimes (`node` and `dotnet`) in each
isolated server environment. Nil and LuaRocks cases explicitly declare the managed `nix` and
`lua` executables as runtime programs. To reproduce one pair locally, use the same public selector as CI:

```sh
make test-e2e CASE=yaml/yamlls
```

The harness resolves those programs from the managed runtimes and stages them in its isolated
server directory. A server's explicit manifest `host-programs` entry overrides a runtime default
with the same name. The process `PATH` remains isolated; unrelated host executables are not made
visible to downloaded servers.

See [process cleanup](ProcessCleanup.md) for descendant supervision and failure retention.

## Test projects (playgrounds)

Real-server cases use small, committed multi-file projects under `playground/`; see
`playground/README.md` for the per-project layout and manual reproduction commands. Where the
language permits, every source-language project should contain:

- one stable workspace symbol;
- functions and methods;
- a declaration separated from its definition;
- references from more than one file;
- a caller and callee chain;
- types and fields;
- a file whose formatting can be made deterministically incorrect;
- a deterministic source mutation that produces one diagnostic.

Prefer equivalent domain concepts and symbol names across projects when natural. Do not force a
language into constructs it does not support merely to make fixtures textually identical.

Filetype IDs that describe workspace/module metadata rather than a source language (e.g.
`gomod`/`gowork`) use minimal detection-only fixtures: they cover detection, file listing, server
selection, initialization, and lifecycle, but cannot independently provide meaningful symbol or
call-hierarchy assertions.

Tests securely create randomized sandboxes with the `tempfile` crate under the user's
`XDG_RUNTIME_DIR`, `XDG_CACHE_HOME`, or `$HOME/.cache`, in that order, then copy a project there
before formatting it or introducing diagnostics. Real test state must not use the ambient system
`/tmp`. This keeps the repository clean, avoids uncontrolled parent root markers, keeps Unix socket
paths short, and allows safe parallel execution.

Committed playgrounds (vs. generating every project during test setup) trade "each language
fixture must evolve with its toolchain and server ecosystem" for "humans can reproduce failures
with the same projects" — keep using committed projects for the baseline fixtures.

## Coverage model

`lsp-cli`'s canonical top-level subcommands are factored by responsibility instead of multiplying
all commands by all language/server pairs:

| Scope | Subcommands | Required coverage |
|---|---|---|
| Global CLI | `commands`, `languages`, `servers`, `completion`, `agent-skill`, `update` | Focused binary-level cases, independent of real servers |
| Detection and filesystem | `detect`, `list-files` | Every detectable filetype ID |
| LSP requests | `server-capabilities`, `diagnostics`, `format`, `grep`, `list-symbols`, `list-functions`, `references`, `callers`, `callees`, `definition`, `declaration`, `build-index` | Every compatible language/server pair, capability-aware |
| Process lifecycle | `run`, `daemon`, `stop`, `stop-all` | Every distinct relevant server where applicable, with grouped lifecycle scenarios |

### Capability-aware expectations

For each compatible pair, first record or inspect the server's initialized capabilities. A command
passes if it either:

- succeeds and returns the expected semantic result; or
- returns the documented, user-facing unsupported-capability error when the server does not
  advertise the required capability.

Capability advertisement is not enough by itself: when a server advertises a capability, exercise
the corresponding command and assert its behavior.

### Option coverage

Distribute option variants across the matrix using explicit cases; do not create another full
cross-product. Cover at least:

- automatic selection, `--lang`, and `--lsp`;
- text and `--json` output;
- direct execution, `--detach`, and `--no-detach`;
- `--limit`, `--files-with-matches`, and `--full`;
- `--wait-for-index`;
- `format`, `format --check`, and `format --stdout`;
- successful operations, unsupported capabilities, missing executables, server crashes, malformed
  replies, and timeouts;
- `--download` once per supported installation mechanism, rather than redundantly for every query.

JSON assertions deserialize and compare stable semantic fields. Text assertions avoid full
snapshots when server versions can legitimately change ordering, signatures, or detail.

## Harness & manifest layout

The unpublished `lsp-cli-e2e-support` workspace crate owns the shared harness and its unit tests.
All integration-test entry points pass the built binary through `CARGO_BIN_EXE_lsp-cli`, without
assuming Cargo's executable directory layout. The real-server runner and subreaper regressions run
on their main threads; mock cases use the standard test harness. Mock fixtures compile under the
`mock-tests` feature enabled by the application's dev-dependency, and helper unit tests use
`cfg(test)`. Each target keeps unused-code and import warnings.

```text
tests/
  e2e_runner.rs
  e2e_reaper.rs
  e2e_mock.rs
  e2e/
    Cargo.toml / lib.rs
    runner.rs
    planner/
    harness.rs
    manifest.rs / manifest/
    mock/
      catalog.rs
      queries.rs
      lifecycle.rs
      update.rs
    cases/
      suite.yaml
      <language>.yaml
```

`make test` tests both default workspace members. Support-library unit tests do not require the
application binary; `cargo test -p lsp-cli --test e2e_mock` builds it and runs the mock cases.
Register new public mock cases in `mock_cases!` in `tests/e2e_mock.rs` so libtest discovers them.
CI runs the planner with
`cargo run -p lsp-cli-e2e-support --features e2e-workflow-planner --bin e2e-workflow-plan`.

Keep every Rust file under 600 lines; move repeated process setup and assertions into helpers as
soon as a second test needs them.

`harness.rs` provides methods for actions on an E2E context: creating an isolated home,
configuration root, runtime root, and workspace copy; constructing an `lsp-cli` process with
deterministic environment variables; running a command with a deadline and capturing
stdout/stderr/status; parsing JSON output; introducing a formatting or diagnostic mutation; finding
and terminating remaining child processes; stopping daemons and reporting their runtime state after
failure.

Each test process sets at least:

- `HOME` to an isolated temporary home;
- `XDG_CONFIG_HOME` to an isolated configuration directory;
- `XDG_RUNTIME_DIR` to an isolated daemon directory;
- `LSP_DATA` to the pinned repository submodule;
- `PATH` to the isolated server directory, preventing ambient server executables from satisfying
  `--download`; real-server cases pass the host toolchain path separately to Mason package
  installers, while manifest-declared runtime programs are explicitly staged into the isolated
  directory.

Do not rely on a developer's user configuration, downloaded server cache, daemon sockets, current
shell, or ambient server versions.

`server-support/suite.yaml` owns global command coverage and assigns every canonical command a
coverage strategy; each `server-support/<language>.yaml` owns one project and its configured
server behavior. Case YAML contains only E2E-specific behavior — it does not duplicate each
server's `filetypes` list, which is derived from `data/lsp-cli.yaml`. Pair entries are sparse E2E
behavior overlays keyed by the LSP YAML filename stem as their stable config ID; bare compatibility
entries are rejected because compatibility belongs to `data`.

A validation test fails when:

- a detectable filetype lacks a project;
- a configured E2E case names an incompatible or missing data config;
- an exclusion lacks a reason;
- two cases select the same user-visible server ambiguously;
- a new top-level subcommand has no assigned coverage class.

Each relevant server has exactly one lifecycle-owner pair, tagged with a `lifecycle` disposition
(grouped daemon scenarios, or a reviewed exclusion). The smaller pull-request suite is selected by
an independent `tier: smoke` marker on vetted executable pairs; it currently follows preferred
source/query and lifecycle-owner coverage but does not infer membership from data preferences.
Direct `run` may be excluded independently when only detached operation is reliable. This keeps
the chosen project stable when a shared server gains another filetype, without repeating process
tests for every compatible pair. Source-language query profiles declare shared semantic terms,
expected symbols, and format paths; pair entries keep only deadlines and narrowly scoped known-
result exceptions (see "Real-server exceptions" below). When one server decorates document-symbol
names, a query pair can override `callable-query` and `expected-names` with the exact returned
strings without changing production output or weakening another server's assertions.
Language-specific prerequisites and expectations belong in YAML, not in the Rust runner.

`query-profile.callable-query` remains the default target for references, call hierarchy,
definition, declaration, implementation, and type-definition requests. When those operations need
different semantic relationships, `query-profile.command-queries` can override an individual
query without changing production behavior. For example:

```yaml
query-profile:
  symbol-query: Order
  callable-query: build_sample_order
  command-queries:
    implementation: OrderFormatting
    type-definition: order
```

Overrides are accepted only for named symbol queries and must be non-empty. Prefer a genuine
fixture relationship—such as an abstract interface with a concrete implementation or a value with
an explicit type—over an exception that merely asserts the absence caused by a mismatched shared
query term.

### Extending the manifest

To cover an existing detectable filetype, add its small project under `playground/` and one case
file named after the filetype ID. Compatible servers are discovered from `data/lsp/*.yaml`; add a
`pairs` entry only when the E2E suite has executable behavior or a reviewed exclusion for that
pair. To introduce a genuinely new filetype or server, first add its YAML config and commit it in
the `data` submodule, then update the submodule revision, then add a project/case file here and any
pair-specific E2E behavior.

The query runner obtains raw initialized capabilities through `server-capabilities --json`, then
executes every LSP query command. Advertised capabilities require a successful semantic response;
missing capabilities require the command's user-facing unsupported error.
Name-based navigation fixtures include local symbols, so they use `--open-all` when the
server supports document symbols. The mock suite exercises indexed discovery for all seven
commands, including a server that requires one document to be opened first.

Servers that are useful but do not fit the shared semantic-query profile declare server-level
capability coverage:

```yaml
- id: ruff
  owner-language: python
  coverage:
    status: capabilities
    supported-operations:
      - server-capabilities
      - format
  provisioning:
    status: download
```

This produces one `capabilities/<owner-language>/<server>` case and one provisioning case.
Capability-only coverage is valid for metadata and source projects, but it does not replace the
deeper query coverage required for preferred source-language pairs. Capability-only servers must
remain downloadable, use the normal smoke timeout defaults unless overridden under `coverage`,
and are intentionally outside the smoke tier. If capability discovery cannot obtain a valid
initialize response, use `status: unavailable` with a non-empty `reason`; the generated matrix
renders that owner pair as `N/A`.

## Real-server exceptions

In `tests/e2e/manifest/query_case.rs`, a `smoke` pair can be `status: queries`. Its required
`supported-operations` list records which `lsp-cli` query subcommands the server/language pair
supports. Every `status: capabilities` pair and server-owned capability case stores the same list,
limited to `server-capabilities` and operations backed by advertised LSP capabilities. The
documentation generator renders these stored lists without starting a server. During real-server
E2E, operations with a direct LSP capability mapping must exactly agree with the server's
initialize response; query cases additionally run unsupported operations to verify their
user-facing error. `server-capabilities`, `diagnostics`, and `build-index` have no direct advertised
capability and are required for every query case; capability-only cases require only
`server-capabilities`. In the generated matrix, an omitted operation with a direct capability
mapping is `✗`. `diagnostics` and `build-index` are `N/A` for capability-only cases because they
cannot be inferred from the initialize response. Explicit pair exclusions and non-installable
servers also render as `N/A`. Generation fails if an installable compatible pair has neither a
stored profile nor an explicit unavailable disposition.

Each query case also carries an optional `exceptions` list. Each entry names a `command` (one of the real-server query
kinds — `grep`, `references`, `callers`, `callees`, `build-index`, `format`, etc.), an `outcome`
(`failure`, `empty-matches`, or `variable-matches`), an optional expected stderr `message`, and a
mandatory `reason`.

At runtime (`tests/e2e/real_servers.rs`), if a query has a matching exception, the harness skips
the normal "must succeed with real matches" assertion and instead asserts the *documented* deviant
behavior:

- `failure`: the command must exit non-zero and stderr must contain `message`.
- `empty-matches`: the command must succeed but return an empty `matches` array.
- `variable-matches`: the command must succeed and return a `matches` array, but its cardinality is
  not stable across supported environments.

`exceptions` is not error-tolerance or flakiness suppression — it's a positive assertion of each
server's known, reproducible protocol quirk, with the `reason` pinned in the YAML so the deviation
is self-documenting and any regression still fails loudly.

### Known root causes

- **No background-indexing-completion signal.** Servers proven not to expose a terminal signal use
  the data-driven `build-index-completion: best-effort` policy. Their cases must succeed after the
  bounded observation window without claiming confirmed completion; transport, protocol, server,
  and shutdown failures remain failures. The exhaustive server list is in `docs/SERVERS.md`.
- **Workspace-symbol search (`grep`) racing indexing.** A server with no synchronous "ready" signal
  can return empty `matches` for `workspace/symbol` issued immediately after startup.
  `run_workspace_symbol_query` (`src/commands/symbol_query.rs`) primes the server by opening a
  workspace document and retries with a short poll when the first `workspace/symbol` call is empty
  or errors; servers that still race past that retry keep an `empty-matches` exception.
- **Call-hierarchy has no edges for the fixture.** A server reports empty `callees`/`callers` when
  the fixture doesn't happen to exercise a real call edge for the queried symbol, or (for a couple
  of servers) as a genuine analysis limitation independent of the fixture.
- **Server-specific formatting/output bugs**, e.g. a `format` edit whose range falls outside the
  requested file — tolerated as a `failure` exception with a matched message.

### Servers excluded entirely (`status: excluded`)

- `denols` (Deno LSP) rejects the standard shutdown request because it requires non-null params.
- `jdtls` remains outside shared semantic smoke because its symbol names are decorated and its
  asynchronous index readiness is unstable.
- Several Python servers lack the semantics required by the shared smoke profile: `pylsp` does not
  advertise workspace symbols, `pyre` advertises only document synchronization, `pyrefly` returns
  no workspace/document symbols, and `ty` has unstable call-hierarchy results.

Roslyn is covered with exact pair-local decorated-name expectations and explicit exceptions;
LuaLS, Jedi Language Server, and both RobotCode language aliases are covered now that lsp-cli
performs bounded cleanup of an owned direct child after a successful shutdown/exit exchange.

Real LSP servers deviate from the LSP spec's strict guarantees in ways that are reproducible but
server-specific. Rather than weakening assertions globally, the suite encodes each deviation
explicitly per server/command so real regressions still fail loudly, while known quirks are pinned
and self-documented via `reason`.

## Provisioning

Do not install LSP servers separately. Every real-server case passes `--download`, letting the
production Mason integration select the current registry package, install it inside the case's
isolated home, and return the resolved executable. This applies uniformly to direct archives and
npm, PyPI, Cargo, Go, NuGet, GitHub, or generic package sources supported by the downloader.

PyPI packages use a per-package virtual environment under the Mason package's `local/` directory.
Generated console scripts therefore use the same Python environment that contains their modules,
without an ambient `PYTHONPATH`. A versioned marker distinguishes this layout from old
`pip --prefix` installations and records the source plus extra dependency constraints. A missing
or mismatched marker rebuilds only that package's `local/` environment. Mason `extra_packages` and
data-provided `mason-extra-packages` are resolved in the same pip transaction as the primary
package. The tradeoff is additional disk use, and Python installations without `venv` or
`ensurepip` cannot install PyPI-backed servers.

Language SDKs and package-manager runtimes remain explicit host prerequisites, with their resolver
commands kept in the manifest so a missing prerequisite produces a case-specific error rather than
a silent skip. A CI lane either provisions the server or reports the pair as an explicit, reviewed
exclusion — a required pair is never silently skipped because its executable is absent.

Downloading these external test tools requires product-owner approval under the repository's
dependency policy. Latest-Mason server downloads and official free SDK/runtime provisioning are
approved; they do not become Rust package dependencies, but remain operational dependencies with
maintenance, security, licensing, storage, and network consequences. Proprietary and
unsupported-platform prerequisites are excluded.

Always using Mason latest detects upstream compatibility changes immediately and avoids maintaining
a second installation path. The tradeoff is a nondeterministic merge gate: a registry or server
release can break an unchanged commit, and reproducing the failure depends on the recorded source
ID remaining available upstream.

Run only the complete downloadable-server inventory manually with:

```sh
make test-e2e PHASE=provision
```

Set `SERVER=<config-id>` to diagnose one downloadable server. The test copies the server's
owner project into an isolated context, stages its declared host programs, invokes `detect` with
`--download`, and verifies that exactly one selected command resolves inside the isolated home. It
does not initialize the server or substitute for the later language/server behavior matrix.

## Running and reproducing tests

From the repository root:

```sh
# deterministic Rust tests; does not download or start real LSP servers
make test

# curated, explicitly tagged smoke suite
make test-e2e-smoke

# complete executable compatibility suite
make test-e2e

# run either suite with at most four real-server cases at once
make -j4 test-e2e-smoke
make -j4 test-e2e

# one language/server pair, or every pair for one server
make test-e2e CASE=python/pyright
make test-e2e SERVER=pyright
make -j10 test-e2e SERVER=pyright,ruff

# restrict either selection to one phase
make test-e2e CASE=java/jdtls PHASE=lifecycle
make test-e2e SERVER=pyright PHASE=provision
```

On 2026-10-02, the complete suite took approximately 34 minutes (2,032 seconds) on a
22-logical-CPU machine using 11 parallel jobs:

```sh
make -j"$((($(nproc) + 1) / 2))" test-e2e
```

That measurement used the pinned Mason registry snapshot and a warm package/runtime cache. Cold
downloads, network latency, server-version changes, and machine load can make a run substantially
slower. The measured run planned 897 cases, executed 721, and excluded 176; 681 passed and 40
matched documented expected failures.

`CASE` and `SERVER` are mutually exclusive; `SERVER` accepts comma-separated IDs. `PHASE` accepts
`all` (the default), `provision`,
`smoke`, or `lifecycle`. Selecting a scope with no executable behavior fails clearly instead of
silently running no tests. Smoke membership is an explicit `tier: smoke` property in the case
manifest; it is not inferred from preferred-server metadata.

Known failures are listed explicitly in `server-support/suite.yaml` under `expected-failures`.
They continue to run, but a matching failure does not fail the target. Every entry declares a
`stage` and a `diagnostic-contains` substring; a different primary stage, diagnostic, or any
additional failure stage remains fatal. Passing marked cases are reported separately so repaired
cases can be reviewed and stale markers removed.

GNU Make's `-jN` option runs up to `N` independently isolated cases concurrently. Omitting `-j`
keeps the suite sequential, which is useful when reproducing a failure. Provisioning, smoke, and
lifecycle remain ordered phases: all work in one phase finishes before the next phase begins.
Parallel runs group each case's output and merge their result shards into the same deterministic
suite report produced by a sequential run. Make compiles the E2E runner once before scheduling and
then executes that binary directly, avoiding Cargo package-cache and build-directory lock waits in
parallel workers.

These commands download external tools and require the host programs declared by the manifest, and
local runs use the current Mason registry — compare the resulting source ID with an earlier run
before concluding that local behavior has changed. CI authenticates one registry request and sets
`E2E_MASON_REGISTRY_SNAPSHOT` to the snapshot created by its planner; the harness rejects incomplete
snapshots instead of silently downloading different metadata. Prefer a prepared registry snapshot
for parallel runs: uncached workers otherwise make concurrent registry and server-package requests,
which can reach upstream rate limits sooner. Larger `-jN` values also increase CPU, memory, and
package-cache contention.

The manual **End-to-end compatibility** GitHub Actions workflow can select `language`, `server`, or
`installation-family` (the value is respectively a case language ID, an LSP config ID, or one of
`cargo generic github golang luarocks npm nuget pypi`):

```sh
gh workflow run e2e.yml -f selector=server -f value=pyright
```

Use `selector=all` with an empty value for the complete matrix. The generated workflow summary
shows all selected pairs, including reviewed exclusions, before runnable pairs are sharded.

## CI plan

**Pull requests** run all deterministic tests and checks via `make check`, then every executable
pair marked `tier: smoke` through `make test-e2e-smoke`.

**Nightly** runs all executable manifest pairs, with one matrix per server installation family and
one job per language within that family. A shared reusable workflow runs each family's matrix.
Families run sequentially, with up to four jobs at a time, to retain the overall concurrency limit.
Fail-fast is disabled, and later families still run after a failed or skipped family, so one broken
server doesn't hide the rest of the compatibility report. Empty families are skipped. The planner
rejects any family exceeding GitHub Actions' limit of 256 jobs per matrix and reports each family's
job count in the workflow summary. Adding an installation family requires a corresponding caller
job in `.github/workflows/e2e.yml`; the workflow contract test checks that every family is covered.
The planner resolves installation families from the current Mason registry rather than copying
that registry metadata into `cases/`. Suite-level smoke, lifecycle, and provisioning deadlines
provide common defaults; cases only declare intentional overrides.

Jobs never share homes, daemon runtime directories, or mutable workspaces. The planner uploads one
immutable, verified Mason registry snapshot for all shards; each case copies that snapshot into its
own runtime state. A case never substitutes a separately installed server for `--download`. Every
real-server case tears down its isolated home and temporary roots after descendant cleanup;
incomplete cleanup retains those roots and fails the case. Only immutable Rust build artifacts
and registry input are shared by CI.

Split CI (fast PR smoke + exhaustive nightly) trades "a regression affecting a non-preferred server
may surface the following night rather than on the originating PR" for much lower latency, cost,
rate-limit exposure, and upstream-flake risk on every PR — this is the deliberate default over
running everything on every PR.

## Triage a CI failure

See [failure triage](Triage.md) for package identity, retained diagnostics and cleanup failures.

## Failure policy

Classify failures as:

1. `lsp-cli` regression;
2. playground/manifest drift;
3. provisioning or network failure;
4. upstream server behavior change;
5. known server limitation;
6. unsupported LSP capability with the expected user-facing response.

Only category 6 is an immediate passing outcome. Known limitations must be explicit manifest
entries and, when they concern protocol or server behavior, documented in `docs/GOTCHAS.md`. Mason
registry requests, direct server downloads, and managed-runtime downloads share the `backon`
HTTP retry policy: all 5xx and network failures get up to three retries with exponential delays
starting at 2, 4, and 8 seconds plus jitter. HTTP 408, 429, and explicit GitHub rate limits are
also retried. Numeric `Retry-After` values are minimum waits; HTTP-date values currently fall
back to exponential backoff. The per-transfer budget is five minutes, with two minutes per
attempt and ten seconds to connect; an E2E case's process deadline can stop a transfer sooner.
Partial downloads are discarded on retry; local writes, checksum failures, and invalid metadata
fail immediately. Package-manager subprocesses retain their own network policies.
Do not add unbounded retries — a retry may cover an identified transient installation/network step,
but must not conceal query or protocol failures.

If a hard-to-debug defect is fixed, add a focused regression test in addition to the broad matrix,
and consider whether a type invariant, runtime check, clearer trace, or state-dump helper can make
that class of defect easier to diagnose next time.

## Definition of done (for a new language/server)

- The language has a committed project or a justified metadata-only fixture.
- Every compatible supported language/server pair has an executable manifest entry.
- Every top-level subcommand exercised has binary-level E2E coverage in its appropriate scope.
- Advertised capabilities are exercised; unsupported capabilities have asserted user-facing
  behavior.
- Direct, detached, stop, and stop-all lifecycle paths are covered where applicable.
- Formatting and diagnostics tests cannot dirty tracked files.
- Required servers are provisioned through `--download`, and resolved source IDs are retained on
  failure.
- Known protocol/server deviations are recorded in `docs/GOTCHAS.md`.
- No required case is silently skipped.
