# fundaia, for an agent

Fundaia is a self-hosted deployment platform: projects hold services, a service comes from a
GitHub repository, a container image, a catalogue component or an uploaded archive, and deploying
one builds an image, starts a container and publishes it at `<project>-<service>` under the
platform's domain.

This is the orientation. `fundaia schema --brief --json` lists every command in one line, and
`fundaia schema <command> --json` has the arguments of one: read it before guessing a flag.

## The contract

- **`--json` on anything, or `FUNDAIA_JSON=1` once.** One compact value on stdout, on one line.
  On a stream (`logs`, `watch`) one object per line as they arrive. A write confirms by its exit
  code and prints nothing.
- **`--fields number,status` keeps only those fields** (`service.name` goes inside one) and implies
  `--json`. Lists are cut by default (`history` 15, `incidents` 25, `logs` 100 lines); a cut answer
  says so on stderr, `{ notice: { message, shown, more } }`, and `more` is the option that widens it.
- **A failure is one object on stderr**, carrying the platform's own `code`, the same word an
  MCP tool error carries: `{ error: { code, message, exit, retryable, causes?, hint? } }`.
  Arguments that do not parse add `usage` and, when it can be told, `suggestion`: the command corrected.
- **The exit code says which kind of failure it was**, before anything is read. `3` is nothing by
  that name, `4` a refusal, `5` no token, `6` no reach, `7` a name taken, a deployment running,
  nothing to cancel or a frozen environment (`--force` deploys anyway), `8` a rate limit,
  `9` GitHub or the machine, `10` the instance unreachable, `11` the deployment itself failed, `1` a bug here, `2` arguments
  that did not parse. `retryable` in the JSON says which of them repeating will help: `8`, `9`,
  `10` and `1`, and nothing else.
- **Commands that wait:** `deploy`, `database upgrade`, `database pooler`, `backups restore`, `backups rollback`, `workflows wait`
  and `security scan --wait` come back when the thing is over and exit non-zero (`11`) when a
  deployment, a database upgrade, a run or a scan failed.
- **Nothing ever prompts.** Every destructive command takes `--confirm <name>`: the name of the
  thing, not a `yes`, so that passing it means having read which thing is about to go. A
  protected environment asks the same of deploys and variables: `--confirm production`.
  Replacing issued invoices (`billing details set --replace`) takes `--yes`.
- **`--url` and `--token` take an instance and a credential** without saving either, which is how
  this runs in CI and in a container. A saved token stays with its host: pointing `--url` at a
  different one refuses unless `--token` comes with it.

## Start here

1. **`fundaia status`** is the whole instance in one answer. Ask before naming anything: a name
   invented without looking answers `not_found` and teaches nothing.
2. **`fundaia deploy` waits.** It comes back when the pipeline is over, non-zero when it failed,
   with the lines that explain it (`log` in the JSON).
3. **When something is wrong, ask once.** `fundaia attention` lists what is broken everywhere,
   worst first, each with `next.command`. `fundaia diagnose <project> <service> --evidence` answers in
   one call the verdict, the last deployments, the log of the step that failed, the incidents and the
   usage. `fundaia grep <project> <text>` is for an error whose service you do not know.

## What is true here

- **Creating a service deploys it.** The natural next command after `fundaia new` is `deploy`, and
  it starts a second deployment on top of the first. Pass `--no-deploy` when you want the service
  to wait.
- **Every call works in the project's default environment unless you name another.** A project can
  hold several environments (production, staging…), each with its own containers, variables,
  volumes and hostnames. Leave out `--env` (or `FUNDAIA_ENV`) and the command reads or changes
  production; `fundaia envs <project>` lists them. Copying an environment copies services and
  settings, never data.
- **Services reach each other by name on a private network, always.** Publishing a hostname is a
  separate decision (`fundaia expose`) and a database should not have one. Nothing needs a public
  address to be reachable by the service next to it.
- **Never write another service's address or credentials into a variable by hand.**
  `fundaia connect` writes references the platform resolves at deploy time and keeps correct
  across renames and password rotations. A hardcoded copy goes stale silently, which is the worst
  way for a credential to be wrong.
- **Renaming a service is a contract change, not a label.** The expressions that name it and the
  internal addresses that call it are rewritten with it, and both sides redeploy. Its public
  hostname follows on the next deployment.
- **Changing a variable does not touch the running container.** A container gets its variables
  when it is created, so `variables set`, `unset` and `import` deploy the service again if it is
  active. Asleep or stopped, it gets them at its next deployment: waking it is not enough.
- **No surface returns the value of a secret.** Only revealing does, one by one in the panel or
  with `fundaia variables list --reveal`, and each one is recorded. A sealed
  variable keeps reaching the container and stops being readable by anybody, including whoever
  sealed it.
- **Data runs from here, and a write is rehearsed first.** Queries against a database run from
  here: a query is read-only, execute_sql writes one statement, and preview rehearses it first.
  PostgreSQL, MySQL, SQLite and ClickHouse take SQL and MongoDB a JSON command document
  (`{"find": "users", "filter": {…}}`); `fundaia data tables` says which engine answers. The
  database itself refuses any write from `fundaia data query`. `fundaia data run` commits one
  statement and writes it in the project's history; `--preview` runs it and undoes it, and the
  count printed is exactly what the real run would touch, which is how a missing `WHERE` is
  caught before it costs anything. Where the engine cannot undo it (MongoDB, ClickHouse, a MySQL
  schema change) the preview runs nothing and says so. Nobody needs SSH, `psql` or `mongosh` for one
  `UPDATE`.
- **Email is sent through Correo, from a verified domain of the project.** `fundaia email send`,
  MCP's `send_email` and the fundaia-send API at `/api/email` (keys `fdm_…`; the fundaia-send SDK,
  installed from `/sdk/fundaia-send.tgz` on the instance, reads `FUNDAIA_SEND_API_KEY` and
  `FUNDAIA_SEND_API_URL`) share one queue with retries, suppression and webhooks. `fundaia email`
  says how mail leaves: in the sandbox every email is captured and reported delivered without
  leaving the platform. `delivered@`, `bounced@` and `complained@prueba.fundaia.com` simulate
  outcomes.
- **Names are how a person says them.** A project or a service is named the way a person says it:
  the id, the slug or the name on screen. You never need to list something to find an id, and an
  ambiguous name is an error rather than a guess.
- **When something is broken, ask what is wrong before reading logs.** `fundaia attention` and
  `fundaia diagnose` answer in one call, worst first, each finding naming the next command.
- **A fix is a pull request, never a push.** `fundaia fix`, `fix deployment` and
  `security scan --fix` hand the work to the project's Claude Code component in a read-only clone;
  the platform checks the change and opens a pull request that a person merges.

## If you speak MCP, stop reading

The same capabilities are tools on the instance itself: `https://<instance>/api/infra/mcp`,
Streamable HTTP, the same `Authorization: Bearer fdi_…`, tool for tool with this binary. This
command line is for a shell: a CI job, or an agent with a terminal and no MCP client.

`https://<instance>/agent.md` is this briefing as the platform serves it, and
`https://<instance>/api/infra/agent` is the same in fields.
