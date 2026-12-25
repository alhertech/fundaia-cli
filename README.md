# fundaia

The command line for the [Fundaia](https://infrastructure.fundaia.com) deployment platform: projects,
services, variables, deployments, logs and metrics, from a terminal. It talks to any instance of the
platform: `--url` and profiles are first-class, so one binary reaches production, staging and a
laptop.

What the platform does, and every command grouped by topic, is in the product documentation:
[infrastructure.fundaia.com/docs/cli](https://infrastructure.fundaia.com/docs/cli). This README
covers installing, scripting, updating and working on the crate.

## Install

```bash
cargo install fundaia-cli
```

The package is `fundaia-cli` on crates.io; the command it installs is `fundaia`. Each `cli-v*`
release of [alhertech/fundaia-cli](https://github.com/alhertech/fundaia-cli) also carries prebuilt
binaries for Linux (`x86_64-unknown-linux-gnu`, `aarch64-unknown-linux-gnu`) and macOS
(`aarch64-apple-darwin`, `x86_64-apple-darwin`), each with its `sha256`, which `install.sh`
downloads and checks:

```bash
curl -fsSL https://raw.githubusercontent.com/alhertech/fundaia-cli/main/install.sh | sh
```

Nothing here uses `sudo` or edits a shell profile. Until 0.80.0 the package was called `fundaia`;
that one is no longer updated, so a terminal installed from it is reinstalled once with
`cargo install fundaia-cli`.

## Sign in

```bash
fundaia login --url https://infrastructure.fundaia.com
```

A terminal cannot present a passkey, so the credential is minted in the browser: the command prints a
short code, opens the approval page and waits. It works over SSH (`--no-browser` prints the address).
The token lives in `~/.config/fundaia/config.toml` (directory `0700`, file `0600`). `logout` only
forgets it locally; revoke it from **Línea de comandos** in the web interface.

```bash
fundaia status                          # every project, in one screen
fundaia new shop api --repo owner/api --connect-to Postgres
fundaia deploy shop api                 # deploy, and watch the six stages
fundaia logs shop api -f

fundaia attention                       # what is broken, everywhere, worst first
fundaia diagnose shop api               # findings, each with the next step
fundaia diagnose shop api --evidence    # and the log, deployments, incidents and usage behind them
fundaia grep shop ECONNREFUSED          # a text in every service's log
fundaia fix deployment shop api         # Claude Code fixes the newest failed deployment
```

Projects and services are named by id, slug or display name; an ambiguous name is an error, not a
guess.

## Scripting and AI agents

- `--json` (or `FUNDAIA_JSON=1`) prints one compact JSON value on stdout, the server's own DTOs.
  `logs -f` and `watch` print one object per line; `deploy --json` waits and prints one result.
  The diagnosis commands (`attention`, `health`, `diagnose`, `grep`, `deps`, `compare`, `probe`,
  `security`…) print the same object the matching MCP tool returns.
- `--fields number,status` keeps only those fields of the answer, and implies `--json`.
- Lists are cut by default (`history` 15, `incidents` 25, `logs --json` 100 lines). A cut answer says
  so in one object on stderr, `{"notice":{"message","shown","more"}}`; stdout stays the plain answer.
- A failure is one object on stderr: `{"error":{"code","message","exit","retryable",…}}`, with the
  server's error code. Arguments that do not parse add `usage` and, when the CLI can tell what was
  meant, `suggestion` with the corrected command (values that may be secret read `OCULTO`). Colour is
  off in JSON mode.
- Nothing waits for a person: a command that reads stdin gives up after 30 seconds of silence when
  there is no terminal.
- The exit code is the class, and the numbers never move:

  | Exit | Meaning | Retryable |
  |---|---|---|
  | 0 | success | |
  | 1 | a bug in the CLI | yes |
  | 2 | bad arguments (clap) | no |
  | 3 | `not_found` | no |
  | 4 | `validation_failed` | no |
  | 5 | `unauthorized` (run `fundaia login`) | no |
  | 6 | `forbidden` | no |
  | 7 | `conflict`, `deploy_frozen`, `no-connection` | no |
  | 8 | `rate_limited` | yes |
  | 9 | `external_service_failed` | yes |
  | 10 | the instance is unreachable | yes |
  | 11 | the deployment failed | no |

- `fundaia schema --json` describes every command, argument and exit code, and whether a command
  `reads`, `writes`, `starts`, `destroys` or is `local`. `fundaia schema logs --json` describes one, and
  `fundaia schema --brief --json` lists them all in one line each. `fundaia guide` prints the platform's
  briefing for agents (`AGENT.md`, the same truths the instance serves at `/agent.md`). Both work
  offline.
- Completions: `fundaia completions bash|zsh|fish`.

### A Claude Code skill

`fundaia skill install` writes `~/.claude/skills/fundaia/SKILL.md` (`--project` writes it into
`.claude/skills/` of the current directory). It is generated from this binary's own commands and
the guide, so it lists exactly what the installed version can do; run it again after an upgrade.
`fundaia skill` prints it without writing anything.

## CI and profiles

Every global option reads an environment variable (`FUNDAIA_URL`, `FUNDAIA_TOKEN`, `FUNDAIA_PROFILE`):

```yaml
env:
  FUNDAIA_URL: https://infrastructure.fundaia.com
  FUNDAIA_TOKEN: ${{ secrets.FUNDAIA_TOKEN }}
run: fundaia deploy shop api
```

```bash
fundaia login --url https://staging.example.com --as-profile staging
fundaia login --as-profile reservpark
fundaia --profile staging status
fundaia profiles
fundaia use reservpark
```

One profile per instance or per account. `login` saves the new profile and leaves the current one
alone, so a second account never becomes the default by surprise; `use` makes it the default and
`--profile` (or `FUNDAIA_PROFILE`) picks it for one command.

A saved token never travels to another host: `--url` pointing elsewhere than the profile needs
`--token` too. Plain `http://` is refused except on loopback (`FUNDAIA_INSECURE_HTTP=1` overrides).

## Updates

The tool updates itself. Once a day it asks crates.io for a newer release (alongside the command,
never before it), and installs it: the release binary when it can be downloaded (its `sha256` is
mandatory) and `cargo install` otherwise. The swap is a `rename`, so the running command finishes on the version it started with.
Notices go to stderr; nothing here can make a command that worked exit non-zero.

| | |
|---|---|
| Inside CI (`CI` set) | Notice only, never installs |
| `FUNDAIA_NO_SELF_UPDATE=1` | Notice only: your package manager owns the binary |
| `FUNDAIA_NO_UPDATE_CHECK=1` | No check at all |
| `fundaia upgrade [--check]` | Update now, ignoring the daily cache |
| `fundaia changelog [<version>\|--since <v>\|--all]` | What each version brought, compiled into the binary |
| `fundaia changelog --history` | Which versions have run on this machine (`~/.config/fundaia/versions.toml`) |
| `fundaia changelog --platform [<version>\|--since <v>\|--all\|-n N]` | What the platform itself brought, read from the instance's `/api/infra/changelog` (no token needed) |

## Working on it

```bash
cd cli
cargo build --release
cargo test
cargo clippy --all-targets -- -D warnings
FUNDAIA_PERF_BUDGET_MS=150 cargo test --release -- --include-ignored   # startup and hot-path budgets
```

The server runs formatting, clippy, the tests, the performance budgets and the 10 MiB release-binary
ceiling (`deploy/cli/build.sh`) before anything is published.

A new command is finished when it has its `--json` shape and its row in `EFFECT_OF`
(`src/commands/schema.rs`); the platform side (service, REST route, MCP tool) is described in
`.claude/rules/surfaces.md`.

## Releasing

Nobody edits the version by hand. The repository's `post-commit` hook raises `Cargo.toml` from the
commit type when a commit touches `cli/` (`feat` minor, `!` or `BREAKING CHANGE` major, anything else
a patch) and stamps `CHANGELOG.md`, whose entries are written by a person.

The code lives in the platform's repository; `alhertech/fundaia-cli` is its public copy, one commit
per release and no other history. The Beelink's `orchestrator-cli.timer` notices a head of `main`
whose version has no `cli-v<version>` tag in the public copy, checks it and builds the two Linux
binaries with their checksums (x86_64 natively, arm64 with `cargo zigbuild`), commits `cli/` to the
public copy and publishes the GitHub release there, which creates the tag.

The release starts the public repository's only workflow, `.github/workflows/publish.yml`. It builds
the two macOS binaries on GitHub's own Macs (Apple Silicon and Intel, each tested on its own
architecture), adds them with their `sha256` to the release, and then publishes the crate on
crates.io with [Trusted Publishing](https://crates.io/docs/trusted-publishing):
GitHub vouches for the workflow, crates.io answers with a token that lasts 30 minutes and is revoked
when the job ends, and no crates.io token is kept anywhere. A version already on crates.io is skipped,
so a release can be repeated safely. `.github/` is maintained by hand in the public repository (its
source is `deploy/cli/github/` in the platform's repository); the copy never touches it.

## Licence

MIT, ALHER TECH, S.L. (`LICENSE`).
