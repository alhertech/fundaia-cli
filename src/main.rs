mod api;
mod changelog;
mod commands;
mod config;
mod exit;
mod output;
mod render;
mod update;

use anyhow::{Context, Result};
use clap::{Args, CommandFactory, Parser, Subcommand};
use owo_colors::OwoColorize;

use api::client::ApiClient;
use config::Config;
use output::Format;
use render::theme;

#[derive(Parser)]
#[command(
    name = "fundaia",
    version,
    about = "Proyectos, servicios, variables, despliegues, logs y métricas",
    long_about = None,
    propagate_version = true
)]
struct Cli {
    /// Which configured instance to talk to.
    #[arg(long, short, global = true, env = "FUNDAIA_PROFILE")]
    profile: Option<String>,

    /// Override the address, without saving it. Useful in CI.
    #[arg(long, global = true, env = "FUNDAIA_URL")]
    url: Option<String>,

    /// Override the token, without saving it. Useful in CI.
    #[arg(long, global = true, env = "FUNDAIA_TOKEN", hide_env_values = true)]
    token: Option<String>,

    /// Never colour the output, whatever the terminal says.
    #[arg(long, global = true)]
    no_color: bool,

    /// Answer in JSON, as one compact value or one object per line on a stream.
    /// For scripts and AI agents; `FUNDAIA_JSON=1` says the same thing.
    #[arg(long, global = true)]
    json: bool,

    /// Which environment of the project to work in, by name or slug. Every
    /// command that names a project or a service reads and changes that one;
    /// without it, the project's default environment (production).
    #[arg(
        long = "env",
        global = true,
        env = "FUNDAIA_ENV",
        value_name = "ENTORNO"
    )]
    environment: Option<String>,

    #[command(subcommand)]
    command: Command,
}

#[derive(Args)]
struct LoginArgs {
    /// The instance to sign in to.
    #[arg(long, default_value = "https://infrastructure.fundaia.com")]
    url: String,

    /// The name to save it under, one per account, so `--as-profile reservpark`
    /// keeps a second account beside the first.
    #[arg(long, default_value = "default")]
    as_profile: String,

    /// Print the address instead of opening it.
    #[arg(long)]
    no_browser: bool,
}

#[derive(Args)]
struct LogoutArgs {
    #[arg(long)]
    profile: Option<String>,
}

#[derive(Args)]
struct UseArgs {
    /// The profile's name, as `fundaia profiles` lists it.
    profile: String,
}

#[derive(Subcommand)]
enum Command {
    /// Authorise this terminal through the browser.
    Login(LoginArgs),

    /// Forget a profile on this machine.
    Logout(LogoutArgs),

    /// The profiles saved on this machine, one per account or instance.
    ///
    /// Each `fundaia login --as-profile <name>` saves one; the marked one is
    /// what every command uses unless `--profile` or `FUNDAIA_PROFILE` names
    /// another.
    Profiles,

    /// Make a saved profile the one every command uses.
    Use(UseArgs),

    /// Replace this binary with the newest published release.
    ///
    /// Rarely needed, because every command already checks once a day and
    /// installs what it finds. This is the same work without waiting for that,
    /// and the way to see what happened when the automatic one stayed quiet.
    Upgrade {
        /// Only say whether there is a newer one.
        #[arg(long)]
        check: bool,
    },

    /// What each version brought, and which ones this machine has run.
    ///
    /// The file travels inside the binary, so this answers with no instance, no
    /// token and no network. With no arguments it tells what the version you
    /// are running brought, which is the question the self-update leaves
    /// behind when it replaces the binary halfway through an afternoon.
    Changelog(ChangelogArgs),

    /// Who this terminal is signed in as.
    Whoami,

    /// The completion script for a shell, on stdout.
    ///
    /// `fundaia completions zsh > "${fpath[1]}/_fundaia"`, or the bash and
    /// fish equivalents. Generated from the real argument definitions, so it
    /// can never disagree with what the parser accepts.
    Completions { shell: clap_complete::Shell },

    /// Every command, every argument and every exit code, as JSON.
    ///
    /// `completions` for a reader that is not a shell. An agent working out
    /// what it may do here had `--help` on sixty commands (prose, written for
    /// a person) or a guess; this is the parser describing itself, so it
    /// cannot disagree with what the parser accepts. Each command carries what
    /// it does to the platform (`reads`, `writes`, `starts`, `destroys`,
    /// `local`), which is the one thing to know before running it.
    ///
    /// No instance, no token and no network.
    Schema,

    /// What is true about this platform, in one page.
    ///
    /// The orientation under the commands, which says that creating a service
    /// deploys it, that a connection is a reference and never a copy, and what
    /// each exit code means. `schema` is the surface and this is the briefing,
    /// the same words the instance serves at `/agent.md` and hands to an MCP
    /// client on connect.
    ///
    /// Travels inside the binary, so it answers with no instance and no token,
    /// because a caller working out what it may do has not signed in yet.
    Guide,

    /// The Claude Code skill for this CLI, generated from its own commands.
    ///
    /// `fundaia skill` prints it; `fundaia skill install` writes it to
    /// `~/.claude/skills/fundaia/SKILL.md` (or `.claude/skills/` in this directory with
    /// `--project`). Run install again after an upgrade to pick up new commands.
    Skill {
        #[command(subcommand)]
        command: Option<SkillCommand>,
    },

    /// Everything, in one screen.
    Status,

    /// Projects on this instance.
    Projects,

    /// Make one, rename one, delete one, or hand one to another space.
    Project {
        #[command(subcommand)]
        command: ProjectCommand,
    },

    /// The environments of a project, such as production and staging.
    ///
    /// The default one first, each with its services counted. `--env <name>`
    /// on any other command works in one of them.
    Envs { project: String },

    /// Make an environment, rename one, delete one, copy a service or its
    /// data into one, promote one to another, compare two or make one expire.
    Env {
        #[command(subcommand)]
        command: EnvCommand,
    },

    /// The machines this instance deploys onto, and moving environments
    /// between them. `principal` is the one the platform runs on; the rest are
    /// driven through podman over SSH. Owner only.
    Servers {
        #[command(subcommand)]
        command: ServersCommand,
    },

    /// Where a project announces its deployments, crashes and failed workflows,
    /// such as Slack, Discord or any HTTPS endpoint.
    Webhooks { project: String },

    /// Add a webhook, change one, remove one, or send it a test.
    Webhook {
        #[command(subcommand)]
        command: WebhookCommand,
    },

    /// Where a project ships its logs as they are written, such as Better
    /// Stack, Axiom, Datadog, Grafana Loki, OpenTelemetry or any HTTPS
    /// endpoint.
    ///
    /// `drains <project>` lists them with how each is doing; `drains add`,
    /// `set`, `test` and `rm` manage them.
    #[command(args_conflicts_with_subcommands = true, subcommand_negates_reqs = true)]
    Drains {
        #[arg(required = true)]
        project: Option<String>,

        #[command(subcommand)]
        command: Option<DrainsCommand>,
    },

    /// Visitors and page views of a published service, counted at the gateway
    /// with no script and no cookies. It shows totals against the previous
    /// period, a sparkline, and the top pages, sources, countries, browsers,
    /// systems and devices. Without a service, the whole project.
    Analytics(AnalyticsArgs),

    /// This instance's own public website, measured on the server with no
    /// cookies. Owner only.
    Site {
        #[command(subcommand)]
        command: SiteCommand,
    },

    /// Services in a project.
    Services { project: String },

    /// One service in detail.
    Service { project: String, service: String },

    /// The picture of a project, which shows where each service sits and how to move it.
    Canvas {
        #[command(subcommand)]
        command: CanvasCommand,
    },

    /// Create a service.
    New(NewArgs),

    /// What a Claude Code component runs on, and changing it.
    ///
    /// With no option it prints the model, the effort and whether a token is
    /// configured, never the token. Each option changes one thing and only
    /// that; the container restarts to pick it up.
    Agent(AgentArgs),

    /// Rename a service.
    ///
    /// A contract change rather than a label. The expressions that name it and
    /// the internal addresses that call it are rewritten with it, and its public
    /// hostname follows on the next deployment.
    Rename {
        project: String,
        service: String,
        name: String,
    },

    /// The components on offer, which are databases, storage and Claude Code.
    ///
    /// What it lists is what *this account* may add. An instance offers some
    /// components to its owner only, and they are absent rather than shown and
    /// refused. `fundaia templates show <clave>` cuenta una plantilla con detalle.
    Templates {
        #[command(subcommand)]
        command: Option<TemplatesCommand>,
    },

    /// El botón Desplegar en Fundaia para el README de una plantilla o de un
    /// repositorio de GitHub.
    ///
    /// Imprime el Markdown listo para pegar (`--html` para HTML). Quien lo pulse
    /// entra, elige su espacio y confirma. No se crea nada al generarlo. Con
    /// `--json`, el enlace, la imagen del botón, los dos fragmentos y lo que crea.
    DeployLink(DeployLinkArgs),

    /// Send the code in a directory and deploy it.
    ///
    /// For a service created with `--upload`, where there is no repository to
    /// read, this *is* the push. The directory is packed honouring `.gitignore`
    /// and `.fundaiaignore`, with `.git` and `node_modules` always left out.
    Up(UpArgs),

    /// What has been uploaded to a service, newest first.
    Uploads { project: String, service: String },

    /// Deploy a service, and watch the pipeline.
    Deploy(DeployArgs),

    /// Build one deployment's own commit again, with today's variables.
    ///
    /// Between `deploy`, which reads the branch and ships whatever landed on it
    /// since, and `rollback`, which reuses the image and never builds.
    Redeploy(RedeployArgs),

    /// Put a previous deployment back, by its number.
    ///
    /// Never frozen, because going back is the way out of a bad release.
    Rollback(RollbackArgs),

    /// Stop a deployment that has not finished.
    ///
    /// The one in flight, unless `--deployment` names another. Whatever was
    /// serving before it keeps serving; a deployment that already went live
    /// cannot be cancelled, and `rollback` is the verb for that.
    Cancel {
        project: String,
        service: String,

        /// Which deployment, by the number `history` shows. The one in flight
        /// by default.
        #[arg(long)]
        deployment: Option<u32>,
    },

    /// Put a service to sleep. The next request wakes it.
    Stop(StopArgs),

    /// Deploy, restart, sleep or wake several services at once, or all of an
    /// environment.
    ///
    /// Without service names, every service of the environment (`--env`, or the
    /// default one). Deploying goes providers first, through the same checks as
    /// one deployment; each refusal comes back with its reason and never stops
    /// the rest. It does not wait, and `history` follows each one.
    Bulk(BulkArgs),

    /// Secret URLs that deploy a service from outside, such as a CI job, a CMS or a cron.
    Hooks {
        #[command(subcommand)]
        command: HookCommand,
    },

    /// The deployments of a service, newest first.
    History {
        project: String,
        service: String,

        #[arg(long, default_value_t = 15)]
        limit: usize,

        /// Only the deployments of one commit (the build, a retry, a rollback
        /// back to it). A hash, or its first seven characters.
        #[arg(long)]
        commit: Option<String>,
    },

    /// The code one commit changed, file by file.
    ///
    /// Without a hash, the commit the newest deployment shipped, which is what
    /// answers "what went out". `--stat` stops before the patches when the list
    /// of files is all you wanted, and `--file` prints one of them.
    #[command(alias = "show")]
    Commit(CommitArgs),

    /// What has been done in a project, newest first.
    ///
    /// Deployments, variables, domains and who read which logs, manual and
    /// through this tool alike, because both go through the same services.
    Activity {
        project: String,

        #[arg(long, default_value_t = 30)]
        limit: usize,
    },

    /// Who has been getting into your account, and from where.
    ///
    /// The failed attempts are in the list on purpose, because a successful
    /// sign-in nobody recognises is normally preceded by attempts nobody
    /// recognises. Always your own account, since the token decides whose and
    /// there is nowhere else to point it.
    #[command(alias = "logins")]
    SignIns {
        #[arg(long, short = 'n', default_value_t = 50)]
        limit: usize,
    },

    /// Your own account, where its notices go and what deleting it would do.
    Account {
        #[command(subcommand)]
        command: AccountCommand,
    },

    /// The platform's GitHub App on your GitHub account, which it clones your
    /// repositories through.
    Github {
        #[command(subcommand)]
        command: GithubCommand,
    },

    /// The sessions open right now, and closing one.
    ///
    /// A different question from `sign-ins`, which is history. This is the
    /// present tense, and the only one of the two with anything to press.
    Sessions {
        #[command(subcommand)]
        command: Option<SessionCommand>,
    },

    /// Follow what the platform is doing, live.
    ///
    /// The terminal half of the notices the web interface shows, such as a
    /// deployment somebody else started, a push that deployed on its own or a
    /// variable that changed under you. With no arguments it is everything this
    /// account can reach; name a project (or a project and a service) to narrow
    /// it.
    Watch {
        project: Option<String>,
        service: Option<String>,
    },

    /// A service's log.
    Logs(LogsArgs),

    /// Everything that is not fine, across every project you reach, worst first.
    ///
    /// Each item says what to call next, arguments filled in.
    #[command(alias = "inbox")]
    Attention,

    /// One verdict for a project, and one line per service.
    Health { project: String },

    /// What is wrong with one service, and what to run next.
    Diagnose { project: String, service: String },

    /// Log lines containing a text, in any service of a project, newest first.
    ///
    /// For an error message whose service you do not know. A sibling of `logs`
    /// rather than a subcommand of it, because `logs <project> <service>` is
    /// positional.
    Grep(GrepArgs),

    /// What a service reads from, what reads from it, and what to redeploy after it changes.
    #[command(alias = "dependencies")]
    Deps { project: String, service: String },

    /// The whole project as one JSON manifest. Secrets are named, never valued.
    Export {
        project: String,

        /// Write it to a file instead of standard output.
        #[arg(long = "output", short = 'o', value_name = "FILE")]
        file: Option<String>,
    },

    /// A project made from a manifest `export` wrote, here or on another
    /// instance, or from a docker-compose.yml. Secrets and unresolved variables
    /// come back empty and are listed with the command that sets each; nothing
    /// deploys unless `--deploy`.
    ///
    /// A `.yml` or `.yaml` file is read as a docker-compose. Each compose
    /// service becomes one service with its image (or, with `--repo`, its build
    /// directory), its variables, first port, named volumes, command and
    /// memory. `--project` adds them to a project that exists, in `--env`.
    Import(ImportArgs),

    /// Ready-made stacks of several services, made in one go, such as
    /// WordPress, Ghost, Metabase, Umami, n8n, Directus, Plausible, Gitea,
    /// Uptime Kuma and Listmonk.
    Stack {
        #[command(subcommand)]
        command: StackCommand,
    },

    /// A second service made from one that exists, in the same environment,
    /// with the same source, settings and variables (secrets encrypted again,
    /// references kept), new empty volumes at the same paths and no hostname.
    /// It deploys unless `--no-deploy`.
    Duplicate {
        project: String,
        service: String,

        /// What the copy is called.
        name: String,

        /// Make the copy without deploying it.
        #[arg(long = "no-deploy")]
        no_deploy: bool,
    },

    /// Two deployments of a service side by side, comparing code, variables and configuration.
    ///
    /// Without numbers, the newest against the one before it.
    Compare {
        project: String,
        service: String,
        /// The older one, by the number `history` shows.
        from: Option<u32>,
        /// The newer one. The newest by default.
        to: Option<u32>,
    },

    /// A GET to the service's own container, showing its status, latency, content type and body.
    ///
    /// Never wakes a sleeping service and never leaves the machine.
    Probe {
        project: String,
        service: String,
        /// Path and query.
        #[arg(default_value = "/")]
        path: String,
    },

    /// Start a sleeping or crashed service now, and wait for its health check.
    Wake { project: String, service: String },

    /// The containers serving a service (the main one and its replicas), with
    /// the server each runs on. Change how many with `fundaia settings …
    /// --replicas`.
    Replicas { project: String, service: String },

    /// Dependency audits by Claude Code, and the pull request that fixes them.
    Security {
        #[command(subcommand)]
        command: SecurityCommand,
    },

    /// Open a GitHub issue about an incident, a failed deployment or a security scan.
    ///
    /// Asking twice about the same thing answers the first issue.
    Issue {
        #[arg(value_parser = ["incident", "deployment", "security-scan"])]
        kind: String,
        /// The incident, deployment or scan id.
        id: String,
    },

    /// The pipelines of a project, written in `.fundaia/workflows/*.yml` and run here.
    ///
    /// GitHub Actions' file format without GitHub Actions. A push, a schedule
    /// or `workflows run` makes a run, each job is one container of the image
    /// it names, and the log is read back per step.
    Workflows {
        #[command(subcommand)]
        command: WorkflowCommand,
    },

    /// What a service keeps getting wrong, folded and counted.
    Incidents {
        project: String,
        service: String,

        /// Include the ones already resolved or ignored.
        #[arg(long)]
        decided: bool,
    },

    /// Commits waiting for somebody to say they may deploy.
    ///
    /// A push from outside the workspace is held rather than deployed, the way
    /// Railway holds one from outside the team. Whoever pushed is not a member
    /// here, or GitHub matched no account to their commit at all, which is
    /// almost always a `git config user.email` nobody added to their account.
    Approvals {
        project: String,

        /// One service. Omit for everything waiting in the project.
        service: Option<String>,
    },

    /// Approve a held commit and deploy it.
    Approve {
        /// The id `approvals` prints.
        id: String,
    },

    /// Refuse a held commit. It is never offered again.
    Reject {
        /// The id `approvals` prints.
        id: String,
    },

    /// Ask the platform to fix an incident now, or a failed deployment.
    ///
    /// `fix <id>` for an incident; `fix deployment <project> <service> [N]` for
    /// a deployment.
    #[command(args_conflicts_with_subcommands = true, subcommand_negates_reqs = true)]
    Fix {
        /// The id `incidents` prints.
        #[arg(required = true)]
        id: Option<String>,

        #[command(subcommand)]
        command: Option<FixCommand>,
    },

    /// Record what you concluded about an incident.
    Incident {
        /// The id `incidents` prints.
        id: String,

        /// `resolved` if it is fixed, `ignored` to stop hearing about it, or
        /// `open` to put it back in play.
        #[arg(value_parser = ["resolved", "ignored", "open"])]
        status: String,
    },

    /// What the platform has tried to fix on its own, and how it is configured.
    Autofix(AutofixArgs),

    /// CPU and memory, now and over a window.
    Metrics {
        project: String,
        service: String,

        #[arg(long, default_value_t = 60)]
        minutes: u32,
    },

    /// Tokens and dollars an agent component has spent.
    #[command(alias = "usage")]
    Consumption {
        project: String,
        service: String,

        /// The window (24h, 7d, 30d or 90d).
        #[arg(long, default_value = "7d")]
        range: String,
    },

    /// Every prompt an agent has been asked, and what it is doing now.
    ///
    /// `prompts` is the alias because that is what somebody types when they
    /// want this and `activity` is already the project history.
    #[command(name = "agent-activity", alias = "prompts")]
    AgentActivity {
        project: String,
        service: String,

        /// The window (24h, 7d, 30d or 90d).
        #[arg(long, default_value = "24h")]
        range: String,

        /// Narrows the list to answered, failed or rejected. The counts do not move.
        #[arg(long)]
        outcome: Option<String>,
    },

    /// A service's environment variables.
    #[command(alias = "vars")]
    Variables {
        #[command(subcommand)]
        command: VariableCommand,
    },

    /// Variables written once that every service of a project receives. A
    /// service's own key of the same name wins; `--env` picks the environment.
    Shared {
        #[command(subcommand)]
        command: SharedCommand,
    },

    /// The rows inside a database component (its tables, a query, a change).
    ///
    /// PostgreSQL, MySQL, SQLite and ClickHouse components take SQL; MongoDB
    /// takes a JSON command document (`{"find": "users", "filter": {…}}`). `query` is
    /// read-only and the database itself refuses any write; `run` is the one
    /// path that writes, and `--preview` runs the statement and undoes it so
    /// the count says what a real run would touch, or says the engine cannot.
    #[command(alias = "sql")]
    Data {
        #[command(subcommand)]
        command: DataCommand,
    },

    /// Read access to a service's repository, when its owner is somebody else.
    ///
    /// A private repository belonging to another account is invisible to this
    /// platform until that account grants it, and GitHub reports the refusal as a
    /// 403 about *write* access on a command that asked to read. Only the owner
    /// can grant it, so `access request` emails them a link that does it, and the
    /// service redeploys itself the moment the permission lands.
    Access {
        #[command(subcommand)]
        command: AccessCommand,
    },

    /// Copies of a service's volume, and putting one back.
    #[command(alias = "backup")]
    Backups {
        #[command(subcommand)]
        command: BackupCommand,
    },

    /// Versiones nuevas de una base PostgreSQL del catálogo, para verlas con su
    /// tiempo estimado, actualizar esperando cada fase y volver atrás una mayor.
    Database {
        #[command(subcommand)]
        command: DatabaseCommand,
    },

    /// Hostnames a service answers on.
    Domains {
        #[command(subcommand)]
        command: DomainCommand,
    },

    /// Tu cuenta de Cloudflare conectada, para que Fundaia cree por ti los
    /// registros de tus dominios propios.
    ///
    /// Con una conexión que llegue a la zona, `fundaia domains add … --auto`
    /// crea el TXT de verificación y el CNAME sin que copies nada. Las
    /// conexiones son tuyas, no de la instancia.
    Dns {
        #[command(subcommand)]
        command: DnsCommand,
    },

    /// Wire one service to another.
    Connect {
        project: String,
        /// The service that will read the variables.
        service: String,
        /// The service it should be able to reach.
        provider: String,
    },

    /// Undo a connection. The consumer stops reading the provider's variables.
    Disconnect {
        project: String,
        /// The service that was reading the variables.
        service: String,
        /// The one it was reading them from.
        provider: String,
    },

    /// What a service could be connected to.
    Connectable { project: String, service: String },

    /// Directories that outlive the container.
    Volumes {
        #[command(subcommand)]
        command: VolumeCommand,
    },

    /// The Containerfile a service builds with.
    Recipe {
        #[command(subcommand)]
        command: RecipeCommand,
    },

    /// The routes a load balancer or an API gateway serves.
    Config {
        #[command(subcommand)]
        command: ConfigCommand,
    },

    /// What a service turned out to offer (framework, port, endpoints).
    #[command(alias = "offers")]
    Capabilities { project: String, service: String },

    /// The shared spaces this account belongs to.
    #[command(alias = "workspaces")]
    Workspace {
        #[command(subcommand)]
        command: WorkspaceCommand,
    },

    /// How much of the machine is left.
    Capacity,

    /// Change a service's settings. Only what you pass is touched.
    Settings(SettingsArgs),

    /// Publish a service on the internet, or take it off.
    ///
    /// Every service is always reachable inside its project by name; this is
    /// only about the hostname on top. A database behind an API wants none.
    Expose {
        project: String,
        service: String,

        /// Take it off the internet. Its domains are removed.
        #[arg(long)]
        off: bool,
    },

    /// Deployments across every project you can reach, with what is in flight
    /// now and what finished in the last 24 hours, newest first.
    ///
    /// Each row is one deployment, showing its project and service, its status,
    /// the six stages, why it ran and who ran it, the commit and how long it
    /// took. `--active` keeps what is queued, building or deploying; `--failed`
    /// what failed or crashed. `fundaia cancel <project> <service>` stops one
    /// in flight.
    Deployments {
        /// Only what is queued, building or deploying.
        #[arg(long, conflicts_with = "failed")]
        active: bool,

        /// Only what failed or crashed in the last 24 hours.
        #[arg(long)]
        failed: bool,

        #[arg(long, default_value_t = 50)]
        limit: usize,
    },

    /// A public status page for a project, showing each service as operational,
    /// degraded or down, its incidents and maintenance, and its uptime over 90
    /// days, at an unguessable address anyone can open without signing in.
    ///
    /// `on` publishes it and `off` withdraws it; nothing prints where it stands
    /// and what a visitor sees. Only the names of the services chosen appear.
    /// `incident` and `maintenance` tell visitors what is going on.
    #[command(args_conflicts_with_subcommands = true, subcommand_negates_reqs = true)]
    StatusPage(StatusPageArgs),

    /// What a project, or a whole workspace, has spent this month and what it
    /// will have spent by the end of it at the last 7 days' pace, per service.
    ///
    /// The month is the workspace's billing period, or the calendar month in
    /// Madrid without one. For a workspace it also says what will be billed
    /// beyond the usage the plan includes.
    #[command(alias = "costes")]
    Costs(CostsArgs),

    /// Los planes de la plataforma, con cuota, uso incluido, límites por servicio,
    /// precios por unidad y si quedan plazas. IVA incluido.
    ///
    /// La cuota incluye esa misma cantidad de uso; lo que pase de ahí se cobra
    /// por lo que se usa (memoria en uso, CPU consumida, lo que ocupan los
    /// volúmenes y la salida a internet). Se contrata en la web, en
    /// Facturación. `custom` gestiona los planes a medida.
    #[command(alias = "planes")]
    Plans(commands::plans::PlansArgs),

    /// Facturas, datos de facturación y registro fiscal.
    ///
    /// `invoices` lista las facturas de un espacio e `invoice email` reenvía
    /// una. `details` dice a nombre de quién salen y `details set` lo cambia.
    /// `ledger` es el registro del trimestre, solo para quien administra la
    /// instancia. El plan y el consumo están en `fundaia workspace billing`.
    #[command(alias = "facturacion")]
    Billing(commands::invoicing::BillingArgs),

    /// Los avisos de cambios en las condiciones, la privacidad o un precio que
    /// reciben los espacios con plan, por correo y en su panel. Se preparan,
    /// se miran los destinatarios, se prueban y se mandan confirmando cuántos.
    /// Solo para quien administra la instancia.
    #[command(alias = "avisos")]
    LegalNotices(commands::legal_notices::LegalNoticesArgs),

    /// A project's monthly budget. Show it, set it in euros or take it away.
    ///
    /// Every member is emailed, the project's webhooks told and the history
    /// written at 50, 80 and 100 %, once per month and amount. `--action sleep`
    /// also puts its application services to sleep at 100 % (never databases,
    /// catalogue components or anything with a volume) until a person wakes
    /// them.
    #[command(alias = "presupuesto")]
    Budget(BudgetArgs),

    /// Where to spend less, such as memory nobody uses, apps nobody visits that
    /// never sleep, idle environments, oversized volumes and idle replicas.
    /// Each with its monthly saving and the action that resolves it.
    ///
    /// `apply <id>` resolves one (`--action` to choose, `--confirm <slug>` to
    /// delete an environment); `dismiss <id>` hides it.
    #[command(alias = "ahorro")]
    Savings(SavingsArgs),

    /// The weekly digest each member receives on Mondays at 08:00 (Madrid).
    #[command(alias = "resumen")]
    Digest {
        #[command(subcommand)]
        command: DigestCommand,
    },

    /// The status page of this instance, at /estado, with its own components
    /// measured live, its incidents and its maintenance. Anyone can read it;
    /// only an owner of the instance posts with `incident` and `maintenance`.
    PlatformStatus {
        #[command(subcommand)]
        command: Option<StatusTimelineCommand>,
    },

    /// Preview environments, where each pull request opened on a repository the
    /// project builds gets `pr-<number>`, deleted when it closes. `on` or `off`
    /// turns them on or off; nothing prints where they stand.
    Previews {
        project: String,

        #[arg(value_parser = ["on", "off"])]
        switch: Option<String>,
    },

    /// Commands a service runs on a schedule (cron, UTC) in its running
    /// container, and how each run went.
    Tasks {
        #[command(subcommand)]
        command: TasksCommand,
    },

    /// The files in a service's volumes, read from its running container.
    Files {
        #[command(subcommand)]
        command: FilesCommand,
    },

    /// Ask the registry for a newer image behind a service's tag now, and
    /// deploy it if there is one. For a registry image or a catalogue component.
    Pull { project: String, service: String },

    /// Run a command on this machine with the service's variables, resolved as
    /// its container gets them, for example `fundaia run tienda web -- npm run
    /// dev`. Nothing is written to disk and no value is printed; sealed and
    /// write-only variables stay out. The command's exit code is ours.
    Run {
        project: String,
        service: String,

        /// Print the variables as `export` lines instead of running anything,
        /// values included. For `eval "$(fundaia run tienda web --print)"`.
        #[arg(long, conflicts_with = "command")]
        print: bool,

        /// The command, after `--` so its own flags are not read as ours.
        #[arg(
            trailing_var_arg = true,
            allow_hyphen_values = true,
            required_unless_present = "print"
        )]
        command: Vec<String>,
    },

    /// Open your shell ($SHELL, or sh) with the service's variables, as `run`
    /// does. $FUNDAIA_SHELL says which project, service and environment, for
    /// a prompt; `exit` goes back.
    Shell { project: String, service: String },

    /// Run one command in a service's running container and print what it
    /// printed. `fundaia exec tienda api -- ls -la /app`. Secrets come back
    /// masked; 60 seconds at most. The project's history keeps the program's
    /// name, never its arguments.
    Exec {
        project: String,
        service: String,

        /// The command, after `--` so its own flags are not read as ours.
        #[arg(trailing_var_arg = true, allow_hyphen_values = true, required = true)]
        command: Vec<String>,
    },

    /// Show visitors a maintenance page instead of the service, which keeps
    /// running. Nothing restarts; `--off` serves it again.
    Maintenance {
        project: String,
        service: String,

        /// Serve the service again.
        #[arg(long)]
        off: bool,

        /// What visitors read, up to 500 characters.
        #[arg(long)]
        message: Option<String>,
    },

    /// Ask every visitor for a username and password before anything reaches
    /// the service. The service never sees the credential.
    Protect {
        project: String,
        service: String,

        /// The username visitors type.
        #[arg(long)]
        user: String,

        /// 8 to 72 characters. Asked at the keyboard, or read from a pipe,
        /// when not given here.
        #[arg(long, env = "FUNDAIA_SERVICE_PASSWORD", hide_env_values = true)]
        password: Option<String>,
    },

    /// Remove the password, so anybody with the address reaches it again.
    Unprotect { project: String, service: String },

    /// The last requests the gateway answered for a public service, showing
    /// when, the method, the path (the query's names, never its values), the
    /// status, the time, the client's address, and whether the gateway itself
    /// refused it. The last 500 are kept in memory; `-f` follows them as they
    /// arrive.
    Requests(RequestsArgs),

    /// Let only these IP addresses or networks reach a public service; the
    /// rest get a 403 from the gateway, before anything wakes. The list
    /// becomes exactly these unless `--add`.
    Allow(AllowArgs),

    /// At most this many requests per minute from each client address to a
    /// public service (`600/min`); the rest get a 429 with Retry-After.
    /// `off` removes the limit.
    Ratelimit {
        project: String,
        service: String,

        /// Requests per minute from each address, 1 to 100000, or off.
        rate: String,
    },

    /// Encryption at rest for a storage service's buckets.
    Encrypt {
        project: String,
        service: String,

        /// Turn it off instead. What is already encrypted stays encrypted.
        #[arg(long)]
        off: bool,
    },

    /// Remove a service and everything under it, in every environment.
    ///
    /// The name belongs to the project, so the deletion does too. To be rid of
    /// one environment's copy only, `env rm` that environment.
    Delete {
        project: String,
        service: String,

        /// The service's own name, typed back.
        #[arg(long)]
        confirm: Option<String>,
    },

    /// Monitors check a service's path or any public URL every 30 seconds to 10
    /// minutes, or wait for a cron job, backup or worker that pings an address.
    ///
    /// After some failures in a row a monitor is down, so the workspace is
    /// emailed and the project's webhooks get `monitor-down`, then `monitor-up`
    /// when it answers again. A sleeping service is skipped unless the monitor
    /// asks to wake it, and a check never keeps a service awake. A heartbeat
    /// (`--heartbeat`) is down when its ping is later than its grace, or when
    /// the job reports a failure.
    Monitors {
        #[command(subcommand)]
        command: MonitorCommand,
    },

    /// Alerts on a service, for a pattern in what it prints or for its 5xx rate
    /// or p95 latency at the gateway over the last five minutes.
    ///
    /// Firing and resolving email the workspace, post `log-alert`,
    /// `error-rate-high` or `latency-high` (and their `-resolved`) to the
    /// project's webhooks and land in its history.
    Alerts {
        #[command(subcommand)]
        command: AlertCommand,
    },
    /// The rules the gateway applies to a public service (redirects, response
    /// headers, CORS, path routes and error pages). `--try` says what it would
    /// do with an address, without sending anything.
    Rules(RulesArgs),

    /// Redirects the gateway answers itself, without waking the service, either
    /// from one of its hostnames to another host, keeping path and query, or
    /// from a path (`/old`, `/blog/*` with `:splat` in the target).
    Redirects {
        #[command(subcommand)]
        command: RedirectCommand,
    },

    /// Headers the gateway adds to every answer of a public service, its own
    /// pages included, where they never replace the gateway's own.
    Headers {
        #[command(subcommand)]
        command: HeaderCommand,
    },

    /// Which browser origins may call a public service. The gateway answers the
    /// preflight without waking it and replaces the service's own CORS headers.
    Cors(CorsArgs),

    /// Send a path prefix of a service's hostnames to another public service of
    /// the same environment, as if asked by its own host. Longest prefix first.
    Routes {
        #[command(subcommand)]
        command: RouteCommand,
    },

    /// Custom HTML for the gateway's own 502, 503 and 504, shown to browsers,
    /// and the waiting page a browser sees while a sleeping service wakes.
    ErrorPage(ErrorPageArgs),

    /// Freeze deployments now, until a moment, or on a recurring window.
    ///
    /// While frozen, what deploys on its own (a push, a tag, a new image, a
    /// deploy hook, a scheduled deploy, an automatic promotion) waits and goes
    /// out when the freeze ends; a deploy by hand needs `--force`, and the
    /// override stays in the history. Rollbacks and restarts are never frozen.
    Freeze {
        #[command(subcommand)]
        command: FreezeCommand,
    },

    /// Restarts, deploys, sleeps and wakes of a service at a moment or on a
    /// cron (UTC). Not `tasks`, which run commands inside the container.
    Schedule {
        #[command(subcommand)]
        command: ScheduleCommand,
    },

    /// Ask Fundaia's assistant in plain words. It investigates with your own
    /// permissions and answers with what it found.
    ///
    /// A change it suggests (a deploy, a variable, a monitor) runs only after
    /// you answer y to it in a terminal; with --json or without a terminal it
    /// stays pending, never confirmed on its own. It needs the instance's
    /// ANTHROPIC_API_KEY and each answer is paid from the workspace's prepaid
    /// credit.
    Ask(AskArgs),

    /// Find anything by name across every project you can see, including
    /// projects, services, environments, deployments (sha prefix, commit
    /// message or author), domains, variable names, monitors, workflow runs and
    /// guides.
    Search(SearchArgs),
    /// The community forum of this instance, with questions, ideas and
    /// projects, readable by anyone and indexed by search engines.
    ///
    /// Without a subcommand, the conversations of the moment, pinned first.
    /// Writing needs a signed-in account; at most five conversations and thirty
    /// replies an hour, instance owners excepted (exit 8 says when to retry).
    Forum(ForumArgs),

    /// El chat del equipo de un proyecto, con canales, hilos, reacciones,
    /// menciones y mensajes fijados.
    ///
    /// Sin subcomando, la bandeja con lo que no has leído en cada proyecto y
    /// dónde te mencionaron; con --project, los canales de ese proyecto. #general
    /// existe en todos, y en él Fundaia avisa por sí sola de despliegues, caídas,
    /// monitores y alertas. Una mención se escribe @login o @Nombre (o
    /// <@usr_…>), @todos avisa a todo el equipo y T-12 enlaza la tarjeta.
    Chat(ChatArgs),

    /// El tablero kanban de un proyecto, con tarjetas T-1, T-2… en Por hacer, En
    /// curso, En revisión y Hecho.
    ///
    /// Sin subcomando, el tablero por columnas con el resumen. Un commit que
    /// nombra T-12 la lleva a En revisión cuando llega a producción, y "cierra
    /// T-12" (closes, fixes, arregla, resuelve) a Hecho.
    Board(BoardArgs),

    /// Correo de un proyecto (envíos, dominios con DKIM, claves de la API
    /// fundaia-send, audiencias, difusiones, plantillas, webhooks y
    /// correo entrante).
    ///
    /// Sin subcomando, el resumen de cómo sale el correo (en el modo de pruebas,
    /// nada sale de la plataforma), lo que falta para empezar, los últimos 30
    /// días, la dirección de la API y el SMTP. Un dominio envía cuando sus
    /// registros DNS verifican; una clave se imprime una sola vez.
    Email(commands::email::EmailArgs),
}

#[derive(Args)]
struct ChatArgs {
    #[command(subcommand)]
    command: Option<ChatCommand>,

    /// El proyecto, por su id, slug o nombre. Sin él, el único que ves.
    #[arg(long, global = true, value_name = "PROYECTO")]
    project: Option<String>,
}

#[derive(Subcommand)]
enum ChatCommand {
    /// Lo que no has leído en cada proyecto, por canal, y los últimos mensajes
    /// que te mencionan.
    Inbox,

    /// Los canales de un proyecto con lo que no has leído, los archivados y el
    /// equipo al que puedes mencionar.
    Channels,

    /// Los últimos mensajes de un canal (#general si no dices cuál), del más
    /// antiguo al más nuevo, o un hilo entero con --thread. Leer no marca nada
    /// como leído salvo con --mark-read.
    Read(ChatReadArgs),

    /// Escribe un mensaje en Markdown con tu nombre, en un canal o en un hilo.
    /// `-` lee el texto de la entrada estándar.
    Send(ChatSendArgs),

    /// Cambia el texto de un mensaje tuyo. `-` lo lee de la entrada estándar.
    Edit {
        /// El mensaje (msg_…).
        message: String,

        /// El texto nuevo.
        #[arg(required = true, value_name = "TEXTO")]
        text: Vec<String>,
    },

    /// Borra un mensaje tuyo (nadie más puede). En su sitio queda "mensaje
    /// borrado", sus respuestas siguen y a los 30 días su texto se borra del todo.
    Delete {
        /// El mensaje (msg_…).
        message: String,

        /// El id del mensaje, repetido.
        #[arg(long, value_name = "MENSAJE")]
        confirm: Option<String>,
    },

    /// Pon tu reacción a un mensaje, o quítala si ya estaba. Puede ser 👍 🎉 ❤️ 👀 🚀 😂 🙏 o ✅.
    React {
        /// El mensaje (msg_…).
        message: String,

        emoji: String,
    },

    /// Fija un mensaje en su canal (una decisión, un enlace que todos buscan), o
    /// quítalo con --unpin.
    Pin {
        /// El mensaje (msg_…).
        message: String,

        /// Deja de fijarlo.
        #[arg(long)]
        unpin: bool,
    },

    /// Busca palabras en todos los canales de un proyecto, lo más nuevo primero.
    Search {
        #[arg(required = true, value_name = "PALABRAS")]
        words: Vec<String>,
    },

    /// Abre un canal, con un nombre de minúsculas, números y guiones (frontend, incidencias).
    ChannelAdd(ChatChannelAddArgs),

    /// Renombra un canal, cambia su tema o de qué avisa, o archívalo y
    /// recupéralo. #general no cambia de nombre ni se archiva.
    ChannelEdit(ChatChannelEditArgs),
}

#[derive(Args)]
struct ChatReadArgs {
    /// El canal, por nombre (con o sin #) o id. general si no dices cuál.
    #[arg(value_name = "CANAL")]
    channel: Option<String>,

    /// Los mensajes anteriores a este (msg_…), para leer hacia atrás.
    #[arg(long, value_name = "MENSAJE", conflicts_with = "thread")]
    before: Option<String>,

    /// Cuántos mensajes, como mucho.
    #[arg(long, value_name = "N", conflicts_with = "thread")]
    limit: Option<u32>,

    /// Un hilo entero, con el mensaje y todas sus respuestas.
    #[arg(long, value_name = "MENSAJE", conflicts_with = "channel")]
    thread: Option<String>,

    /// Marca como leído lo que muestra.
    #[arg(long)]
    mark_read: bool,
}

#[derive(Args)]
struct ChatSendArgs {
    /// El mensaje, en Markdown; `-` lo lee de la entrada estándar.
    #[arg(required = true, value_name = "TEXTO")]
    text: Vec<String>,

    /// El canal, por nombre o id. general si no dices cuál; con --thread, el
    /// del hilo.
    #[arg(long, value_name = "CANAL")]
    channel: Option<String>,

    /// Responde en el hilo de este mensaje (msg_…).
    #[arg(long, value_name = "MENSAJE")]
    thread: Option<String>,
}

#[derive(Args)]
struct ChatChannelAddArgs {
    #[arg(value_name = "NOMBRE")]
    name: String,

    /// De qué va el canal, en una línea.
    #[arg(long)]
    topic: Option<String>,

    /// Qué le cuenta Fundaia, que puede ser all (despliegues, caídas, monitores,
    /// alertas), failures (solo lo que falla) o none (nada, lo normal).
    #[arg(long, value_parser = ["all", "failures", "none"])]
    announces: Option<String>,
}

#[derive(Args)]
struct ChatChannelEditArgs {
    /// El canal, por nombre o id.
    #[arg(value_name = "CANAL")]
    channel: String,

    /// Su nombre nuevo.
    #[arg(long)]
    name: Option<String>,

    /// Su tema nuevo; '' lo deja sin tema.
    #[arg(long)]
    topic: Option<String>,

    /// all, failures o none.
    #[arg(long, value_parser = ["all", "failures", "none"])]
    announces: Option<String>,

    /// Archívalo, para que deje de salir en la lista y nadie escriba en él.
    #[arg(long, conflicts_with = "restore")]
    archive: bool,

    /// Recupera un canal archivado.
    #[arg(long)]
    restore: bool,
}

#[derive(Args)]
struct BoardArgs {
    #[command(subcommand)]
    command: Option<BoardCommand>,

    /// El proyecto, por su id, slug o nombre. Sin él, el único que ves.
    #[arg(long, global = true, value_name = "PROYECTO")]
    project: Option<String>,

    /// Solo las tarjetas de alguien, que puede ser me, nadie (sin asignar), un
    /// email, un login o un nombre.
    #[arg(long, value_name = "PERSONA")]
    assignee: Option<String>,

    /// Solo las que llevan esta etiqueta.
    #[arg(long, value_name = "ETIQUETA")]
    label: Option<String>,

    /// Solo las de un servicio.
    #[arg(long, value_name = "SERVICIO")]
    service: Option<String>,

    /// Palabras del título o de la descripción, o un T-12.
    #[arg(long, value_name = "PALABRAS")]
    search: Option<String>,
}

#[derive(Subcommand)]
enum BoardCommand {
    /// Una tarjeta entera, con su descripción y su historia (movimientos,
    /// asignaciones, comentarios y los despliegues que la nombraron).
    Show {
        /// T-12, 12 o su id (crd_…).
        card: String,
    },

    /// Añade una tarjeta (a Por hacer si no dices otra columna) y dice su T-n.
    Add(BoardAddArgs),

    /// Mueve una tarjeta de columna, a todo, doing, review o done (o por-hacer,
    /// en-curso, revision, hecho).
    Move {
        /// T-12, 12 o su id (crd_…).
        card: String,

        #[arg(value_name = "COLUMNA")]
        column: String,

        /// Su sitio en la columna, desde 0 arriba del todo.
        #[arg(long, value_name = "N")]
        position: Option<u32>,
    },

    /// Cambia lo que pases y deja el resto como está.
    Edit(BoardEditArgs),

    /// Archiva una tarjeta, que sale del tablero hasta que `board restore` la devuelve.
    Archive {
        /// T-12, 12 o su id (crd_…).
        card: String,
    },

    /// Devuelve al tablero una tarjeta archivada.
    Restore {
        /// T-12, 12 o su id (crd_…).
        card: String,
    },

    /// Añade un comentario en Markdown a la historia de una tarjeta. `-` lo lee
    /// de la entrada estándar.
    Comment {
        /// T-12, 12 o su id (crd_…).
        card: String,

        #[arg(required = true, value_name = "TEXTO")]
        text: Vec<String>,
    },

    /// Las tarjetas archivadas del proyecto.
    Archived,
}

#[derive(Args)]
struct BoardAddArgs {
    /// El título.
    #[arg(required = true, value_name = "TÍTULO")]
    title: Vec<String>,

    /// todo, doing, review o done (o por-hacer, en-curso, revision, hecho).
    #[arg(long, value_name = "COLUMNA")]
    column: Option<String>,

    /// low, normal, high o urgent (o baja, alta, urgente). normal si no dices.
    #[arg(long, value_name = "PRIORIDAD")]
    priority: Option<String>,

    /// Quién la lleva, que puede ser me, un email, un login o un nombre del equipo.
    #[arg(long, value_name = "PERSONA")]
    assignee: Option<String>,

    /// El servicio del que va, por su id, slug o nombre.
    #[arg(long, value_name = "SERVICIO")]
    service: Option<String>,

    /// Una etiqueta (bug, frontend, cliente); repite la opción o sepáralas con
    /// comas.
    #[arg(long = "label", value_name = "ETIQUETA", value_delimiter = ',')]
    labels: Option<Vec<String>>,

    /// Para cuándo, como 2026-11-03.
    #[arg(long, value_name = "FECHA")]
    due: Option<String>,

    /// La descripción, en Markdown; `-` la lee de la entrada estándar.
    #[arg(long, value_name = "TEXTO")]
    body: Option<String>,

    /// Hazla de un mensaje del chat (msg_…). Lo copia como descripción, un fallo
    /// pasa a prioridad alta con su servicio, y el canal se entera.
    #[arg(long, value_name = "MENSAJE")]
    from_message: Option<String>,
}

#[derive(Args)]
struct BoardEditArgs {
    /// T-12, 12 o su id (crd_…).
    card: String,

    /// El título nuevo.
    #[arg(long, value_name = "TÍTULO")]
    title: Option<String>,

    /// La descripción nueva, en Markdown; `-` la lee de la entrada estándar.
    #[arg(long, value_name = "TEXTO")]
    body: Option<String>,

    /// low, normal, high o urgent (o baja, alta, urgente).
    #[arg(long, value_name = "PRIORIDAD")]
    priority: Option<String>,

    /// Quién la lleva; '' la deja sin nadie.
    #[arg(long, value_name = "PERSONA")]
    assignee: Option<String>,

    /// El servicio del que va; '' la desvincula.
    #[arg(long, value_name = "SERVICIO")]
    service: Option<String>,

    /// Todas sus etiquetas, que sustituyen a las que tiene; '' las quita.
    #[arg(long = "label", value_name = "ETIQUETA", value_delimiter = ',')]
    labels: Option<Vec<String>>,

    /// Para cuándo, como 2026-11-03; '' quita la fecha.
    #[arg(long, value_name = "FECHA")]
    due: Option<String>,
}

#[derive(Args)]
struct ChangelogArgs {
    /// One version, with or without its `v`. The running one by default.
    ///
    /// Positional, and named `release` in the code, because `--version` is
    /// clap's and `propagate_version` hands it to every subcommand, so an
    /// argument called `version` collides with it before the parser is even
    /// built. The word somebody types is still a version.
    #[arg(value_name = "VERSION")]
    release: Option<String>,

    /// Every version, newest first.
    #[arg(long)]
    all: bool,

    /// What was published after a version, which is everything an upgrade brought.
    #[arg(long)]
    since: Option<String>,

    /// How many to show.
    #[arg(short = 'n', long)]
    count: Option<usize>,

    /// Which versions have run here, and since when.
    ///
    /// A different question from the changelog, which says what was published,
    /// while this says what was on this machine.
    #[arg(long)]
    history: bool,

    /// What the platform itself brought, read from the instance.
    ///
    /// The releases the instance publishes at /novedades, newest first, showing
    /// the newest by default, or one version, --since, --all or -n. It asks the
    /// profile's instance (or --url) and needs no token.
    #[arg(long, conflicts_with = "history")]
    platform: bool,
}

#[derive(Args)]
struct AgentArgs {
    project: String,
    service: String,

    /// A model from `fundaia templates`.
    #[arg(long)]
    model: Option<String>,

    /// low, medium, high, xhigh or max.
    #[arg(long)]
    effort: Option<String>,

    /// A new token from `claude setup-token`. Replaces the one it has.
    #[arg(long = "setup-token")]
    setup_token: Option<String>,
}

#[derive(Args)]
struct CommitArgs {
    project: String,
    service: String,

    /// The commit hash, abbreviated or whole.
    commit: Option<String>,

    /// One file, by the path the list reports.
    #[arg(long)]
    file: Option<String>,

    /// The list of files and nothing else.
    #[arg(long)]
    stat: bool,
}

#[derive(Args)]
struct ForumArgs {
    #[command(subcommand)]
    command: Option<ForumCommand>,

    /// Only one category (anuncios, ayuda, ideas, proyectos or general).
    #[arg(long, value_name = "CATEGORIA")]
    category: Option<String>,

    /// recent (last activity, the default), top (votes) or unanswered (no reply
    /// yet, or a question without an accepted answer).
    #[arg(long, value_parser = ["recent", "top", "unanswered"])]
    sort: Option<String>,

    /// Words to look for in titles and bodies.
    #[arg(long)]
    search: Option<String>,

    /// Which page of twenty, from 1.
    #[arg(long)]
    page: Option<u32>,
}

#[derive(Subcommand)]
enum ForumCommand {
    /// One conversation in full, with its message, every reply and its votes,
    /// and the answer that solved it. Takes the id (thr_…) or the forum
    /// address.
    Show { thread: String },

    /// Open a conversation. The message comes from --body, --file or stdin.
    Post(ForumPostArgs),

    /// Reply to a conversation. The message comes from --body, --file or stdin.
    Reply(ForumReplyArgs),

    /// Vote for a conversation (thr_…) or a reply (rpl_…); voting again takes
    /// the vote back. Your own posts cannot be voted.
    Vote { post: String },

    /// Mark the reply that solves an ayuda question. Only whoever asked or an
    /// owner of the instance may.
    Solve {
        thread: String,

        /// The reply that solves it (rpl_…).
        reply: Option<String>,

        /// Unmark the accepted answer instead.
        #[arg(long, conflicts_with = "reply")]
        clear: bool,
    },

    /// Pin a conversation, lock it to replies or hide it (instance owner only).
    Moderate(ForumModerateArgs),
}

#[derive(Args)]
struct ForumPostArgs {
    /// anuncios (instance owner only), ayuda, ideas, proyectos or general.
    #[arg(long, value_name = "CATEGORIA")]
    category: String,

    /// What someone with the same question would search, in 5 to 120 characters.
    #[arg(long)]
    title: String,

    /// The message, in Markdown.
    #[arg(long, conflicts_with = "file")]
    body: Option<String>,

    /// Read the message from this file.
    #[arg(long)]
    file: Option<std::path::PathBuf>,
}

#[derive(Args)]
struct ForumReplyArgs {
    thread: String,

    /// The reply, in Markdown.
    #[arg(long, conflicts_with = "file")]
    body: Option<String>,

    /// Read the reply from this file.
    #[arg(long)]
    file: Option<std::path::PathBuf>,
}

#[derive(Args)]
struct ForumModerateArgs {
    thread: String,

    /// Pin it to the top of its lists.
    #[arg(long, conflicts_with = "unpin")]
    pin: bool,

    /// Stop pinning it.
    #[arg(long)]
    unpin: bool,

    /// Close it to new replies and edits.
    #[arg(long, conflicts_with = "unlock")]
    lock: bool,

    /// Open it to replies again.
    #[arg(long)]
    unlock: bool,

    /// Hide it from everyone but the instance's owners, and from search engines.
    #[arg(long, conflicts_with = "unhide")]
    hide: bool,

    /// Show it again.
    #[arg(long)]
    unhide: bool,
}

fn either(on: bool, off: bool) -> Option<bool> {
    if on {
        Some(true)
    } else if off {
        Some(false)
    } else {
        None
    }
}

#[derive(Subcommand)]
enum SkillCommand {
    /// Print the skill.
    Show,
    /// Write it where Claude Code finds it.
    Install {
        /// Into `.claude/skills/` of the current directory instead of your home.
        #[arg(long)]
        project: bool,
    },
    /// Where `install` would write it.
    Path {
        #[arg(long)]
        project: bool,
    },
}
#[derive(Subcommand)]
enum WorkspaceCommand {
    /// The spaces you are in.
    List,

    /// Who shares a space, and who has been invited to.
    #[command(alias = "who")]
    Members { workspace: Option<String> },

    /// The prepaid credit the agents of a space run on.
    #[command(alias = "saldo")]
    Credits { workspace: Option<String> },

    /// La facturación de un espacio en este periodo, con su plan, lo consumido,
    /// lo incluido, el exceso, la previsión al cerrar el periodo y el desglose
    /// por servicio con su salida a internet.
    #[command(alias = "facturacion")]
    Billing {
        /// El espacio, por su id, slug o nombre. Sin él, el primero.
        #[arg(value_name = "ESPACIO")]
        workspace: Option<String>,
    },

    /// Withdraw from the platform subscription within 14 days of starting it (EU right of
    /// withdrawal). It is cancelled at once and the days not used are refunded.
    #[command(alias = "desistir")]
    Withdraw {
        workspace: Option<String>,

        /// The space's slug or name, to show you mean it.
        #[arg(long)]
        confirm: Option<String>,
    },

    /// Invite somebody by email, or send a pending invitation again with a new week to accept it.
    /// The link in the earlier email stops working.
    Invite {
        email: String,

        #[arg(long)]
        workspace: Option<String>,

        /// Let them invite others too.
        #[arg(long)]
        admin: bool,
    },

    /// Withdraw an invitation that has not been accepted.
    Revoke {
        /// The id shown by `members`.
        invitation_id: String,

        #[arg(long)]
        workspace: Option<String>,
    },

    /// Remove somebody from the space.
    Remove {
        /// The user id shown by `members`.
        user_id: String,

        #[arg(long)]
        workspace: Option<String>,
    },

    /// Whether a space is closing, until when its data can be downloaded, and
    /// how long its billing is kept.
    Closure { workspace: Option<String> },

    /// Close a space. Its services stop now and, 30 days later, its projects,
    /// volumes and copies are deleted. Billing is kept six years. Admins only.
    Close {
        workspace: String,

        /// The space's name or slug, typed back.
        #[arg(long)]
        confirm: Option<String>,
    },

    /// Undo `close` while its 30 days run. A space whose subscription ended
    /// reopens by subscribing again.
    Reopen { workspace: String },

    /// Require a second factor of every member (`on`) or stop (`off`).
    ///
    /// Members without a passkey or a TOTP reach none of the space's projects
    /// until they add one; `members` shows who has one. Admins only.
    #[command(name = "2fa")]
    SecondFactor {
        #[arg(value_parser = ["on", "off"])]
        switch: String,

        #[arg(long)]
        workspace: Option<String>,
    },
}

#[derive(Subcommand)]
enum ProjectCommand {
    /// Create one.
    New {
        name: String,

        #[arg(long)]
        description: Option<String>,

        /// Which shared space it belongs to. Yours, if you say nothing.
        #[arg(long)]
        workspace: Option<String>,
    },

    /// Change its name, its description, or both.
    Rename {
        project: String,
        /// The new name. Leave it out to only change the description.
        name: Option<String>,

        #[arg(long)]
        description: Option<String>,
    },

    /// What deleting it would take, without deleting anything.
    ///
    /// Each environment's services with their volumes and the space they use,
    /// their domains and their backups, the volumes no service holds, and
    /// whether variables of other projects still point in, which stops the
    /// deletion.
    Deletion { project: String },

    /// Delete it, with everything under it. There is no archive.
    ///
    /// Without `--confirm` it lists what would go, as `project deletion` does,
    /// and deletes nothing.
    Delete {
        project: String,

        /// The project's own name, typed back.
        #[arg(long)]
        confirm: Option<String>,
    },

    /// Hand it to another shared space, which is the whole of sharing it.
    Move { project: String, workspace: String },

    /// Star it, so it comes first in your lists, and only in yours.
    Star { project: String },

    /// Take the star away.
    Unstar { project: String },

    /// Its picture. Say which it is, upload one, look for a logo in its repositories, or remove it.
    Picture {
        project: String,

        /// An image to upload, in PNG, JPEG, WebP, GIF, SVG or ICO and up to 512 KB.
        #[arg(long, conflicts_with_all = ["find", "remove"])]
        file: Option<std::path::PathBuf>,

        /// Look for a logo, icon or favicon in the GitHub repositories of its services.
        #[arg(long, conflicts_with = "remove")]
        find: bool,

        /// Take the picture away; its initial is drawn instead.
        #[arg(long)]
        remove: bool,
    },

    /// Its notes, in Markdown. Print them, or replace them from a file (`-` reads stdin).
    Notes {
        project: String,

        /// Replace the notes with this file's text; `-` reads it from stdin.
        #[arg(long, value_name = "FILE", conflicts_with = "clear")]
        set: Option<String>,

        /// Empty the notes.
        #[arg(long)]
        clear: bool,
    },
}

#[derive(Subcommand)]
enum HookCommand {
    /// The deploy hooks of a service, each with its name, a hint of the token and its last call.
    List { project: String, service: String },

    /// Make one, and print its URL once.
    ///
    /// The URL is the credential. A `POST` to it deploys the service, with no
    /// account and no token. Keep it where you keep your CI secrets.
    Add {
        project: String,
        service: String,
        /// Who will call it, to recognise it later, such as `GitHub Actions` or `CMS`.
        name: String,
    },

    /// Revoke one, so its URL answers 404 from then on.
    Rm {
        project: String,
        service: String,
        /// Its name or id, as `hooks list` shows it.
        hook: String,
    },
}

#[derive(Subcommand)]
enum WebhookCommand {
    /// Post a project's events to a URL.
    ///
    /// Slack, Discord, Microsoft Teams (an incoming webhook or a Workflows
    /// URL), Google Chat (a space webhook) and Telegram are recognised from the
    /// URL. For Telegram, paste
    /// `https://api.telegram.org/bot<token>/sendMessage?chat_id=<chat>`. The
    /// bot token is kept sealed and never shown back. Any other address gets
    /// JSON signed with HMAC-SHA256 in `X-Fundaia-Signature`, and the secret is
    /// printed once. Every event unless `--events` narrows it.
    Add {
        project: String,
        url: String,

        /// What to call it. The service it posts to (Slack, Telegram…) or the
        /// host, unless said.
        #[arg(long)]
        name: Option<String>,

        /// slack, discord, telegram, teams, googlechat or json. Guessed from
        /// the URL, unless said.
        #[arg(long)]
        format: Option<String>,

        /// Which events, comma-separated, among deployment-succeeded,
        /// deployment-failed, service-crashed, service-recovered,
        /// workflow-failed and task-failed.
        #[arg(long, value_delimiter = ',')]
        events: Vec<String>,
    },

    /// Rename it, change its events, or pause and resume it.
    Set {
        project: String,
        webhook: String,

        #[arg(long)]
        name: Option<String>,

        /// The events it announces from now on, comma-separated.
        #[arg(long, value_delimiter = ',')]
        events: Option<Vec<String>>,

        /// Stop posting without forgetting it.
        #[arg(long, conflicts_with = "resume")]
        pause: bool,

        #[arg(long)]
        resume: bool,
    },

    /// Stop posting to it and forget its URL and secret.
    Rm { project: String, webhook: String },

    /// Send a sample message now and say whether it arrived.
    Test { project: String, webhook: String },
}

#[derive(Subcommand)]
enum DrainsCommand {
    /// Ship a project's logs to a destination.
    ///
    /// `--kind betterstack --secret <source token>`, `--kind axiom --dataset
    /// <name> --secret <token>`, `--kind datadog --site datadoghq.eu --secret
    /// <API key>`, `--kind loki --endpoint <push URL> [--user <id> --secret
    /// <password>]`, `--kind otlp --endpoint <URL> [--header 'K: V']` or
    /// `--kind http --endpoint <URL> [--header 'K: V']`. The secret is sealed
    /// and never shown again.
    Add(DrainAddArgs),

    /// Rename it, narrow what it carries, pause or resume it, or replace its
    /// destination or secret.
    Set(DrainSetArgs),

    /// Send one test line now and say what the destination answered.
    Test { project: String, drain: String },

    /// Stop shipping to it and forget its destination and secret.
    Rm { project: String, drain: String },
}

#[derive(Subcommand)]
enum SiteCommand {
    /// Visitors, pages, sources, campaigns, devices and countries of the
    /// public website, and the sign-up funnel, which says how many new accounts
    /// reached each step. With --json, the report as the server gives it.
    Analytics(SiteAnalyticsArgs),

    /// Take one account out of the measurement, for whoever objects to it. It
    /// forgets how the account arrived, deletes the sign-up steps of the
    /// workspaces it created and never records them again. Owner only.
    Exclude {
        /// The email of the account, or its id (usr_…).
        account: String,

        /// The same account, typed back.
        #[arg(long)]
        confirm: Option<String>,
    },
}

#[derive(Args)]
struct SiteAnalyticsArgs {
    /// 24h, 7d, 30d, 90d or 12m.
    #[arg(long, default_value = "7d", value_parser = commands::analytics::RANGES)]
    range: String,
}

#[derive(Subcommand)]
enum ServersCommand {
    /// Every server with its state, free memory, CPUs, environments and
    /// containers, plus the moves still running.
    List,

    /// One server, with what it measured last and the environments it holds.
    Show { server: String },

    /// Add a machine to deploy onto. It needs rootless podman with
    /// `systemctl --user enable --now podman.socket`, lingering for that user
    /// and this machine's SSH key authorised. The connection is tried first.
    Add(ServerAddArgs),

    /// Stop placing new environments on a server. What runs there stays.
    Cordon { server: String },

    /// Let a cordoned or drained server take new environments again.
    Uncordon { server: String },

    /// Automatic failover. When the server has not answered for five minutes,
    /// its environments without volumes are redeployed on another.
    Failover {
        server: String,

        #[arg(value_parser = ["on", "off"])]
        switch: String,
    },

    /// Move every environment off a server, one at a time, to whichever other
    /// server has the most free memory, and cordon it.
    Drain {
        server: String,

        /// Only say what would move and where.
        #[arg(long = "dry-run")]
        dry_run: bool,
    },

    /// Forget a server. Refused while it still holds an environment.
    Rm {
        server: String,

        /// The server's name, typed back.
        #[arg(long)]
        confirm: Option<String>,
    },

    /// Put labels on a server, such as `region=eu` or `ssd`, or take them off
    /// with `--rm`. A key keeps one value, so `region=us` replaces `region=eu`.
    /// Environments that require labels only go to servers carrying all of
    /// them.
    Label(ServerLabelArgs),

    /// Spread the environments without volumes so that no server's memory in
    /// use is far above the others. Shows the plan; `--apply` starts the
    /// moves, one at a time.
    Rebalance {
        /// Start the moves instead of only showing them.
        #[arg(long)]
        apply: bool,

        /// The largest acceptable gap in memory used, in percentage points
        /// (5 to 50).
        #[arg(long)]
        threshold: Option<u32>,
    },

    /// A server's memory, disk, containers and CPU over the last hour, day or
    /// week, measured on every heartbeat.
    Metrics {
        server: String,

        #[arg(long, value_parser = ["1h", "24h", "7d"], default_value = "1h")]
        range: String,
    },

    /// The one-liner that prepares a new machine. Run it there with sudo and it
    /// creates the user, enables podman.socket, authorises the platform's SSH
    /// key and prints the connection to add.
    Bootstrap {
        /// The unprivileged user it creates on the machine.
        #[arg(long, default_value = "deploy")]
        user: String,

        /// Print the script itself, to read it or pipe it through ssh.
        #[arg(long)]
        script: bool,
    },

    /// Try a connection without saving anything. It answers with podman's
    /// version and memory on success, and with the exact error and a hint
    /// otherwise.
    Test {
        /// ssh://user@host[:port]/run/user/<uid>/podman/podman.sock
        connection: String,

        /// Path on the platform's machine to the SSH private key. The
        /// platform's own key, then the default one, unless said.
        #[arg(long)]
        identity: Option<String>,
    },
}

#[derive(Args)]
struct ServerLabelArgs {
    server: String,

    /// Labels to put, such as `region=eu`, `ssd` or `gpu=a100`.
    labels: Vec<String>,

    /// Keys to take off, such as `region` or `ssd`.
    #[arg(long = "rm")]
    remove: Vec<String>,
}

#[derive(Args)]
struct ServerAddArgs {
    /// A short name, in lowercase letters, digits and hyphens.
    name: String,

    /// ssh://user@host[:port]/run/user/<uid>/podman/podman.sock
    #[arg(long)]
    connection: String,

    /// The server's private address (LAN, WireGuard, Tailscale) that this
    /// machine reaches it on. Containers publish their ports there.
    #[arg(long)]
    address: String,

    /// Path on the platform's machine to the SSH private key, when not the
    /// default one.
    #[arg(long)]
    identity: Option<String>,

    /// A label for where it is.
    #[arg(long)]
    region: Option<String>,

    /// A label to put on it, such as `ssd` or `region=eu`. Repeat it for more.
    #[arg(long = "label")]
    labels: Vec<String>,
}

#[derive(Subcommand)]
enum EnvCommand {
    /// Create one, as a copy of another environment or empty.
    ///
    /// A copy carries every service with its settings, its source, its
    /// variables (secrets encrypted again, references pointed at the copies,
    /// databases with new passwords) and volumes at the same paths, never the
    /// data in them, and no hostname. A public service gets a new one with the
    /// environment in it. The copies deploy, providers first.
    New {
        project: String,
        name: String,

        /// The environment to copy. The default one, unless said.
        #[arg(long, conflicts_with = "empty")]
        from: Option<String>,

        /// Create it with nothing in it.
        #[arg(long)]
        empty: bool,

        /// Copy the services without deploying them.
        #[arg(long = "no-deploy")]
        no_deploy: bool,

        /// Delete it on its own after this long, such as 48h, 7d or 2w (an hour
        /// to a year). It never expires unless said.
        #[arg(long)]
        ttl: Option<String>,
    },

    /// Change its name. Its slug, and every address in it, stays.
    Rename {
        project: String,
        environment: String,
        name: String,
    },

    /// Delete it, with everything in it (services, containers, volumes and
    /// their data, backups and hostnames). The default one cannot be deleted.
    Rm {
        project: String,
        environment: String,

        /// The environment's name or slug, typed back.
        #[arg(long)]
        confirm: Option<String>,
    },

    /// Which server an environment runs on, and how its last move went.
    Server {
        project: String,
        environment: String,
    },

    /// Move an environment to another server. Services with data stop and their
    /// volumes are copied, then everything is redeployed there from the same
    /// commit or image, and the old containers drain and stop.
    Move {
        project: String,
        environment: String,

        /// The server to move it to.
        #[arg(long)]
        to: String,

        /// Wait until the move finishes.
        #[arg(long)]
        wait: bool,
    },

    /// Make it delete itself, with everything in it, after a while.
    ///
    /// Counted from now, such as 48h, 7d or 2w (an hour to a year), or `never`
    /// to take the expiry away. The default environment never expires.
    Expire {
        project: String,
        environment: String,

        /// How long it lives from now, or `never`.
        ttl: String,
    },

    /// Deploy in one environment the images another one runs, building
    /// nothing.
    ///
    /// Every service present in both (or the ones named) starts exactly the
    /// image the origin serves today, providers first. Variables do not travel,
    /// because each environment keeps its own. A service with no live
    /// deployment in the origin, or one already running that image, is left
    /// alone and says why. `--dry-run` shows what would change.
    Promote(PromoteArgs),

    /// Replace the data of one environment's volumes with another's.
    ///
    /// Volume by volume, at the same mount path. The target's volumes are
    /// backed up first, its service is stopped while its data is written and
    /// started again after. The origin keeps running. The target's name, typed
    /// back with `--confirm`, is required (its exact name for the default
    /// environment).
    CopyData(CopyDataArgs),

    /// Compare the variables of two environments, service by service.
    ///
    /// Keys only in one, keys whose values differ and how many match. A
    /// secret is compared by a fingerprint and never shown.
    Diff {
        project: String,
        from: String,
        to: String,
    },

    /// Copy one service into an environment that does not have it yet.
    Copy {
        project: String,
        service: String,

        /// Where it is copied from. `--env`, or the default one, unless said.
        #[arg(long)]
        from: Option<String>,

        /// Where it is copied to.
        #[arg(long)]
        to: String,

        /// Copy it without deploying it.
        #[arg(long = "no-deploy")]
        no_deploy: bool,
    },

    /// Make an environment require server labels, such as `region=eu` or `ssd`,
    /// so its placement, moves, drains, failovers and rebalances only pick
    /// servers carrying every one. It does not move by itself.
    Require {
        project: String,
        environment: String,

        /// The labels it requires, replacing the ones it had.
        #[arg(required_unless_present = "clear", conflicts_with = "clear")]
        labels: Vec<String>,

        /// Require nothing again.
        #[arg(long)]
        clear: bool,
    },

    /// Promote one environment to another on its own when it deploys well.
    #[command(name = "auto-promote")]
    AutoPromote {
        #[command(subcommand)]
        command: AutoPromoteCommand,
    },

    /// Ask for the environment's name typed back (`--confirm`) before any
    /// deploy, restart, rollback, stop, bulk action, variable change, backup
    /// restore or volume removal in it, from here, the web or MCP.
    Protect {
        project: String,
        environment: String,
    },

    /// Take the protection off. Needs its name typed back.
    Unprotect {
        project: String,
        environment: String,

        /// The environment's name or slug, typed back.
        #[arg(long)]
        confirm: Option<String>,
    },
}

#[derive(Args)]
struct PromoteArgs {
    project: String,

    /// The environment whose images are promoted, such as staging.
    from: String,

    /// The environment that receives them, such as production.
    to: String,

    /// Only these services, by name. Every one in both, unless said.
    services: Vec<String>,

    /// Show what would change, from which commit to which, and change
    /// nothing.
    #[arg(long = "dry-run")]
    dry_run: bool,

    #[command(flatten)]
    release: ReleaseFlags,
}

#[derive(Args)]
struct CopyDataArgs {
    project: String,

    /// The environment whose data is copied.
    from: String,

    /// The environment whose data is replaced.
    to: String,

    /// Only these services, by name. Every one with a volume, unless said.
    services: Vec<String>,

    /// The target environment's name or slug, typed back.
    #[arg(long)]
    confirm: Option<String>,

    /// Show what would be copied, and copy nothing.
    #[arg(long = "dry-run")]
    dry_run: bool,
}

#[derive(Subcommand)]
enum CanvasCommand {
    /// Where every service sits, with its coordinates.
    ///
    /// The coordinates are what `move` takes back, so this is the command to
    /// run before arranging anything by hand.
    Show {
        project: String,

        /// Draw it as well as list it.
        #[arg(long)]
        map: bool,
    },

    /// Put one service somewhere, in canvas units.
    ///
    /// x runs to the right and y downwards, the first column sits at 80, and a
    /// node is 208 wide by 76 tall, so 300 apart horizontally and 130
    /// vertically is what the automatic arrangements leave between two of them.
    /// Positions are snapped to the same 8-unit grid a drag snaps to.
    Move {
        project: String,
        service: String,

        #[arg(long, allow_negative_numbers = true)]
        x: i64,

        #[arg(long, allow_negative_numbers = true)]
        y: i64,
    },

    /// Lay the whole project out again, overwriting every position in it.
    ///
    /// `layered` reads the arrows and puts what a service depends on to its
    /// left, which is how the picture is meant to be read. `grid` ignores them
    /// and lines everything up in creation order, for a canvas that has been
    /// dragged into a heap.
    Arrange {
        project: String,

        #[arg(long, default_value = "layered", value_parser = ["layered", "grid"])]
        layout: String,
    },
}

#[derive(Subcommand)]
enum FixCommand {
    /// Claude Code reads a failed deployment's log, fixes it and opens a pull request.
    Deployment {
        project: String,
        service: String,
        /// The number `history` shows. The newest by default.
        number: Option<u32>,
    },
}

#[derive(Subcommand)]
enum SecurityCommand {
    /// Audit a service's dependencies. Answers at once unless `--wait`.
    Scan {
        project: String,
        service: String,

        /// Also upgrade to the smallest safe versions and open a pull request.
        #[arg(long)]
        fix: bool,

        /// Stay until the scan ends.
        #[arg(long)]
        wait: bool,
    },

    /// One scan, by the id `scan` or `list` prints.
    Show { scan_id: String },

    /// The recent scans of a service.
    List { project: String, service: String },
}

#[derive(Subcommand)]
enum WorkflowCommand {
    /// The workflow files found in the project's repositories, per branch.
    List {
        project: String,
        /// Look at every branch again first. Slow, since it makes one fetch per repository.
        #[arg(long)]
        refresh: bool,
    },

    /// Recent runs, newest first.
    Runs {
        project: String,
        /// Only the runs of one file, e.g. `.fundaia/workflows/ci.yml`.
        #[arg(long)]
        path: Option<String>,
        /// Only the runs of one commit. A short sha works.
        #[arg(long)]
        commit: Option<String>,
        /// How many, 30 by default.
        #[arg(long, default_value_t = 30)]
        limit: u32,
    },

    /// Start a workflow by hand at the current head of its branch, and return at once.
    Run {
        project: String,
        /// The workflow file, as `list` shows it.
        path: String,
        /// Which branch, when the file exists on several the project follows.
        #[arg(long)]
        branch: Option<String>,
        /// A `workflow_dispatch` input, as NAME=value. Repeat for several.
        #[arg(long = "input")]
        inputs: Vec<String>,
    },

    /// One run with its jobs, by the id `runs` shows.
    Show { run_id: String },

    /// What one job printed, by the id `show` shows.
    Logs { job_id: String },

    /// Stop a run that is queued or running.
    Cancel { run_id: String },

    /// The same commit, file and inputs again, as a new run.
    Rerun { run_id: String },

    /// Runs, success rate, durations, failing streak and flakiness, per workflow.
    Stats {
        project: String,
        /// How many recent runs to read.
        #[arg(long, default_value_t = 100)]
        limit: u32,
    },

    /// Wait for a run to end. Non-zero when it did not succeed.
    Wait {
        run_id: String,
        /// Give up after this many seconds.
        #[arg(long, value_name = "SECS", default_value_t = 600)]
        timeout: u64,
    },

    /// Download the artifact archive a job kept, as a .tar.gz.
    Artifact {
        job_id: String,
        /// Where to write it; `<job id>.tar.gz` in this directory by default.
        #[arg(long)]
        into: Option<String>,
    },
}

#[derive(Subcommand)]
enum VolumeCommand {
    List {
        project: String,
        service: String,
    },

    /// Attach one. Nothing is deployed, and it is inside the container from the
    /// next deployment on.
    Add {
        project: String,
        service: String,
        /// Where it is mounted, as an absolute path such as `/data`.
        mount_path: String,
    },

    /// Change how much disk it may hold, by the id `list` shows.
    ///
    /// Nothing is deployed, because the size is a ceiling, not a mount option,
    /// and what is billed is what its files occupy. It is refused when the
    /// space's volumes would add up to more than its plan allows, and when the
    /// volume already holds more than the new size.
    Resize {
        volume_id: String,
        /// The new size in whole gigabytes.
        #[arg(long)]
        gb: u64,
    },

    /// Take one off, by the id `list` shows.
    Remove {
        volume_id: String,

        #[command(flatten)]
        protected: ProtectedFlag,
    },
}

#[derive(Subcommand)]
enum RecipeCommand {
    /// Print it, with what generated it.
    Show {
        project: String,
        service: String,

        /// Only the Containerfile, so it can be redirected into one.
        #[arg(long)]
        plain: bool,
    },

    /// Replace it. From then on it is never regenerated.
    Edit {
        project: String,
        service: String,

        /// The file to send, or `-` for standard input.
        #[arg(long, default_value = "-")]
        file: String,
    },
}

#[derive(Subcommand)]
enum ConfigCommand {
    /// Print it, with where the container reads it.
    Show {
        project: String,
        service: String,

        /// Only the file, so it can be redirected into one.
        #[arg(long)]
        plain: bool,
    },

    /// Replace it. From then on the form never overwrites it again.
    Edit {
        project: String,
        service: String,

        /// The file to send, or `-` for standard input.
        #[arg(long, default_value = "-")]
        file: String,
    },
}

#[derive(Subcommand)]
enum DataCommand {
    /// The tables and views (or collections), with an estimated row count.
    Tables { project: String, service: String },

    /// One read-only statement, first rows back. Two statements are refused.
    Query {
        project: String,
        service: String,
        /// `SELECT …`, or for MongoDB `{"find": "users"}`. Quote it for the
        /// shell; `-` reads it from stdin.
        sql: String,

        /// Rows to print, at most 200.
        #[arg(long, short = 'n')]
        limit: Option<u64>,
    },

    /// One statement that changes data (UPDATE, INSERT, DELETE, ALTER, or a
    /// MongoDB command), committed.
    ///
    /// Run it with `--preview` first. The statement executes and is undone, and
    /// the count printed is exactly what the real run would touch. MongoDB,
    /// ClickHouse and MySQL schema changes cannot be undone, so their preview
    /// runs nothing and says so. The real run needs `--confirm <service>` and is
    /// written in the project's history with the statement. There is no undo.
    Run {
        project: String,
        service: String,
        /// The statement. Quote it for the shell; `-` reads it from stdin.
        sql: String,

        /// Execute and undo, printing what would have happened.
        #[arg(long)]
        preview: bool,

        /// The service's name or slug, repeated. Required unless --preview.
        #[arg(long)]
        confirm: Option<String>,
    },
}

#[derive(Subcommand)]
enum VariableCommand {
    /// List them.
    List {
        project: String,
        service: String,

        /// Decrypt the secrets. Each one is recorded on the server.
        #[arg(long)]
        reveal: bool,
    },

    /// Set one.
    Set {
        project: String,
        service: String,
        key: String,
        value: String,

        /// Store it encrypted, and never show it again.
        #[arg(long)]
        secret: bool,

        /// Seal it on the way in, so it is unreadable and unchangeable from the start.
        #[arg(long)]
        sealed: bool,

        #[command(flatten)]
        protected: ProtectedFlag,
    },

    /// Seal one. The container keeps receiving it, and nobody can read or change it.
    Seal {
        project: String,
        service: String,
        key: String,

        /// The key again. Sealing cannot be undone.
        #[arg(long)]
        confirm: Option<String>,

        #[command(flatten)]
        protected: ProtectedEnvFlag,
    },

    /// Remove one.
    Unset {
        project: String,
        service: String,
        key: String,

        #[command(flatten)]
        protected: ProtectedFlag,
    },

    /// Every `${{ … }}` in a project that will not resolve, with the nearest name that exists.
    Audit { project: String },

    /// Read a `.env` and set every variable in it, in one request.
    Import {
        project: String,
        service: String,

        /// The file to read, or `-` for standard input.
        file: String,

        /// Store them all encrypted.
        #[arg(long)]
        secret: bool,

        #[command(flatten)]
        protected: ProtectedFlag,
    },
}

#[derive(Args)]
struct SettingsArgs {
    project: String,
    service: String,

    /// The repository this service builds from, as `owner/name`. For a
    /// service created from GitHub, the way to follow a repository that was
    /// renamed there; for one built from uploaded code, the way to build it
    /// from GitHub from then on. Read by the next deployment.
    #[arg(long)]
    repo: Option<String>,

    /// The branch to watch and build; `main` when an uploaded service
    /// moves to a repository without one. Read by the next deployment.
    #[arg(long)]
    branch: Option<String>,

    /// Memory ceiling, in MB.
    #[arg(long)]
    memory: Option<u32>,

    /// How many containers to run behind the one hostname (1 to 10). The
    /// gateway spreads requests over them; changing it redeploys the same
    /// image without cutting requests.
    #[arg(long)]
    replicas: Option<u32>,

    /// Put the replicas on other servers too, roomiest first. Only for a
    /// service that uses no other service of its environment.
    #[arg(long = "spread-replicas")]
    spread_replicas: Option<bool>,

    /// Which directory of the repository this service is, in a monorepo.
    #[arg(long)]
    root: Option<String>,

    /// What to run instead of the image's own entrypoint.
    #[arg(long = "start-command")]
    start_command: Option<String>,

    /// Deploy on tags instead of branch pushes. A glob such as `v*` deploys the
    /// newest matching tag, by version. An empty value follows the branch
    /// again.
    #[arg(long = "deploy-tags")]
    deploy_tags: Option<String>,

    /// Run once with the new image before it replaces the running one,
    /// e.g. `npx prisma migrate deploy`. A failure keeps the old version
    /// serving. An empty value clears it.
    #[arg(long = "pre-deploy")]
    pre_deploy: Option<String>,

    /// The path a deployment is considered live once it answers. Setting
    /// one is also how a service is moved onto HTTP checks.
    #[arg(long = "health-path")]
    health_path: Option<String>,

    /// What to ask (`auto`, `http`, `tcp`, or `none` for a worker that serves
    /// nothing). `tcp` is what a database brought in as a plain image needs,
    /// because asking it for HTTP burns the whole budget.
    #[arg(long = "health-probe")]
    health_probe: Option<String>,

    /// The whole wait, in seconds, before the deployment is called failed.
    #[arg(long = "health-timeout")]
    health_timeout_seconds: Option<u32>,

    /// How often it is asked again, in seconds.
    #[arg(long = "health-interval")]
    health_interval_seconds: Option<u32>,

    /// How long no answer is believed. A server can open its port before
    /// it has a database connection, and pass its check broken.
    #[arg(long = "health-grace")]
    health_grace_seconds: Option<u32>,

    /// Exactly this status. Unset accepts anything under 500, including a
    /// 404 on the health path itself.
    #[arg(long = "health-status")]
    health_expected_status: Option<u32>,

    /// `always`, `on-failure` or `no`.
    #[arg(long = "restart")]
    restart_policy: Option<String>,

    /// How many times the platform tries to bring it back after a crash,
    /// each attempt further apart than the last. Ten by default.
    #[arg(long = "restart-retries")]
    restart_max_retries: Option<u32>,

    /// Sleep when no traffic arrives, and wake on the next request.
    #[arg(long)]
    sleep: Option<bool>,

    /// How many minutes without a request before it sleeps. Eight hours
    /// (480) unless set; the next request pays the wake. Changing it does
    /// not restart the container.
    #[arg(long = "sleep-after")]
    sleep_after_minutes: Option<u32>,

    /// Deploy on its own when the branch moves.
    #[arg(long = "auto-deploy")]
    auto_deploy: Option<bool>,

    /// For a registry image or a catalogue component, deploy on its own when a
    /// newer image appears behind its tag (checked every six hours).
    #[arg(long = "auto-update")]
    image_auto_update: Option<bool>,

    /// Let the gateway hold this service's answers.
    #[arg(long = "cache")]
    cache_enabled: Option<bool>,

    /// How long a cached answer stays fresh, in seconds.
    #[arg(long = "cache-ttl")]
    cache_ttl_seconds: Option<u32>,

    /// When it must be on, in local time, such as `L-V 08:00-20:00`, `todos
    /// 09:00-18:00`, or several stretches as `"L-V 08:00-14:00 16:00-20:00; S
    /// 10:00-14:00"` (L M X J V S D). Outside them it sleeps once nothing is in
    /// flight, and a request still wakes it. `off` removes the hours.
    #[arg(long)]
    awake: Option<String>,

    /// The time zone of `--awake`, such as `Europe/Madrid`, the default.
    #[arg(long = "awake-tz")]
    awake_tz: Option<String>,

    /// Wake it as its hours begin, so the first visit does not wait. On
    /// unless set.
    #[arg(long = "awake-prewarm")]
    awake_prewarm: Option<bool>,

    /// Go back on its own to the previous healthy deployment when a new one
    /// crashes within ten minutes of going live. Once per deployment; a
    /// rollback never leads to another.
    #[arg(long = "auto-rollback")]
    auto_rollback: Option<bool>,

    /// Count visitors and page views at the gateway, with no script and no
    /// cookies (on or off). Off unless set; on starts counting and off stops
    /// it, both at once.
    #[arg(long, value_parser = commands::analytics::switch_of)]
    analytics: Option<bool>,

    /// Let the platform choose how many replicas run, between two counts such
    /// as `1-5`. It adds replicas (two at most at a time) once the CPU or the
    /// requests stay above the target for a minute, and takes one away at a
    /// time after a quiet cooldown. Needs `--target-cpu`, `--target-rpm` or
    /// both. `off` leaves the count where it is.
    #[arg(long, value_name = "MIN-MAX")]
    autoscale: Option<String>,

    /// The CPU each replica should run at, in percent (10 to 95).
    #[arg(long = "target-cpu", requires = "autoscale", value_name = "PORCENTAJE")]
    target_cpu: Option<u32>,

    /// The requests per minute each replica should take.
    #[arg(long = "target-rpm", requires = "autoscale", value_name = "PETICIONES")]
    target_rpm: Option<u32>,

    /// How long the load must stay under 60 % of the target before a replica
    /// goes, such as `300` or `5m`. Five minutes unless set.
    #[arg(long, requires = "autoscale", value_parser = commands::monitors::parse_seconds)]
    cooldown: Option<u32>,

    /// In a protected environment, its name typed back.
    #[arg(long, value_name = "ENTORNO")]
    confirm: Option<String>,
}

#[derive(Args)]
struct AnalyticsArgs {
    project: String,

    /// The service; the whole project when omitted.
    service: Option<String>,

    /// 24h, 7d, 30d, 90d or 12m.
    #[arg(long, default_value = "7d", value_parser = commands::analytics::RANGES)]
    range: String,
}

#[derive(Args)]
struct DrainTargetArgs {
    /// What to call it; the destination's name when omitted.
    #[arg(long)]
    name: Option<String>,

    /// For http, loki and otlp, the public https:// address that receives the
    /// lines (its /loki/api/v1/push for Loki, its /v1/logs for OTLP).
    #[arg(long)]
    endpoint: Option<String>,

    /// The destination's credential, which is Better Stack's source token, an
    /// Axiom token, a Datadog API key or Loki's password.
    #[arg(long)]
    secret: Option<String>,

    /// For betterstack, the ingesting host, when it is not
    /// in.logs.betterstack.com.
    #[arg(long)]
    host: Option<String>,

    /// For axiom, the dataset to ingest into.
    #[arg(long)]
    dataset: Option<String>,

    /// For datadog, the site of the account, datadoghq.com unless said.
    #[arg(long)]
    site: Option<String>,

    /// For loki, the X-Scope-OrgID tenant.
    #[arg(long)]
    tenant: Option<String>,

    /// For loki, the basic-auth user (the instance id on Grafana Cloud).
    #[arg(long)]
    user: Option<String>,

    /// For http and otlp, an extra header written as `Name: value`; repeat it
    /// for several. Values are sealed; only the names are shown.
    #[arg(long = "header", value_parser = commands::drains::header_of)]
    headers: Vec<(String, String)>,

    /// For http, ndjson (one object per line, the default) or json (an array).
    #[arg(long = "body", value_parser = ["ndjson", "json"])]
    body_format: Option<String>,

    /// Only these services, comma-separated.
    #[arg(long, value_delimiter = ',')]
    services: Option<Vec<String>>,

    /// Only these environments, comma-separated.
    #[arg(long = "envs", value_delimiter = ',')]
    environments: Option<Vec<String>>,
}

#[derive(Args)]
struct DrainAddArgs {
    project: String,

    /// http, betterstack, axiom, datadog, loki or otlp.
    #[arg(long, value_parser = commands::drains::KINDS)]
    kind: String,

    #[command(flatten)]
    target: DrainTargetArgs,

    /// Ship build and deploy logs too, not only what the containers print.
    #[arg(long)]
    build: bool,
}

#[derive(Args)]
struct DrainSetArgs {
    project: String,

    /// Its name or id, as `drains` shows it.
    drain: String,

    #[command(flatten)]
    target: DrainTargetArgs,

    /// Ship build and deploy logs too (true) or stop (false).
    #[arg(long)]
    build: Option<bool>,

    /// Stop shipping without forgetting it.
    #[arg(long, conflicts_with = "resume")]
    pause: bool,

    /// Start shipping again; a failing drain is tried at once.
    #[arg(long)]
    resume: bool,
}

#[derive(Args)]
struct StatusPageArgs {
    #[arg(required = true)]
    project: Option<String>,

    #[arg(value_parser = ["on", "off"])]
    switch: Option<String>,

    /// The time zone its times are shown in, such as `Europe/Madrid`, the default.
    #[arg(long)]
    timezone: Option<String>,

    #[command(subcommand)]
    command: Option<ProjectStatusCommand>,

    /// The heading visitors see; the project's name when empty.
    #[arg(long)]
    title: Option<String>,

    /// The services to show, by name and in order, separated by commas, as in
    /// `--services web,api`.
    #[arg(long)]
    services: Option<String>,

    /// Give it a new address. The old link stops working at once.
    #[arg(long)]
    rotate: bool,
}

#[derive(Subcommand)]
enum ProjectStatusCommand {
    /// Incidents on the page. Open one, post how it goes, resolve it.
    Incident {
        #[command(subcommand)]
        command: ProjectIncidentCommand,
    },

    /// Scheduled maintenance on the page.
    Maintenance {
        #[command(subcommand)]
        command: ProjectMaintenanceCommand,
    },
}

#[derive(Subcommand)]
enum ProjectIncidentCommand {
    /// The incidents of the last 90 days, open ones first, with their latest updates.
    List { project: String },

    /// Post an incident at once, as a banner on the page and an entry in its feed.
    Open {
        project: String,

        #[command(flatten)]
        incident: IncidentFields,
    },

    /// Post an update with a state and what visitors should know.
    Update {
        project: String,

        /// Its id (`sin_…`) or its exact title.
        incident: String,

        #[command(flatten)]
        update: UpdateFields,
    },

    /// Close it with a last update; the banner goes.
    Resolve {
        project: String,
        incident: String,

        /// What to say; a short sentence that everything works again by default.
        #[arg(long)]
        message: Option<String>,
    },

    /// Delete it and its timeline, as if it had never been posted.
    Rm { project: String, incident: String },
}

#[derive(Subcommand)]
enum ProjectMaintenanceCommand {
    /// Upcoming, running and recent maintenance windows.
    List { project: String },

    /// Announce a window. While it runs, what it names reads "En mantenimiento"
    /// and does not count against uptime.
    Add {
        project: String,

        #[command(flatten)]
        window: MaintenanceFields,
    },

    /// Cancel an upcoming window, or end a running one now.
    Cancel {
        project: String,

        /// Its id (`smt_…`) or its exact title.
        maintenance: String,
    },
}

#[derive(Subcommand)]
enum StatusTimelineCommand {
    /// The platform's incidents. Open one, post how it goes, resolve it. Owner only.
    Incident {
        #[command(subcommand)]
        command: PlatformIncidentCommand,
    },

    /// The platform's scheduled maintenance. Owner only.
    Maintenance {
        #[command(subcommand)]
        command: PlatformMaintenanceCommand,
    },
}

#[derive(Subcommand)]
enum PlatformIncidentCommand {
    /// The incidents of the last 90 days, with their latest updates.
    List,

    /// Post an incident on /estado at once.
    Open {
        #[command(flatten)]
        incident: IncidentFields,
    },

    /// Post an update with a state and what visitors should know.
    Update {
        /// Its id (`sin_…`) or its exact title.
        incident: String,

        #[command(flatten)]
        update: UpdateFields,
    },

    /// Close it with a last update.
    Resolve {
        incident: String,

        #[arg(long)]
        message: Option<String>,
    },

    /// Delete it and its timeline.
    Rm { incident: String },
}

#[derive(Subcommand)]
enum PlatformMaintenanceCommand {
    /// Upcoming, running and recent maintenance windows.
    List,

    /// Announce a window on /estado.
    Add {
        #[command(flatten)]
        window: MaintenanceFields,
    },

    /// Cancel an upcoming window, or end a running one now.
    Cancel { maintenance: String },
}

#[derive(Args)]
struct IncidentFields {
    /// What is happening, in one line.
    #[arg(long)]
    title: String,

    /// What visitors read first, in Markdown-lite (**bold**, `code`, - lists, links).
    #[arg(long)]
    message: String,

    /// How bad it reads, which is none, minor (the default), major or critical.
    #[arg(long, value_parser = ["none", "minor", "major", "critical"])]
    impact: Option<String>,

    /// What it affects, by name and separated by commas; the whole page when omitted.
    #[arg(long)]
    services: Option<String>,

    /// investigating (the default), identified or monitoring.
    #[arg(long, value_parser = ["investigating", "identified", "monitoring"])]
    state: Option<String>,
}

#[derive(Args)]
struct UpdateFields {
    #[arg(long)]
    message: String,

    /// The state from now on; `resolved` closes it, anything else reopens a resolved one.
    #[arg(long, value_parser = ["investigating", "identified", "monitoring", "resolved"])]
    state: Option<String>,

    /// A new impact, to escalate it or calm it.
    #[arg(long, value_parser = ["none", "minor", "major", "critical"])]
    impact: Option<String>,
}

#[derive(Args)]
struct MaintenanceFields {
    /// What will be done, in one line.
    #[arg(long)]
    title: String,

    /// When it ends, as a moment in the page's time zone (`2026-10-21 04:00`),
    /// one with a zone, or a duration from the start (`2h`). Seven days at
    /// most.
    #[arg(long)]
    ends: String,

    /// When it starts, the same way; now when omitted.
    #[arg(long)]
    starts: Option<String>,

    /// What it affects, by name and separated by commas; the whole page when omitted.
    #[arg(long)]
    services: Option<String>,

    #[arg(long)]
    message: Option<String>,
}

#[derive(Args)]
struct CostsArgs {
    /// A project; the whole workspace without one.
    project: Option<String>,

    /// The workspace, when no project is named. Your first one by default.
    #[arg(long)]
    workspace: Option<String>,
}

#[derive(Args)]
struct BudgetArgs {
    project: String,

    /// Euros per month, like `25` or `25,50`; `off` removes the budget.
    amount: Option<String>,

    /// What to do at 100 %, either only tell (`notify`) or also put the
    /// applications to sleep (`sleep`).
    #[arg(long, value_parser = ["notify", "sleep"])]
    action: Option<String>,
}

#[derive(Args)]
struct SavingsArgs {
    /// A project; the whole workspace without one.
    project: Option<String>,

    /// `apply` resolves a recommendation, `dismiss` hides it.
    #[arg(value_parser = ["apply", "dismiss"])]
    verb: Option<String>,

    /// The recommendation, as the list shows it.
    id: Option<String>,

    /// The workspace, when no project is named.
    #[arg(long)]
    workspace: Option<String>,

    /// Which of its actions to apply. The one that destroys nothing by
    /// default.
    #[arg(long)]
    action: Option<String>,

    /// The environment's slug, typed back, to delete it.
    #[arg(long)]
    confirm: Option<String>,
}

#[derive(Subcommand)]
enum DigestCommand {
    /// The digest of the last finished week, as it would be emailed.
    Preview {
        #[arg(long)]
        workspace: Option<String>,
    },

    /// Email it to yourself now.
    Send {
        #[arg(long)]
        workspace: Option<String>,
    },

    /// Receive it every Monday.
    On {
        #[arg(long)]
        workspace: Option<String>,
    },

    /// Stop receiving it.
    Off {
        #[arg(long)]
        workspace: Option<String>,
    },
}

#[derive(Args)]
struct NewArgs {
    project: String,
    name: String,

    /// A GitHub repository, as `owner/name`.
    #[arg(long)]
    repo: Option<String>,

    /// A container image.
    #[arg(long)]
    image: Option<String>,

    /// A component from the catalogue (a database, a bucket or Claude Code).
    /// `fundaia templates` lists the ones this account may add.
    #[arg(long)]
    template: Option<String>,

    /// Build from code you upload, with no repository anywhere.
    ///
    /// The service is created empty and waits until `fundaia up`, run from the
    /// project's directory, sends the code and deploys it.
    #[arg(long)]
    upload: bool,

    #[arg(long, default_value = "main")]
    branch: String,

    /// Services it should be able to talk to, by name.
    #[arg(long = "connect-to", value_delimiter = ',')]
    connect_to: Vec<String>,

    /// Create it without starting it.
    ///
    /// Creating a service deploys it, because that is what adding one asks for.
    /// This is for the service that cannot start until somebody types a
    /// variable it has no way to guess, where deploying on sight buys a failed
    /// build instead of an empty node.
    #[arg(long = "no-deploy")]
    no_deploy: bool,

    /// For `--template claude-code`, the token `claude setup-token` prints.
    ///
    /// The component spends the subscription behind it, and cannot be
    /// created without one. Left out, it is asked for at the keyboard
    /// (with the echo off; a pipe or --json gets an error naming this
    /// flag), except by whoever administers the instance, whose
    /// components run on the server's own token and who is never asked.
    /// `fundaia agent` changes it later.
    #[arg(long = "setup-token")]
    setup_token: Option<String>,

    /// For `--template claude-code`, which model. `fundaia templates` lists
    /// them; default claude-sonnet-5.
    #[arg(long)]
    model: Option<String>,

    /// For `--template claude-code`, how hard it thinks (low, medium, high,
    /// xhigh or max). Default high.
    #[arg(long)]
    effort: Option<String>,
}

#[derive(Args)]
struct ImportArgs {
    /// The manifest (`.json`) or the docker-compose (`.yml`, `.yaml`).
    file: String,

    /// Another name, when the original's is taken here.
    #[arg(long)]
    name: Option<String>,

    /// Which shared space it belongs to. Yours, if you say nothing.
    #[arg(long)]
    workspace: Option<String>,

    /// Deploy every service once written.
    #[arg(long)]
    deploy: bool,

    /// For a docker-compose, add its services to this project, in `--env`,
    /// instead of making a new one.
    #[arg(long)]
    project: Option<String>,

    /// For a docker-compose, the GitHub repository (`owner/name`) its `build:`
    /// services are built from, each from its build context. Without it they
    /// are skipped and said.
    #[arg(long)]
    repo: Option<String>,

    /// For a docker-compose, the repository's branch. Default main.
    #[arg(long)]
    branch: Option<String>,
}

#[derive(Subcommand)]
enum TemplatesCommand {
    /// Una plantilla con detalle, es decir, los servicios que crea con su imagen
    /// y versión, sus volúmenes, las variables que genera (nunca sus valores),
    /// la memoria, lo que costaría y su página pública.
    Show {
        /// Su clave, como wordpress, ghost, postgres-16… (las dan
        /// `fundaia templates` y `fundaia stack list`).
        key: String,
    },
}

#[derive(Args)]
struct DeployLinkArgs {
    /// Una pila o un componente del catálogo, como wordpress, ghost, postgres-16…
    #[arg(long, conflicts_with = "repo", required_unless_present = "repo")]
    stack: Option<String>,

    /// Un repositorio de GitHub, como propietario/nombre.
    #[arg(long)]
    repo: Option<String>,

    /// Con --repo, la rama que se despliega. La principal del repositorio si
    /// no se dice.
    #[arg(long, conflicts_with = "stack")]
    branch: Option<String>,

    /// Con --repo, la carpeta que se construye, para un monorepo (apps/web).
    #[arg(long, conflicts_with = "stack")]
    root: Option<String>,

    /// El nombre del proyecto que se crea. El de la plantilla o el del
    /// repositorio si no se dice.
    #[arg(long)]
    name: Option<String>,

    /// El tema del botón, oscuro (para páginas claras), claro, o auto, que sigue
    /// el tema de quien lee y solo existe en HTML.
    #[arg(long, default_value = "oscuro", value_parser = ["oscuro", "claro", "auto"])]
    theme: String,

    /// Imprime el fragmento HTML en vez del Markdown.
    #[arg(long)]
    html: bool,
}

#[derive(Subcommand)]
enum StackCommand {
    /// Every stack on offer, with its services and the memory it asks for.
    List,

    /// Put a stack in a project that exists, in `--env`, with its services,
    /// their generated passwords, the references between them, volumes and a
    /// hostname for the one it publishes. A name already taken gets a suffix.
    Add {
        project: String,

        /// Its key, from `fundaia stack list`.
        stack: String,

        /// Make it without deploying it.
        #[arg(long = "no-deploy")]
        no_deploy: bool,
    },

    /// A new project made from a stack.
    New {
        /// Its key, from `fundaia stack list`.
        stack: String,

        /// The project's name. The stack's, if you say nothing.
        #[arg(long)]
        name: Option<String>,

        /// Which shared space it belongs to. Yours, if you say nothing.
        #[arg(long)]
        workspace: Option<String>,

        /// Make it without deploying it.
        #[arg(long = "no-deploy")]
        no_deploy: bool,
    },
}

#[derive(Args)]
struct LogsArgs {
    project: String,
    service: String,

    /// Follow the live output.
    #[arg(long, short)]
    follow: bool,

    #[arg(long, short = 'n', default_value_t = 200)]
    tail: usize,

    /// Only one stream (build, deploy, runtime or system).
    #[arg(long)]
    stream: Option<String>,

    /// Only one step of the deployment (queue, checkout, build, start, health
    /// or live), the same six the pipeline draws.
    #[arg(long)]
    step: Option<String>,

    /// Which deployment, by the number `history` shows. The newest by default.
    #[arg(long)]
    deployment: Option<u32>,

    /// Prefix each line with the time the platform recorded it.
    #[arg(long, short = 't')]
    timestamps: bool,

    /// Only one request, by its trace id. The lines print theirs in the
    /// gutter, so this is what you paste after reading one.
    #[arg(long)]
    trace: Option<String>,
}

#[derive(Args)]
struct RequestsArgs {
    project: String,
    service: String,

    /// Only one class of status.
    #[arg(long, value_parser = ["2xx", "3xx", "4xx", "5xx"])]
    status: Option<String>,

    /// Only one HTTP method, such as GET or POST.
    #[arg(long)]
    method: Option<String>,

    /// Only paths containing this text, case-insensitive.
    #[arg(long)]
    path: Option<String>,

    /// Follow the requests as they arrive.
    #[arg(long, short)]
    follow: bool,

    /// How many of the newest to show, at most 500.
    #[arg(long, short = 'n', default_value_t = 50)]
    limit: usize,
}

#[derive(Args)]
struct AllowArgs {
    project: String,
    service: String,

    /// IPv4 or IPv6 addresses or networks, such as 203.0.113.7, 198.51.100.0/24
    /// or 2001:db8::/32.
    #[arg(required_unless_present_any = ["clear", "list"], conflicts_with_all = ["clear", "list"])]
    entries: Vec<String>,

    /// Add them to the list instead of replacing it.
    #[arg(long, conflicts_with_all = ["clear", "list"])]
    add: bool,

    /// Remove the list, so anybody reaches the service again.
    #[arg(long, conflicts_with = "list")]
    clear: bool,

    /// Show the list, and the rate limit, without changing anything.
    #[arg(long)]
    list: bool,
}

#[derive(Args)]
struct GrepArgs {
    project: String,

    /// What the line contains, 2 to 200 characters. Case-insensitive.
    text: String,

    /// Only one service.
    #[arg(long)]
    service: Option<String>,

    #[arg(long, value_parser = ["debug", "info", "warn", "error"])]
    level: Option<String>,

    #[arg(long, value_parser = ["build", "deploy", "runtime", "system"])]
    stream: Option<String>,

    /// How far back, 24 by default and 168 at most.
    #[arg(long)]
    hours: Option<u32>,

    /// How many lines, 100 by default and 500 at most.
    #[arg(long, short = 'n')]
    limit: Option<u32>,
}

#[derive(Args)]
struct AutofixArgs {
    project: String,
    service: String,

    /// `off`, `diagnose` or `pullRequest`.
    #[arg(long, value_parser = ["off", "diagnose", "pullRequest"])]
    mode: Option<String>,

    /// The Claude Code component that does the work, by id.
    #[arg(long)]
    agent: Option<String>,

    /// Which model it runs on.
    #[arg(long)]
    model: Option<String>,

    /// How many times a failure has to happen before it is worth an agent.
    #[arg(long)]
    min_occurrences: Option<u32>,

    /// Runs per day, per service.
    #[arg(long)]
    daily_limit: Option<u32>,
}

#[derive(Subcommand)]
enum TasksCommand {
    /// Every task of a service, with when it runs, when it goes next and how it last went.
    List { project: String, service: String },

    /// Schedule a command, for example `fundaia tasks add tienda api limpiar "0 3 * * *" -- node cleanup.js`.
    ///
    /// Five-field cron in UTC. It runs with `sh -c` in the running container,
    /// fifteen minutes at most; a sleeping service is woken for it.
    Add {
        project: String,
        service: String,
        name: String,
        schedule: String,

        /// What to run, after `--`.
        #[arg(last = true, required = true)]
        command: Vec<String>,

        /// Create it paused, so nothing runs until `tasks edit --resume`.
        #[arg(long)]
        paused: bool,
    },

    /// Change its name, schedule or command, or pause and resume it.
    Edit {
        project: String,
        service: String,
        task: String,

        #[arg(long)]
        name: Option<String>,

        #[arg(long)]
        schedule: Option<String>,

        /// A new command, after `--`.
        #[arg(last = true)]
        command: Vec<String>,

        #[arg(long, conflicts_with = "resume")]
        pause: bool,

        #[arg(long)]
        resume: bool,
    },

    /// Remove it and the record of its runs.
    Rm {
        project: String,
        service: String,
        task: String,
    },

    /// Run it now and follow it to the end, printing its output.
    Run {
        project: String,
        service: String,
        task: String,

        /// Answer as soon as it starts.
        #[arg(long)]
        no_wait: bool,
    },

    /// Its last twenty runs, and the output of the newest.
    Runs {
        project: String,
        service: String,
        task: String,
    },
}

#[derive(Subcommand)]
enum FilesCommand {
    /// List a directory, directories first. The first volume's root by default.
    Ls {
        project: String,
        service: String,
        path: Option<String>,
    },

    /// Print the first 256 KB of a text file, with the service's secrets masked.
    Cat {
        project: String,
        service: String,
        path: String,
    },

    /// Download a file as it is, up to 20 MB.
    Get {
        project: String,
        service: String,
        path: String,

        /// Where to write it. The file's own name, here, unless said.
        #[arg(long, short)]
        output: Option<String>,
    },
}

#[derive(Subcommand)]
enum SharedCommand {
    /// Every environment's, and `--env`'s own.
    List { project: String },

    /// Share one. Every environment gets it unless `--env-only`.
    Set {
        project: String,
        key: String,
        value: String,

        /// Store it encrypted, and never show it again.
        #[arg(long)]
        secret: bool,

        /// Only `--env`'s environment (or the default one) gets it.
        #[arg(long = "env-only")]
        env_only: bool,

        #[command(flatten)]
        protected: ProtectedFlag,
    },

    /// Stop sharing one.
    Unset {
        project: String,
        key: String,

        /// Remove the environment's own, not every environment's.
        #[arg(long = "env-only")]
        env_only: bool,

        #[command(flatten)]
        protected: ProtectedFlag,
    },
}

#[derive(Subcommand)]
enum AccessCommand {
    /// Whether the repository can be read, and who is being asked.
    Status { project: String, service: String },

    /// Email the owner a link that grants read access.
    Request {
        project: String,
        service: String,

        /// The owner's address. Omit to reuse one this space has already used.
        ///
        /// GitHub publishes an address for almost no account, so this is usually
        /// the one thing that has to be typed, because the platform can find out
        /// whose repository it is and never how to reach them.
        #[arg(long)]
        email: Option<String>,
    },
}

#[derive(Subcommand)]
enum BackupCommand {
    /// List them, with the schedule and when the next one lands.
    ///
    /// Cada copia con su origen, su método (volcado de PostgreSQL o copia del
    /// volumen), cuánto tardó y, con remoto, en qué estado está cada una de sus
    /// dos réplicas en Drive, la cifrada y la sin cifrar. Mientras una corre,
    /// también su fase.
    List { project: String, service: String },

    /// Una copia, por su id, con su método, su duración, si está cifrada en el
    /// servidor, cómo se puede restaurar y la ruta de cada réplica en Drive.
    Show {
        /// El id que da `backups list`.
        backup_id: String,
    },

    /// Take one now. Waits for it.
    New { project: String, service: String },

    /// Which schedules run (daily, weekly, monthly). With none, it stops copying.
    Schedule {
        project: String,
        service: String,

        /// Any of `daily`, `weekly`, `monthly`, comma separated.
        #[arg(value_delimiter = ',')]
        schedules: Vec<String>,
    },

    /// Restaura una copia y espera, enseñando cada fase.
    ///
    /// Encima de lo que hay, antes guarda una copia de cómo está. Un volcado de
    /// PostgreSQL se restaura sin cortar el servicio, porque las consultas esperan unos
    /// segundos en el pooler mientras cambia de instancia, y durante 24 h se
    /// puede volver atrás con `backups rollback`. Una copia del volumen detiene
    /// el servicio mientras se sobrescribe, y antes de empezar dice cuántos
    /// segundos. Con
    /// `--new-environment` los datos van a un entorno nuevo, copia del de la
    /// copia, y el original no se toca. Si falla, sale con 11.
    Restore(BackupRestoreArgs),

    /// Las últimas restauraciones de un servicio, con su fase y si aún se
    /// pueden deshacer.
    Restores { project: String, service: String },

    /// Deshace una restauración encima de una base, dentro de las 24 h
    /// siguientes, y espera.
    ///
    /// La base vuelve a la instancia que tenía antes, con la misma pausa de las
    /// consultas en el pooler. Lo escrito desde la restauración se pierde.
    Rollback {
        /// El id que dan `backups restore` y `backups restores`.
        restore_id: String,

        /// El id de la restauración otra vez.
        #[arg(long, value_name = "ID")]
        confirm: Option<String>,

        #[command(flatten)]
        protected: ProtectedEnvFlag,
    },

    /// Las copias de la plataforma en Drive (las bases de cada versión y la
    /// sincronización nocturna), con la última, cuántas hay y cuánto ocupan.
    /// Solo para quien administra la instancia.
    Platform,

    /// Keep one past its retention.
    Keep { backup_id: String },

    /// Let retention have it again.
    Unkeep { backup_id: String },

    /// Delete one now.
    Remove { backup_id: String },

    /// Download one, the volume as a .tar.gz streamed to a file.
    ///
    /// The file is named as the server suggests (volume, day and id) unless
    /// `-o` says otherwise, and is written beside it until the download ends.
    Download {
        /// The id `backups list` or `backups export` shows.
        backup_id: String,

        /// Where to write it.
        #[arg(long = "output", short = 'o', value_name = "FILE")]
        file: Option<String>,

        /// Replace the file if it already exists.
        #[arg(long)]
        force: bool,
    },

    /// Every volume of a project with its latest copy, which is what to download to take it away.
    Export { project: String },

    /// Take a copy of every volume of a project that has none yet, and wait for them.
    Prepare { project: String },
}

#[derive(Args)]
struct BackupRestoreArgs {
    /// El id que da `backups list`.
    backup_id: String,

    /// El id de la copia otra vez.
    #[arg(long, value_name = "ID")]
    confirm: Option<String>,

    /// Restaura en un entorno nuevo con este nombre, sin tocar el original.
    #[arg(long, value_name = "NOMBRE")]
    new_environment: Option<String>,

    #[command(flatten)]
    protected: ProtectedEnvFlag,
}

#[derive(Subcommand)]
enum DatabaseCommand {
    /// La versión de PostgreSQL de una base y las nuevas que hay, con lo que
    /// tardaría cada una y cuánto esperan las consultas en el cambio.
    ///
    /// Como mucho una menor (misma mayor, imagen nueva) y una mayor (la última).
    /// Avisa si la copia de los datos no cabe en el disco del servidor. Una base
    /// sin pooler delante no se actualiza. En ese caso lo dice y da el comando
    /// que lo pone.
    Updates {
        project: String,
        service: String,

        /// Mira ahora en Docker Hub y en la base, en vez de usar la comprobación diaria.
        #[arg(long)]
        check: bool,
    },

    /// Actualiza la base y espera, enseñando cada fase con lo que lleva y lo
    /// que queda.
    ///
    /// Sin `--minor` ni `--major` va la mayor si la hay y, si no, la menor; al día,
    /// sale 0 sin hacer nada. Si la actualización falla, lo hecho se deshace y
    /// sale con 11. Sin pooler delante, sale con 4.
    Upgrade(DatabaseUpgradeArgs),

    /// Pone el pooler delante de una base que aún no lo tiene, y espera como
    /// `upgrade`.
    ///
    /// Las apps conectadas se redesplegarán una vez, sin cortar peticiones, y
    /// desde entonces leen `DATABASE_URL` (por el pooler) y `DIRECT_DATABASE_URL`
    /// (sesión, para migraciones y LISTEN).
    Pooler {
        project: String,
        service: String,

        /// Vuelve en cuanto empieza, sin esperar a que acabe.
        #[arg(long)]
        detach: bool,

        #[command(flatten)]
        protected: ProtectedFlag,
    },

    /// Una actualización, por el id que dan `upgrade` y `updates`, con sus fases
    /// y hasta cuándo se puede volver atrás.
    Show { upgrade_id: String },

    /// Vuelve a la mayor anterior, dentro de los 7 días siguientes a la
    /// actualización, sin perder lo escrito desde entonces.
    Rollback {
        /// El id de la actualización mayor que se deshace.
        upgrade_id: String,

        #[command(flatten)]
        protected: ProtectedFlag,
    },
}

#[derive(Args)]
struct DatabaseUpgradeArgs {
    project: String,
    service: String,

    /// La menor, con la misma mayor y una imagen nueva. Las consultas esperan unos segundos
    /// en el pooler.
    #[arg(long, conflicts_with_all = ["major", "to"])]
    minor: bool,

    /// La mayor nueva, que arranca al lado, copia los datos mientras la base sigue
    /// funcionando y cambia con las consultas en pausa. Las conexiones de
    /// sesión (`DIRECT_DATABASE_URL`) sí se cortan en el cambio.
    #[arg(long)]
    major: bool,

    /// La mayor a la que ir, como comprobación; implica `--major`.
    #[arg(long, value_name = "MAYOR")]
    to: Option<u32>,

    /// Vuelve en cuanto empieza, sin esperar a que acabe.
    #[arg(long)]
    detach: bool,

    #[command(flatten)]
    protected: ProtectedFlag,
}

#[derive(Subcommand)]
enum AccountCommand {
    /// What deleting your account would do, and where to do it.
    ///
    /// It deletes nothing, because an account is only deleted from the browser,
    /// with a fresh passkey or code and its login typed back, never with a
    /// token. This says whether it can be (an instance owner cannot; the only
    /// admin of a shared space must name another first), which spaces close
    /// with it and which ones you leave.
    Delete,

    /// Where the platform's notices reach you (alerts, the weekly digest and
    /// the warnings before a space closes).
    ///
    /// With no subcommand it says which address they go to. That is your
    /// account's email, which comes from GitHub, unless you set another one
    /// here. How you sign in does not change.
    Notices {
        #[command(subcommand)]
        command: Option<NoticesCommand>,
    },
}

#[derive(Subcommand)]
enum GithubCommand {
    /// Whether the platform's GitHub App is installed on your GitHub account.
    ///
    /// Without it the platform cannot clone your repositories. When it is
    /// missing, this prints the page that installs it. A missing App is an
    /// answer, not a failure, so the exit code is 0.
    Status,
}

#[derive(Subcommand)]
enum NoticesCommand {
    /// Send every notice to this address instead of your account's email.
    Set {
        #[arg(value_name = "EMAIL")]
        address: String,
    },

    /// Send notices back to your account's email.
    Clear,
}

#[derive(Subcommand)]
enum SessionCommand {
    /// Sign one out, by the id `fundaia sessions` printed.
    ///
    /// The id is the session token's digest rather than the token. Holding it
    /// opens nothing, which is what makes it safe to print in a table.
    Revoke { session_id: String },
}

#[derive(Subcommand)]
enum DomainCommand {
    List {
        project: String,
        service: String,
    },

    /// Add one. With no host, generates one under the platform's domain.
    Add(DomainAddArgs),

    /// Check a custom domain's DNS record and certificate now.
    Verify {
        domain_id: String,
    },

    /// Crea en Cloudflare los registros de un dominio propio ya añadido, es decir,
    /// el TXT que prueba que es tuyo y el CNAME que lo trae a Fundaia.
    ///
    /// Usa tu conexión que llegue a la zona (`fundaia dns connections`). Lo que
    /// ya está igual se deja. Si el nombre ya apunta a otro sitio, no lo toca
    /// y lo enseña como conflicto; `--replace` lo cambia. Repetirlo no duplica
    /// nada.
    Automate {
        /// El dominio (dom_…), como lo da `fundaia domains list`.
        domain_id: String,

        /// Borra los registros que hoy ocupan ese nombre y crea el CNAME. Lo
        /// que sirve hoy deja de responder en él, y mientras se emite el
        /// certificado (suele tardar unos minutos) quien entre verá un error
        /// de certificado.
        #[arg(long)]
        replace: bool,
    },

    Remove {
        domain_id: String,
    },
}

#[derive(Args)]
struct DomainAddArgs {
    project: String,

    service: String,

    host: Option<String>,

    /// Si el dominio está en una zona de Cloudflare a la que llega una de tus
    /// conexiones, crea los registros por ti (sin reemplazar ninguno que ya
    /// apunte a otro sitio). Sin conexión, el dominio se añade igual y dice
    /// qué registros crear.
    #[arg(long, requires = "host")]
    auto: bool,
}

#[derive(Subcommand)]
enum DnsCommand {
    /// Los proveedores de DNS que esta instancia sabe manejar y cómo se
    /// conectan, con tu cuenta (OAuth) o pegando un token de API.
    Providers,

    /// Dónde está el DNS de un nombre, es decir, si es Cloudflare, qué zona, cuál
    /// de tus conexiones llega a ella y qué registros tiene hoy ese nombre.
    Detect {
        /// El nombre completo, como app.midominio.com.
        host: String,
    },

    /// Tus conexiones de DNS, con la cuenta, cómo se conectó y qué zonas ve.
    Connections,

    /// Conecta tu cuenta de Cloudflare.
    ///
    /// Abre en el navegador la página de conexiones de la instancia, donde
    /// autorizas en Cloudflare (o pegas un token si la instancia no tiene
    /// OAuth). Con `--token-stdin` no abre nada, sino que lee un token de API de la
    /// entrada estándar sin enseñarlo y lo guarda cifrado como conexión. El
    /// token necesita leer zonas y editar DNS (`fundaia dns providers` da la
    /// plantilla).
    Connect(DnsConnectArgs),

    /// Desconecta una cuenta y, si se conectó con OAuth, revoca el permiso en
    /// Cloudflare. Los registros que ya creó se quedan en tu zona.
    Disconnect {
        /// La conexión (dnc_…), como la da `fundaia dns connections`.
        connection_id: String,
    },
}

#[derive(Args)]
struct DnsConnectArgs {
    /// El proveedor que conectar.
    #[arg(value_parser = ["cloudflare"])]
    provider: String,

    /// Lee el token de API de la entrada estándar en vez de abrir el
    /// navegador, por ejemplo con `fundaia dns connect cloudflare --token-stdin < token.txt`.
    /// En un terminal lo pide sin que se vea al escribir.
    #[arg(long)]
    token_stdin: bool,
}

#[derive(Args)]
struct AskArgs {
    /// The question, quoted for the shell.
    #[arg(required_unless_present = "list")]
    question: Option<String>,

    /// The project it is about, by its id, slug or name.
    #[arg(long)]
    project: Option<String>,

    /// The service it is about, within --project.
    #[arg(long, requires = "project")]
    service: Option<String>,

    /// Carry on an earlier conversation, by its id as `ask --list` shows it.
    #[arg(long, conflicts_with_all = ["project", "service"])]
    conversation: Option<String>,

    /// List your conversations instead of asking.
    #[arg(long, conflicts_with_all = ["question", "conversation"])]
    list: bool,
}

#[derive(Args)]
struct SearchArgs {
    /// What to look for, such as a name, a slug, a host, a commit sha prefix, a
    /// variable name or a word of a commit message.
    query: String,

    /// Only these kinds, repeated or comma separated, among project, service,
    /// environment, deployment, domain, variable, monitor, workflow-run and
    /// doc.
    #[arg(long, value_delimiter = ',')]
    kind: Vec<String>,

    /// Results per kind, 5 by default and up to 20.
    #[arg(long, value_parser = clap::value_parser!(u32).range(1..=20))]
    limit: Option<u32>,
}

#[derive(Args)]
struct RulesArgs {
    project: String,
    service: String,

    /// An address to try against the saved rules, for example
    /// `https://tienda.com/blog/x` or a path such as `/api/pedidos`.
    #[arg(long = "try", value_name = "URL")]
    trial: Option<String>,

    /// The method of the request to try, GET by default.
    #[arg(long, requires = "trial")]
    method: Option<String>,

    /// The Origin a browser would send with it.
    #[arg(long, requires = "trial")]
    origin: Option<String>,
}

#[derive(Subcommand)]
enum RedirectCommand {
    /// The redirects of a service.
    List { project: String, service: String },

    /// Add one, or replace the one from the same host or path.
    Add {
        project: String,
        service: String,
        /// One of the service's hostnames, or a path such as `/old` or `/blog/*`.
        from: String,
        /// A host for a host redirect; a path or an `https://` address, with
        /// `:splat` where the star's match goes, for a path one.
        to: String,
        /// 301, 302, 307 or 308.
        #[arg(long, default_value_t = 301)]
        status: u16,
    },

    /// Remove the one from this host or path.
    Rm {
        project: String,
        service: String,
        from: String,
    },
}

#[derive(Subcommand)]
enum HeaderCommand {
    /// The headers the gateway adds.
    List { project: String, service: String },

    /// Add one, or change the one with the same name.
    Set {
        project: String,
        service: String,
        name: String,
        value: String,
        /// Replace the service's own value too; without it, only when the
        /// answer lacks the header.
        #[arg(long = "override")]
        replaces: bool,
    },

    /// Remove one by name.
    Rm {
        project: String,
        service: String,
        name: String,
    },

    /// Add HSTS, X-Content-Type-Options, Referrer-Policy, X-Frame-Options and
    /// frame-ancestors where they are missing.
    Security { project: String, service: String },
}

#[derive(Args)]
struct CorsArgs {
    project: String,
    service: String,

    /// An origin that may call, such as `https://tienda.com`,
    /// `https://*.tienda.com` for its subdomains, or `*`. Repeat it for
    /// several.
    #[arg(
        long = "origin",
        required_unless_present = "off",
        conflicts_with = "off"
    )]
    origins: Vec<String>,

    /// A method allowed; GET, HEAD, POST, PUT, PATCH and DELETE when omitted.
    #[arg(long = "method", conflicts_with = "off")]
    methods: Vec<String>,

    /// A request header allowed; Content-Type and Authorization when omitted,
    /// `*` for whatever the browser asks.
    #[arg(long = "header", conflicts_with = "off")]
    headers: Vec<String>,

    /// A response header the browser may read.
    #[arg(long = "expose", conflicts_with = "off")]
    expose: Vec<String>,

    /// Allow cookies and Authorization; then `*` is not an origin.
    #[arg(long, conflicts_with = "off")]
    credentials: bool,

    /// Seconds a browser keeps the preflight answer, 0 to 86400.
    #[arg(long, conflicts_with = "off")]
    max_age: Option<u32>,

    /// Remove CORS, so the answers carry whatever the service says.
    #[arg(long)]
    off: bool,
}

#[derive(Subcommand)]
enum RouteCommand {
    /// The path routes of a service, and whether each can be followed.
    List { project: String, service: String },

    /// Send a prefix to another public service of the same environment.
    Add {
        project: String,
        service: String,
        /// `/api`, `/api/v2`.
        prefix: String,
        /// The service that answers it, by name, slug or id.
        target: String,
        /// Send `/api/x` as `/x`; the service reads the prefix from
        /// `X-Forwarded-Prefix`.
        #[arg(long)]
        strip: bool,
    },

    /// Remove the route of this prefix.
    Rm {
        project: String,
        service: String,
        prefix: String,
    },
}

#[derive(Args)]
struct ErrorPageArgs {
    project: String,
    service: String,

    /// 502, 503, 504 or waiting.
    page: String,

    /// The HTML file, or `-` to read it from the input.
    file: Option<String>,

    /// Back to the platform's page.
    #[arg(long, conflicts_with = "file")]
    default: bool,

    /// Turn the waiting page off; for 502, 503 or 504, the same as --default.
    #[arg(long, conflicts_with_all = ["file", "default"])]
    off: bool,
}

#[derive(Args)]
struct ReleaseFlags {
    /// In a protected environment, its name typed back.
    #[arg(long, value_name = "ENTORNO")]
    confirm: Option<String>,

    /// Deploy even though the environment is frozen. The override is written
    /// in the project's history with your name.
    #[arg(long)]
    force: bool,
}

#[derive(Args)]
struct ProtectedFlag {
    /// In a protected environment, its name typed back.
    #[arg(long, value_name = "ENTORNO")]
    confirm: Option<String>,
}

#[derive(Args)]
struct ProtectedEnvFlag {
    /// In a protected environment, its name typed back.
    #[arg(long = "confirm-env", value_name = "ENTORNO")]
    confirm_env: Option<String>,
}

#[derive(Args)]
struct UpArgs {
    project: String,
    service: String,

    /// Which directory to send, the current one by default.
    #[arg(long, default_value = ".")]
    path: String,

    /// Store the code without deploying it.
    #[arg(long = "no-deploy")]
    no_deploy: bool,

    /// Send it and return, without watching the pipeline.
    #[arg(long)]
    detach: bool,

    #[command(flatten)]
    release: ReleaseFlags,
}

#[derive(Args)]
struct DeployArgs {
    project: String,
    service: String,

    /// Reuse the current image instead of building.
    #[arg(long)]
    restart: bool,

    /// Build again even when an identical image of the same commit was already
    /// built, for a dependency that moved under the same lockfile. Only for a
    /// service built from code.
    #[arg(long = "no-cache", conflicts_with = "restart")]
    no_cache: bool,

    /// Start it and return, without watching.
    #[arg(long)]
    detach: bool,

    #[command(flatten)]
    release: ReleaseFlags,
}

#[derive(Args)]
struct RedeployArgs {
    project: String,
    service: String,
    /// The number shown by `history`.
    number: u32,

    #[command(flatten)]
    release: ReleaseFlags,
}

#[derive(Args)]
struct RollbackArgs {
    project: String,
    service: String,
    /// The number shown by `history`.
    number: u32,

    #[command(flatten)]
    protected: ProtectedFlag,
}

#[derive(Args)]
struct StopArgs {
    project: String,
    service: String,

    #[command(flatten)]
    protected: ProtectedFlag,
}

#[derive(Args)]
struct BulkArgs {
    /// What to do to each of them.
    #[arg(value_parser = ["deploy", "restart", "sleep", "wake"])]
    action: String,

    project: String,

    /// The services, by name, slug or id. All of them when omitted.
    services: Vec<String>,

    #[command(flatten)]
    release: ReleaseFlags,
}

#[derive(Subcommand)]
enum FreezeCommand {
    /// Whether `--env`'s environment is frozen now, until when and why, the
    /// next window, every freeze of the project and what waits for it to end.
    Status { project: String },

    /// Freeze from now until a moment, for a duration or until lifted.
    Now(FreezeNowArgs),

    /// Freeze on a recurring window, in local time, such as `V 18:00 - L 08:00`
    /// or `L-V 22:00-06:00`. Several separated by `;`.
    Window(FreezeWindowArgs),

    /// End a freeze now, or remove a window, by the id `status` prints.
    Lift { project: String, freeze: String },
}

#[derive(Args)]
struct FreezeNowArgs {
    project: String,

    /// Why, in one sentence. Whoever tries to deploy reads it.
    #[arg(long)]
    reason: String,

    /// When it ends, as `2026-10-20 08:00` (local time), an ISO date with its
    /// zone, or a duration (`30m`, `4h`, `2d`). Until lifted, unless said.
    #[arg(long)]
    until: Option<String>,

    /// The zone of `--until`. Europe/Madrid unless said.
    #[arg(long)]
    timezone: Option<String>,

    /// Only `--env`'s environment (or the default one), not the whole project.
    #[arg(long = "env-only")]
    env_only: bool,
}

#[derive(Args)]
struct FreezeWindowArgs {
    project: String,

    /// The window, such as `V 18:00 - L 08:00` or `L-V 22:00-06:00`.
    window: String,

    /// Why, in a sentence.
    #[arg(long)]
    reason: String,

    /// When the window stops repeating. For ever, unless said.
    #[arg(long)]
    until: Option<String>,

    /// The zone of the window's hours. Europe/Madrid unless said.
    #[arg(long)]
    timezone: Option<String>,

    /// Only `--env`'s environment (or the default one), not the whole project.
    #[arg(long = "env-only")]
    env_only: bool,
}

#[derive(Subcommand)]
enum ScheduleCommand {
    /// What is scheduled on a service, when it runs next and how it last went.
    List { project: String, service: String },

    /// Schedule `restart`, `deploy`, `sleep` or `wake`, once with `--at` or
    /// repeating with `--cron` (five fields, UTC, at most every 15 minutes).
    Add(ScheduleAddArgs),

    /// Remove one, by the id `list` prints.
    Rm {
        project: String,
        service: String,
        action: String,
    },
}

#[derive(Args)]
struct ScheduleAddArgs {
    project: String,
    service: String,

    #[arg(value_parser = ["restart", "deploy", "sleep", "wake"])]
    action: String,

    /// Once, at `2026-10-20 22:00` in local time, an ISO date with its zone, or
    /// a duration from now (`2h`).
    #[arg(long, conflicts_with = "cron", required_unless_present = "cron")]
    at: Option<String>,

    /// Repeating, with a five-field cron expression in UTC.
    #[arg(long)]
    cron: Option<String>,

    /// The zone of `--at`. Europe/Madrid unless said.
    #[arg(long)]
    timezone: Option<String>,

    #[command(flatten)]
    protected: ProtectedFlag,
}

#[derive(Subcommand)]
enum AutoPromoteCommand {
    /// The project's rules, and how each was last checked.
    List { project: String },

    /// When `from` has been live and healthy for `--minutes`, promote it to `to`.
    Add(AutoPromoteArgs),

    /// Stop promoting on its own, by the rule id `list` prints.
    Rm { project: String, rule: String },
}

#[derive(Args)]
struct AutoPromoteArgs {
    project: String,

    /// The environment that deploys first, such as staging.
    from: String,

    /// The environment that receives it, such as production.
    to: String,

    /// Only these services, by name. Every one in both, unless said.
    services: Vec<String>,

    /// How long live and healthy in `from` before promoting. 10 unless said.
    #[arg(long)]
    minutes: Option<u32>,

    #[command(flatten)]
    protected: ProtectedFlag,
}

fn main() {
    let _ = rustls::crypto::ring::default_provider().install_default();
    let cli = Cli::parse();
    let format = output::chosen(cli.json);

    if cli.no_color || format.is_json() {
        owo_colors::set_override(false);
        theme::silence();
    }

    if !matches!(cli.command, Command::Completions { .. }) {
        changelog::history::record(env!("CARGO_PKG_VERSION"));
    }

    let runtime;
    let outcome = if asks_the_registry(&cli.command) {
        runtime = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .expect("the async runtime starts");

        runtime.block_on(async {
            let update = runs_the_daily_update(&cli.command)
                .then(|| update::UpdateCheck::start(env!("CARGO_PKG_VERSION"), format.is_json()));
            let outcome = run(cli, format).await;
            if let Some(update) = update {
                update.finish().await;
            }
            outcome
        })
    } else {
        run_offline(&cli.command, format)
    };

    if let Err(error) = outcome {
        if let Some(code) = exit::child_exit(&error) {
            std::process::exit(code);
        }
        let status = exit::classify(&error);

        if format.is_json() {
            output::emit_error(&error, exit::hint_for(&error, status));
            std::process::exit(status.code());
        }

        eprintln!();
        eprintln!("  {} {error}", theme::CROSS.style(theme::danger()));

        for cause in error.chain().skip(1) {
            eprintln!("    {}", cause.style(theme::muted()));
        }

        if let Some(hint) = exit::hint_for(&error, status) {
            eprintln!("    {}", hint.style(theme::muted()));
        }

        eprintln!();
        std::process::exit(status.code());
    }
}

fn asks_the_registry(command: &Command) -> bool {
    !matches!(
        command,
        Command::Completions { .. } | Command::Schema | Command::Guide | Command::Skill { .. }
    )
}

fn runs_the_daily_update(command: &Command) -> bool {
    asks_the_registry(command) && !matches!(command, Command::Upgrade { .. })
}

fn built() -> clap::Command {
    let mut command = Cli::command();
    command.build();
    command
}

fn run_offline(command: &Command, format: Format) -> Result<()> {
    match command {
        Command::Completions { shell } => {
            clap_complete::generate(*shell, &mut built(), "fundaia", &mut std::io::stdout());
            Ok(())
        }
        Command::Schema => commands::schema::run(&built(), format),
        Command::Guide => commands::guide::run(format),
        Command::Skill { command } => match command {
            None | Some(SkillCommand::Show) => commands::skill::show(&built(), format),
            Some(SkillCommand::Install { project }) => {
                commands::skill::install(&built(), *project, format)
            }
            Some(SkillCommand::Path { project }) => commands::skill::print_path(*project, format),
        },
        _ => unreachable!("only the commands that reach nothing are answered offline"),
    }
}

async fn run(cli: Cli, format: Format) -> Result<()> {
    match &cli.command {
        Command::Login(LoginArgs {
            url,
            as_profile,
            no_browser,
        }) => return commands::login::run(url, as_profile, !no_browser).await,
        Command::Logout(LogoutArgs { profile }) => {
            return commands::login::logout(profile.as_deref())
        }
        Command::Profiles => return commands::profiles::list(format),
        Command::Use(UseArgs { profile }) => return commands::profiles::select(profile, format),
        Command::Upgrade { check } => {
            return update::upgrade(env!("CARGO_PKG_VERSION"), *check).await
        }
        Command::Changelog(ChangelogArgs {
            release,
            all,
            since,
            count,
            history,
            platform,
        }) => {
            let query = commands::changelog::Query {
                all: *all,
                version: release.clone(),
                since: since.clone(),
                count: *count,
            };
            return if *history {
                commands::changelog::show_history(format)
            } else if *platform {
                commands::changelog::show_platform(&connect_publicly(&cli)?, &query, format).await
            } else {
                commands::changelog::show(&query, format)
            };
        }
        Command::Completions { .. } | Command::Schema | Command::Guide | Command::Skill { .. } => {
            return run_offline(&cli.command, format)
        }
        Command::Plans(args) if args.lists_the_catalogue() => {
            return commands::plans::catalogue(&connect_publicly(&cli)?, format).await
        }
        _ => {}
    }

    let client = connect(&cli)?.with_environment(cli.environment.as_deref());

    match cli.command {
        Command::Login(_)
        | Command::Logout(_)
        | Command::Profiles
        | Command::Use(_)
        | Command::Upgrade { .. }
        | Command::Changelog(_)
        | Command::Completions { .. }
        | Command::Schema
        | Command::Guide
        | Command::Skill { .. } => {
            unreachable!("handled above")
        }

        Command::Whoami => commands::login::whoami(&client, format).await,

        Command::Status => commands::read::status(&client, format).await,
        Command::Projects => commands::read::projects(&client, format).await,

        Command::Project { command } => match command {
            ProjectCommand::New {
                name,
                description,
                workspace,
            } => {
                commands::write::create_project(
                    &client,
                    &name,
                    description.as_deref(),
                    workspace.as_deref(),
                )
                .await
            }
            ProjectCommand::Rename {
                project,
                name,
                description,
            } => {
                commands::manage::rename_project(
                    &client,
                    &project,
                    name.as_deref(),
                    description.as_deref(),
                )
                .await
            }
            ProjectCommand::Deletion { project } => {
                commands::deletion::preview(&client, &project, format).await
            }
            ProjectCommand::Delete { project, confirm } => {
                commands::manage::delete_project(&client, &project, confirm.as_deref(), format)
                    .await
            }
            ProjectCommand::Move { project, workspace } => {
                commands::manage::move_project(&client, &project, &workspace).await
            }
            ProjectCommand::Star { project } => {
                commands::manage::favorite_project(&client, &project, true, format).await
            }
            ProjectCommand::Unstar { project } => {
                commands::manage::favorite_project(&client, &project, false, format).await
            }
            ProjectCommand::Picture {
                project,
                file,
                find,
                remove,
            } => {
                let change = match (file, find, remove) {
                    (Some(path), _, _) => commands::manage::PictureChange::Upload(path),
                    (None, true, _) => commands::manage::PictureChange::Find,
                    (None, false, true) => commands::manage::PictureChange::Remove,
                    (None, false, false) => commands::manage::PictureChange::Show,
                };
                commands::manage::project_picture(&client, &project, change, format).await
            }
            ProjectCommand::Notes {
                project,
                set,
                clear,
            } => {
                let change = match (set, clear) {
                    (Some(source), _) => commands::manage::NotesChange::Set(source),
                    (None, true) => commands::manage::NotesChange::Clear,
                    (None, false) => commands::manage::NotesChange::Show,
                };
                commands::manage::project_notes(&client, &project, change, format).await
            }
        },
        Command::Envs { project } => commands::environments::list(&client, &project, format).await,
        Command::Webhooks { project } => commands::webhooks::list(&client, &project, format).await,
        Command::Webhook { command } => match command {
            WebhookCommand::Add {
                project,
                url,
                name,
                format: webhook_format,
                events,
            } => {
                commands::webhooks::add(
                    &client,
                    commands::webhooks::AddRequest {
                        project: &project,
                        url: &url,
                        name: name.as_deref(),
                        format: webhook_format.as_deref(),
                        events: &events,
                    },
                    format,
                )
                .await
            }
            WebhookCommand::Set {
                project,
                webhook,
                name,
                events,
                pause,
                resume,
            } => {
                commands::webhooks::set(
                    &client,
                    commands::webhooks::SetRequest {
                        project: &project,
                        webhook: &webhook,
                        name: name.as_deref(),
                        events: events.as_deref(),
                        enabled: if pause {
                            Some(false)
                        } else if resume {
                            Some(true)
                        } else {
                            None
                        },
                    },
                    format,
                )
                .await
            }
            WebhookCommand::Rm { project, webhook } => {
                commands::webhooks::remove(&client, &project, &webhook, format).await
            }
            WebhookCommand::Test { project, webhook } => {
                commands::webhooks::test(&client, &project, &webhook, format).await
            }
        },
        Command::Drains { project, command } => match (command, project) {
            (Some(DrainsCommand::Add(args)), _) => {
                let headers = args.target.headers.clone();
                commands::drains::add(
                    &client,
                    &args.project,
                    drain_draft(
                        &args.target,
                        &headers,
                        Some(&args.kind),
                        Some(args.build),
                        None,
                    ),
                    format,
                )
                .await
            }
            (Some(DrainsCommand::Set(args)), _) => {
                let headers = args.target.headers.clone();
                let enabled = if args.pause {
                    Some(false)
                } else if args.resume {
                    Some(true)
                } else {
                    None
                };
                commands::drains::set(
                    &client,
                    &args.project,
                    &args.drain,
                    drain_draft(&args.target, &headers, None, args.build, enabled),
                    format,
                )
                .await
            }
            (Some(DrainsCommand::Test { project, drain }), _) => {
                commands::drains::test(&client, &project, &drain, format).await
            }
            (Some(DrainsCommand::Rm { project, drain }), _) => {
                commands::drains::remove(&client, &project, &drain, format).await
            }
            (None, Some(project)) => commands::drains::list(&client, &project, format).await,
            (None, None) => unreachable!("clap requires the project when there is no subcommand"),
        },
        Command::Analytics(AnalyticsArgs {
            project,
            service,
            range,
        }) => commands::analytics::run(&client, &project, service.as_deref(), &range, format).await,
        Command::Site {
            command: SiteCommand::Analytics(SiteAnalyticsArgs { range }),
        } => commands::site::analytics(&client, &range, format).await,
        Command::Site {
            command: SiteCommand::Exclude { account, confirm },
        } => commands::site::exclude(&client, &account, confirm.as_deref(), format).await,
        Command::Servers { command } => match command {
            ServersCommand::List => commands::servers::list(&client, format).await,
            ServersCommand::Show { server } => {
                commands::servers::show(&client, &server, format).await
            }
            ServersCommand::Add(args) => {
                commands::servers::add(
                    &client,
                    commands::servers::ServerRequest {
                        name: &args.name,
                        connection: &args.connection,
                        address: &args.address,
                        identity: args.identity.as_deref(),
                        region: args.region.as_deref(),
                        labels: &args.labels,
                    },
                    format,
                )
                .await
            }
            ServersCommand::Cordon { server } => {
                commands::servers::cordon(&client, &server, true, format).await
            }
            ServersCommand::Uncordon { server } => {
                commands::servers::cordon(&client, &server, false, format).await
            }
            ServersCommand::Failover { server, switch } => {
                commands::servers::failover(&client, &server, switch == "on", format).await
            }
            ServersCommand::Drain { server, dry_run } => {
                commands::servers::drain(&client, &server, dry_run, format).await
            }
            ServersCommand::Rm { server, confirm } => {
                commands::servers::remove(&client, &server, confirm.as_deref(), format).await
            }
            ServersCommand::Label(args) => {
                commands::servers::label(&client, &args.server, &args.labels, &args.remove, format)
                    .await
            }
            ServersCommand::Rebalance { apply, threshold } => {
                commands::servers::rebalance(&client, apply, threshold, format).await
            }
            ServersCommand::Metrics { server, range } => {
                commands::servers::metrics(&client, &server, &range, format).await
            }
            ServersCommand::Bootstrap { user, script } => {
                commands::servers::bootstrap(&client, &user, script, format).await
            }
            ServersCommand::Test {
                connection,
                identity,
            } => {
                commands::servers::test_connection(
                    &client,
                    &connection,
                    identity.as_deref(),
                    format,
                )
                .await
            }
        },
        Command::Env { command } => match command {
            EnvCommand::Server {
                project,
                environment,
            } => {
                commands::servers::environment_server(&client, &project, &environment, format).await
            }
            EnvCommand::Move {
                project,
                environment,
                to,
                wait,
            } => {
                commands::servers::move_environment(
                    &client,
                    &project,
                    &environment,
                    &to,
                    wait,
                    format,
                )
                .await
            }
            EnvCommand::New {
                project,
                name,
                from,
                empty,
                no_deploy,
                ttl,
            } => {
                commands::environments::create(
                    &client,
                    commands::environments::EnvironmentRequest {
                        project: &project,
                        name: &name,
                        from: from.as_deref(),
                        empty,
                        no_deploy,
                        ttl: ttl.as_deref(),
                    },
                    format,
                )
                .await
            }
            EnvCommand::Expire {
                project,
                environment,
                ttl,
            } => {
                commands::environments::expire(&client, &project, &environment, &ttl, format).await
            }
            EnvCommand::Promote(arguments) => {
                commands::environments::promote(
                    &client.with_release(
                        arguments.release.confirm.as_deref(),
                        arguments.release.force,
                    ),
                    commands::environments::PromoteRequest {
                        project: &arguments.project,
                        from: &arguments.from,
                        to: &arguments.to,
                        services: &arguments.services,
                        dry_run: arguments.dry_run,
                    },
                    format,
                )
                .await
            }
            EnvCommand::CopyData(arguments) => {
                commands::environments::copy_data(
                    &client,
                    commands::environments::DataCopyRequest {
                        project: &arguments.project,
                        from: &arguments.from,
                        to: &arguments.to,
                        services: &arguments.services,
                        confirmation: arguments.confirm.as_deref(),
                        dry_run: arguments.dry_run,
                    },
                    format,
                )
                .await
            }
            EnvCommand::Diff { project, from, to } => {
                commands::environments::diff(&client, &project, &from, &to, format).await
            }
            EnvCommand::Rename {
                project,
                environment,
                name,
            } => {
                commands::environments::rename(&client, &project, &environment, &name, format).await
            }
            EnvCommand::Rm {
                project,
                environment,
                confirm,
            } => {
                commands::environments::remove(
                    &client,
                    &project,
                    &environment,
                    confirm.as_deref(),
                    format,
                )
                .await
            }
            EnvCommand::Copy {
                project,
                service,
                from,
                to,
                no_deploy,
            } => {
                commands::environments::copy(
                    &client,
                    commands::environments::CopyRequest {
                        project: &project,
                        service: &service,
                        from: from.as_deref(),
                        to: &to,
                        no_deploy,
                    },
                    format,
                )
                .await
            }
            EnvCommand::Require {
                project,
                environment,
                labels,
                clear,
            } => {
                let labels = if clear { Vec::new() } else { labels };
                commands::servers::require_labels(&client, &project, &environment, &labels, format)
                    .await
            }
            EnvCommand::AutoPromote { command } => match command {
                AutoPromoteCommand::List { project } => {
                    commands::release::auto_promotions(&client, &project, format).await
                }
                AutoPromoteCommand::Add(arguments) => {
                    commands::release::auto_promote(
                        &client,
                        commands::release::RuleRequest {
                            project: &arguments.project,
                            from: &arguments.from,
                            to: &arguments.to,
                            services: &arguments.services,
                            minutes: arguments.minutes,
                            confirm: arguments.protected.confirm.as_deref(),
                        },
                        format,
                    )
                    .await
                }
                AutoPromoteCommand::Rm { project, rule } => {
                    commands::release::remove_auto_promotion(&client, &project, &rule, format).await
                }
            },
            EnvCommand::Protect {
                project,
                environment,
            } => {
                commands::release::protect(&client, &project, &environment, true, None, format)
                    .await
            }
            EnvCommand::Unprotect {
                project,
                environment,
                confirm,
            } => {
                commands::release::protect(
                    &client,
                    &project,
                    &environment,
                    false,
                    confirm.as_deref(),
                    format,
                )
                .await
            }
        },
        Command::Services { project } => commands::read::services(&client, &project, format).await,
        Command::Service { project, service } => {
            commands::read::service(&client, &project, &service, format).await
        }
        Command::Canvas { command } => match command {
            CanvasCommand::Show { project, map } => {
                commands::read::canvas(&client, &project, map, format).await
            }
            CanvasCommand::Move {
                project,
                service,
                x,
                y,
            } => commands::write::move_on_canvas(&client, &project, &service, x, y, format).await,
            CanvasCommand::Arrange { project, layout } => {
                commands::write::arrange_canvas(&client, &project, &layout, format).await
            }
        },

        Command::Templates { command } => match command {
            None => commands::write::templates(&client, format).await,
            Some(TemplatesCommand::Show { key }) => {
                commands::catalogue::show_template(&client, &key, format).await
            }
        },
        Command::DeployLink(args) => {
            commands::catalogue::deploy_link(
                &client,
                api::client::DeployLinkRequest {
                    template: args.stack.as_deref(),
                    repository: args.repo.as_deref(),
                    branch: args.branch.as_deref(),
                    root_directory: args.root.as_deref(),
                    name: args.name.as_deref(),
                    theme: &args.theme,
                },
                args.html,
                format,
            )
            .await
        }

        Command::New(NewArgs {
            project,
            name,
            repo,
            image,
            template,
            upload,
            branch,
            connect_to,
            no_deploy,
            setup_token,
            model,
            effort,
        }) => {
            commands::write::create_service(
                &client,
                commands::write::ServiceRequest {
                    project: &project,
                    name: &name,
                    repo: repo.as_deref(),
                    image: image.as_deref(),
                    template: template.as_deref(),
                    upload,
                    branch: &branch,
                    connect_to: &connect_to,
                    no_deploy,
                    setup_token: setup_token.as_deref(),
                    model: model.as_deref(),
                    effort: effort.as_deref(),
                },
                format,
            )
            .await
        }

        Command::Agent(AgentArgs {
            project,
            service,
            model,
            effort,
            setup_token,
        }) => {
            commands::write::agent(
                &client,
                &project,
                &service,
                api::models::AgentSetupPatch {
                    model,
                    effort,
                    setup_token,
                },
                format,
            )
            .await
        }

        Command::Rename {
            project,
            service,
            name,
        } => commands::manage::rename_service(&client, &project, &service, &name).await,

        Command::Up(UpArgs {
            project,
            service,
            path,
            no_deploy,
            detach,
            release,
        }) => {
            commands::upload::run(
                &client.with_release(release.confirm.as_deref(), release.force),
                &project,
                &service,
                std::path::Path::new(&path),
                !no_deploy,
                !detach,
                format,
            )
            .await
        }

        Command::Uploads { project, service } => {
            commands::upload::list(&client, &project, &service, format).await
        }

        Command::Deploy(DeployArgs {
            project,
            service,
            restart,
            no_cache,
            detach,
            release,
        }) => {
            commands::deploy::run(
                &client.with_release(release.confirm.as_deref(), release.force),
                commands::deploy::DeployRequest {
                    project: &project,
                    service: &service,
                    restart,
                    no_cache,
                    follow: !detach,
                },
                format,
            )
            .await
        }

        Command::Redeploy(RedeployArgs {
            project,
            service,
            number,
            release,
        }) => {
            commands::deploy::redeploy(
                &client.with_release(release.confirm.as_deref(), release.force),
                &project,
                &service,
                number,
                format,
            )
            .await
        }

        Command::Rollback(RollbackArgs {
            project,
            service,
            number,
            protected,
        }) => {
            commands::deploy::rollback(
                &client.with_release(protected.confirm.as_deref(), false),
                &project,
                &service,
                number,
                format,
            )
            .await
        }

        Command::Cancel {
            project,
            service,
            deployment,
        } => commands::deploy::cancel(&client, &project, &service, deployment, format).await,

        Command::Stop(StopArgs {
            project,
            service,
            protected,
        }) => {
            commands::write::stop(
                &client.with_release(protected.confirm.as_deref(), false),
                &project,
                &service,
            )
            .await
        }

        Command::Bulk(BulkArgs {
            action,
            project,
            services,
            release,
        }) => {
            commands::bulk::run(
                &client.with_release(release.confirm.as_deref(), release.force),
                &action,
                &project,
                &services,
                format,
            )
            .await
        }

        Command::Hooks { command } => match command {
            HookCommand::List { project, service } => {
                commands::hooks::list(&client, &project, &service, format).await
            }
            HookCommand::Add {
                project,
                service,
                name,
            } => commands::hooks::add(&client, &project, &service, &name, format).await,
            HookCommand::Rm {
                project,
                service,
                hook,
            } => commands::hooks::remove(&client, &project, &service, &hook, format).await,
        },

        Command::History {
            project,
            service,
            limit,
            commit,
        } => {
            commands::read::history(
                &client,
                &project,
                &service,
                limit,
                commit.as_deref(),
                format,
            )
            .await
        }

        Command::Commit(CommitArgs {
            project,
            service,
            commit,
            file,
            stat,
        }) => commands::read::commit(&client, &project, &service, commit, file, stat, format).await,

        Command::Watch { project, service } => {
            commands::watch::run(&client, project.as_deref(), service.as_deref(), format).await
        }

        Command::Logs(LogsArgs {
            project,
            service,
            follow,
            tail,
            stream,
            step,
            deployment,
            timestamps,
            trace,
        }) => {
            commands::logs::run(
                &client,
                &project,
                &service,
                commands::logs::LogQuery {
                    follow,
                    tail,
                    stream_filter: stream.as_deref(),
                    stage: step.as_deref(),
                    number: deployment,
                    timestamps,
                    trace: trace.as_deref(),
                },
                format,
            )
            .await
        }

        Command::Incidents {
            project,
            service,
            decided,
        } => commands::read::incidents(&client, &project, &service, decided, format).await,

        Command::Workflows { command } => match command {
            WorkflowCommand::List { project, refresh } => {
                commands::workflows::list(&client, &project, refresh, format).await
            }
            WorkflowCommand::Runs {
                project,
                path,
                commit,
                limit,
            } => {
                commands::workflows::runs(
                    &client,
                    &project,
                    path.as_deref(),
                    commit.as_deref(),
                    limit,
                    format,
                )
                .await
            }
            WorkflowCommand::Run {
                project,
                path,
                branch,
                inputs,
            } => {
                commands::workflows::run(
                    &client,
                    &project,
                    &path,
                    branch.as_deref(),
                    &inputs,
                    format,
                )
                .await
            }
            WorkflowCommand::Show { run_id } => {
                commands::workflows::show(&client, &run_id, format).await
            }
            WorkflowCommand::Logs { job_id } => {
                commands::workflows::logs(&client, &job_id, format).await
            }
            WorkflowCommand::Cancel { run_id } => {
                commands::workflows::cancel(&client, &run_id, format).await
            }
            WorkflowCommand::Rerun { run_id } => {
                commands::workflows::rerun(&client, &run_id, format).await
            }
            WorkflowCommand::Stats { project, limit } => {
                commands::workflows::stats(&client, &project, limit, format).await
            }
            WorkflowCommand::Wait { run_id, timeout } => {
                commands::workflows::wait(&client, &run_id, timeout, format).await
            }
            WorkflowCommand::Artifact { job_id, into } => {
                commands::workflows::artifact(&client, &job_id, into.as_deref(), format).await
            }
        },

        Command::Approvals { project, service } => {
            commands::read::approvals(&client, &project, service.as_deref(), format).await
        }

        Command::Approve { id } => commands::write::approve_deployment(&client, &id, format).await,

        Command::Reject { id } => commands::write::reject_deployment(&client, &id, format).await,

        Command::Autofix(AutofixArgs {
            project,
            service,
            mode,
            agent,
            model,
            min_occurrences,
            daily_limit,
        }) => {
            commands::read::autofix(
                &client,
                &project,
                &service,
                api::models::AutofixPatch {
                    mode,
                    agent_service_environment_id: agent,
                    model,
                    minimum_occurrences: min_occurrences,
                    daily_limit,
                },
                format,
            )
            .await
        }

        Command::Fix { id, command } => match (command, id) {
            (
                Some(FixCommand::Deployment {
                    project,
                    service,
                    number,
                }),
                _,
            ) => {
                commands::repair::fix_deployment(&client, &project, &service, number, format).await
            }
            (None, Some(id)) => commands::write::fix_incident(&client, &id, format).await,
            (None, None) => unreachable!("clap requires the id when there is no subcommand"),
        },

        Command::Attention => commands::insights::attention(&client, format).await,
        Command::Health { project } => commands::insights::health(&client, &project, format).await,
        Command::Diagnose { project, service } => {
            commands::insights::diagnose(&client, &project, &service, format).await
        }
        Command::Grep(GrepArgs {
            project,
            text,
            service,
            level,
            stream,
            hours,
            limit,
        }) => {
            commands::insights::grep(
                &client,
                &project,
                commands::insights::GrepQuery {
                    text: &text,
                    service: service.as_deref(),
                    level: level.as_deref(),
                    stream: stream.as_deref(),
                    hours,
                    limit,
                },
                format,
            )
            .await
        }
        Command::Deps { project, service } => {
            commands::insights::dependencies(&client, &project, &service, format).await
        }
        Command::Import(args) => {
            let text = std::fs::read_to_string(&args.file)
                .with_context(|| format!("could not read {}", args.file))?;
            if commands::creation::is_compose(&args.file, &text) {
                commands::creation::import_compose(
                    &client,
                    commands::creation::ComposeRequest {
                        text: &text,
                        name: args.name.as_deref(),
                        workspace: args.workspace.as_deref(),
                        project: args.project.as_deref(),
                        repository: args.repo.as_deref(),
                        branch: args.branch.as_deref(),
                        deploy: args.deploy,
                    },
                    format,
                )
                .await
            } else {
                commands::insights::import(
                    &client,
                    &args.file,
                    args.name.as_deref(),
                    args.workspace.as_deref(),
                    args.deploy,
                    format,
                )
                .await
            }
        }
        Command::Stack { command } => match command {
            StackCommand::List => commands::creation::list_stacks(&client, format).await,
            StackCommand::Add {
                project,
                stack,
                no_deploy,
            } => {
                commands::creation::add_stack(
                    &client,
                    commands::creation::StackRequest {
                        key: &stack,
                        project: Some(&project),
                        name: None,
                        workspace: None,
                        deploy: !no_deploy,
                    },
                    format,
                )
                .await
            }
            StackCommand::New {
                stack,
                name,
                workspace,
                no_deploy,
            } => {
                commands::creation::add_stack(
                    &client,
                    commands::creation::StackRequest {
                        key: &stack,
                        project: None,
                        name: name.as_deref(),
                        workspace: workspace.as_deref(),
                        deploy: !no_deploy,
                    },
                    format,
                )
                .await
            }
        },
        Command::Duplicate {
            project,
            service,
            name,
            no_deploy,
        } => {
            commands::creation::duplicate(&client, &project, &service, &name, !no_deploy, format)
                .await
        }
        Command::Export { project, file } => {
            commands::insights::export(&client, &project, file.as_deref(), format).await
        }
        Command::Compare {
            project,
            service,
            from,
            to,
        } => commands::insights::compare(&client, &project, &service, from, to, format).await,
        Command::Probe {
            project,
            service,
            path,
        } => commands::insights::probe(&client, &project, &service, &path, format).await,
        Command::Wake { project, service } => {
            commands::insights::wake(&client, &project, &service, format).await
        }
        Command::Replicas { project, service } => {
            commands::replicas::list(&client, &project, &service, format).await
        }
        Command::Security { command } => match command {
            SecurityCommand::Scan {
                project,
                service,
                fix,
                wait,
            } => commands::repair::scan(&client, &project, &service, fix, wait, format).await,
            SecurityCommand::Show { scan_id } => {
                commands::repair::show(&client, &scan_id, format).await
            }
            SecurityCommand::List { project, service } => {
                commands::repair::list(&client, &project, &service, format).await
            }
        },
        Command::Issue { kind, id } => commands::repair::issue(&client, &kind, &id, format).await,

        Command::Incident { id, status } => {
            commands::write::decide_incident(&client, &id, &status, format).await
        }

        Command::SignIns { limit } => commands::read::sign_ins(&client, limit, format).await,

        Command::Account { command } => match command {
            AccountCommand::Delete => commands::account::delete(&client, format).await,
            AccountCommand::Notices { command } => match command {
                None => commands::account::notices(&client, format).await,
                Some(NoticesCommand::Set { address }) => {
                    commands::account::set_notices(&client, &address, format).await
                }
                Some(NoticesCommand::Clear) => {
                    commands::account::clear_notices(&client, format).await
                }
            },
        },

        Command::Github { command } => match command {
            GithubCommand::Status => commands::github::status(&client, format).await,
        },

        Command::Sessions { command } => match command {
            None => commands::read::auth_sessions(&client, format).await,
            Some(SessionCommand::Revoke { session_id }) => {
                commands::login::revoke_session(&client, &session_id).await
            }
        },

        Command::Activity { project, limit } => {
            commands::read::activity(&client, &project, limit, format).await
        }

        Command::Metrics {
            project,
            service,
            minutes,
        } => commands::read::metrics(&client, &project, &service, minutes, format).await,

        Command::Consumption {
            project,
            service,
            range,
        } => commands::read::consumption(&client, &project, &service, &range, format).await,

        Command::AgentActivity {
            project,
            service,
            range,
            outcome,
        } => {
            commands::read::agent_activity(
                &client,
                &project,
                &service,
                &range,
                outcome.as_deref(),
                format,
            )
            .await
        }

        Command::Data { command } => match command {
            DataCommand::Tables { project, service } => {
                commands::data::tables(&client, &project, &service, format).await
            }
            DataCommand::Query {
                project,
                service,
                sql,
                limit,
            } => commands::data::query(&client, &project, &service, &sql, limit, format).await,
            DataCommand::Run {
                project,
                service,
                sql,
                preview,
                confirm,
            } => {
                commands::data::run(
                    &client,
                    &project,
                    &service,
                    &sql,
                    preview,
                    confirm.as_deref(),
                    format,
                )
                .await
            }
        },

        Command::Shared { command } => match command {
            SharedCommand::List { project } => {
                commands::shared::list(&client, &project, format).await
            }
            SharedCommand::Set {
                project,
                key,
                value,
                secret,
                env_only,
                protected,
            } => {
                commands::shared::set(
                    &client.with_release(protected.confirm.as_deref(), false),
                    commands::shared::SetRequest {
                        project: &project,
                        key: &key,
                        value: &value,
                        secret,
                        environment_only: env_only,
                    },
                    format,
                )
                .await
            }
            SharedCommand::Unset {
                project,
                key,
                env_only,
                protected,
            } => {
                commands::shared::unset(
                    &client.with_release(protected.confirm.as_deref(), false),
                    &project,
                    &key,
                    env_only,
                    format,
                )
                .await
            }
        },
        Command::Variables { command } => match command {
            VariableCommand::List {
                project,
                service,
                reveal,
            } => commands::read::variables(&client, &project, &service, reveal, format).await,
            VariableCommand::Set {
                project,
                service,
                key,
                value,
                secret,
                sealed,
                protected,
            } => {
                commands::write::set_variable(
                    &client.with_release(protected.confirm.as_deref(), false),
                    &project,
                    &service,
                    &key,
                    &value,
                    secret,
                    sealed,
                )
                .await
            }
            VariableCommand::Seal {
                project,
                service,
                key,
                confirm,
                protected,
            } => {
                commands::write::seal_variable(
                    &client.with_release(protected.confirm_env.as_deref(), false),
                    &project,
                    &service,
                    &key,
                    confirm.as_deref(),
                )
                .await
            }
            VariableCommand::Unset {
                project,
                service,
                key,
                protected,
            } => {
                commands::write::unset_variable(
                    &client.with_release(protected.confirm.as_deref(), false),
                    &project,
                    &service,
                    &key,
                )
                .await
            }
            VariableCommand::Audit { project } => {
                commands::insights::audit_variables(&client, &project, format).await
            }
            VariableCommand::Import {
                project,
                service,
                file,
                secret,
                protected,
            } => {
                commands::write::import_variables(
                    &client.with_release(protected.confirm.as_deref(), false),
                    &project,
                    &service,
                    &file,
                    secret,
                )
                .await
            }
        },

        Command::Access { command } => match command {
            AccessCommand::Status { project, service } => {
                commands::read::repository_access(&client, &project, &service, format).await
            }
            AccessCommand::Request {
                project,
                service,
                email,
            } => {
                commands::write::request_repository_access(
                    &client,
                    &project,
                    &service,
                    email.as_deref(),
                    format,
                )
                .await
            }
        },

        Command::Backups { command } => match command {
            BackupCommand::List { project, service } => {
                commands::backups::listing::list(&client, &project, &service, format).await
            }
            BackupCommand::Show { backup_id } => {
                commands::backups::listing::show(&client, &backup_id, format).await
            }
            BackupCommand::New { project, service } => {
                commands::write::take_backup(&client, &project, &service).await
            }
            BackupCommand::Schedule {
                project,
                service,
                schedules,
            } => commands::write::schedule_backups(&client, &project, &service, &schedules).await,
            BackupCommand::Restore(arguments) => {
                let options = commands::backups::restore::RestoreOptions {
                    backup_id: &arguments.backup_id,
                    confirmation: arguments.confirm.as_deref(),
                    new_environment: arguments.new_environment.as_deref(),
                };
                commands::backups::restore::restore(
                    &client.with_release(arguments.protected.confirm_env.as_deref(), false),
                    options,
                    format,
                )
                .await
            }
            BackupCommand::Restores { project, service } => {
                commands::backups::listing::restores(&client, &project, &service, format).await
            }
            BackupCommand::Rollback {
                restore_id,
                confirm,
                protected,
            } => {
                commands::backups::restore::rollback(
                    &client.with_release(protected.confirm_env.as_deref(), false),
                    &restore_id,
                    confirm.as_deref(),
                    format,
                )
                .await
            }
            BackupCommand::Platform => commands::backups::platform::platform(&client, format).await,
            BackupCommand::Keep { backup_id } => {
                commands::write::lock_backup(&client, &backup_id, true).await
            }
            BackupCommand::Unkeep { backup_id } => {
                commands::write::lock_backup(&client, &backup_id, false).await
            }
            BackupCommand::Remove { backup_id } => {
                commands::write::delete_backup(&client, &backup_id).await
            }
            BackupCommand::Download {
                backup_id,
                file,
                force,
            } => {
                commands::backups::download(&client, &backup_id, file.as_deref(), force, format)
                    .await
            }
            BackupCommand::Export { project } => {
                commands::backups::export(&client, &project, false, format).await
            }
            BackupCommand::Prepare { project } => {
                commands::backups::export(&client, &project, true, format).await
            }
        },

        Command::Database { command } => match command {
            DatabaseCommand::Updates {
                project,
                service,
                check,
            } => commands::database::updates(&client, &project, &service, check, format).await,
            DatabaseCommand::Upgrade(arguments) => {
                let request = commands::database::UpgradeRequest {
                    project: &arguments.project,
                    service: &arguments.service,
                    wanted: commands::database::Wanted::from_flags(
                        arguments.minor,
                        arguments.major,
                        arguments.to,
                    ),
                    detach: arguments.detach,
                };
                commands::database::upgrade(
                    &client.with_release(arguments.protected.confirm.as_deref(), false),
                    request,
                    format,
                )
                .await
            }
            DatabaseCommand::Pooler {
                project,
                service,
                detach,
                protected,
            } => {
                commands::database::pooler(
                    &client.with_release(protected.confirm.as_deref(), false),
                    &project,
                    &service,
                    detach,
                    format,
                )
                .await
            }
            DatabaseCommand::Show { upgrade_id } => {
                commands::database::show(&client, &upgrade_id, format).await
            }
            DatabaseCommand::Rollback {
                upgrade_id,
                protected,
            } => {
                commands::database::rollback(
                    &client.with_release(protected.confirm.as_deref(), false),
                    &upgrade_id,
                    format,
                )
                .await
            }
        },

        Command::Domains { command } => match command {
            DomainCommand::List { project, service } => {
                commands::read::domains(&client, &project, &service, format).await
            }
            DomainCommand::Add(DomainAddArgs {
                project,
                service,
                host,
                auto,
            }) => {
                commands::write::add_domain(
                    &client,
                    &project,
                    &service,
                    host.as_deref(),
                    auto,
                    format,
                )
                .await
            }
            DomainCommand::Verify { domain_id } => {
                commands::read::verify_domain(&client, &domain_id, format).await
            }
            DomainCommand::Automate { domain_id, replace } => {
                commands::domain_automation::automate(&client, &domain_id, replace, format).await
            }
            DomainCommand::Remove { domain_id } => {
                commands::write::remove_domain(&client, &domain_id, format).await
            }
        },

        Command::Dns { command } => match command {
            DnsCommand::Providers => commands::dns::providers(&client, format).await,
            DnsCommand::Detect { host } => commands::dns::detect(&client, &host, format).await,
            DnsCommand::Connections => commands::dns::connections(&client, format).await,
            DnsCommand::Connect(DnsConnectArgs {
                provider,
                token_stdin,
            }) => commands::dns::connect(&client, &provider, token_stdin, format).await,
            DnsCommand::Disconnect { connection_id } => {
                commands::dns::disconnect(&client, &connection_id, format).await
            }
        },

        Command::Connect {
            project,
            service,
            provider,
        } => commands::write::connect(&client, &project, &service, &provider).await,

        Command::Disconnect {
            project,
            service,
            provider,
        } => commands::manage::disconnect(&client, &project, &service, &provider).await,

        Command::Connectable { project, service } => {
            commands::write::candidates(&client, &project, &service, format).await
        }

        Command::Volumes { command } => match command {
            VolumeCommand::List { project, service } => {
                commands::read::volumes(&client, &project, &service, format).await
            }
            VolumeCommand::Add {
                project,
                service,
                mount_path,
            } => commands::write::attach_volume(&client, &project, &service, &mount_path).await,
            VolumeCommand::Resize { volume_id, gb } => {
                commands::write::resize_volume(&client, &volume_id, gb).await
            }
            VolumeCommand::Remove {
                volume_id,
                protected,
            } => {
                commands::manage::detach_volume(
                    &client.with_release(protected.confirm.as_deref(), false),
                    &volume_id,
                )
                .await
            }
        },

        Command::Recipe { command } => match command {
            RecipeCommand::Show {
                project,
                service,
                plain,
            } => commands::read::recipe(&client, &project, &service, plain, format).await,
            RecipeCommand::Edit {
                project,
                service,
                file,
            } => commands::write::edit_recipe(&client, &project, &service, &file).await,
        },

        Command::Config { command } => match command {
            ConfigCommand::Show {
                project,
                service,
                plain,
            } => commands::read::service_config(&client, &project, &service, plain, format).await,
            ConfigCommand::Edit {
                project,
                service,
                file,
            } => commands::write::edit_service_config(&client, &project, &service, &file).await,
        },

        Command::Capabilities { project, service } => {
            commands::read::capabilities(&client, &project, &service, format).await
        }

        Command::Capacity => commands::manage::capacity(&client, format).await,

        Command::Settings(SettingsArgs {
            project,
            service,
            repo,
            branch,
            memory,
            replicas,
            spread_replicas,
            root,
            start_command,
            deploy_tags,
            pre_deploy,
            health_path,
            health_probe,
            health_timeout_seconds,
            health_interval_seconds,
            health_grace_seconds,
            health_expected_status,
            restart_policy,
            restart_max_retries,
            sleep,
            sleep_after_minutes,
            auto_deploy,
            image_auto_update,
            cache_enabled,
            cache_ttl_seconds,
            awake,
            awake_tz,
            awake_prewarm,
            auto_rollback,
            analytics,
            autoscale,
            target_cpu,
            target_rpm,
            cooldown,
            confirm,
        }) => {
            let autoscale = autoscale
                .map(|range| {
                    commands::replicas::autoscale_body(&range, target_cpu, target_rpm, cooldown)
                })
                .transpose()
                .map_err(anyhow::Error::msg)?;
            commands::manage::set_settings(
                &client,
                &project,
                &service,
                api::models::SettingsPatch {
                    repo_full_name: repo,
                    branch,
                    memory_mb: memory,
                    replicas,
                    spread_replicas,
                    root_directory: root,
                    start_command,
                    pre_deploy_command: pre_deploy,
                    deploy_tag_pattern: deploy_tags,
                    health_path,
                    health_probe,
                    health_timeout_seconds,
                    health_interval_seconds,
                    health_grace_seconds,
                    health_expected_status,
                    restart_policy,
                    restart_max_retries,
                    sleep_enabled: sleep,
                    sleep_after_minutes,
                    auto_deploy,
                    image_auto_update,
                    cache_enabled,
                    cache_ttl_seconds,
                    awake_schedule: awake,
                    awake_timezone: awake_tz,
                    awake_prewarm,
                    auto_rollback,
                    analytics,
                    autoscale,
                    confirm,
                },
            )
            .await
        }

        Command::Expose {
            project,
            service,
            off,
        } => commands::manage::expose(&client, &project, &service, !off).await,

        Command::Deployments {
            active,
            failed,
            limit,
        } => commands::visibility::deployments(&client, active, failed, limit, format).await,

        Command::StatusPage(StatusPageArgs {
            command: Some(ProjectStatusCommand::Incident { command }),
            ..
        }) => project_incident(&client, command, format).await,

        Command::StatusPage(StatusPageArgs {
            command: Some(ProjectStatusCommand::Maintenance { command }),
            ..
        }) => project_maintenance(&client, command, format).await,

        Command::StatusPage(StatusPageArgs {
            project,
            switch,
            title,
            services,
            rotate,
            timezone,
            command: None,
        }) => {
            commands::visibility::status_page(
                &client,
                commands::visibility::StatusPageRequest {
                    project: project.as_deref().unwrap_or_default(),
                    switch: switch.as_deref().map(|word| word == "on"),
                    title,
                    services: services.as_deref().map(commands::visibility::services_of),
                    rotate,
                    timezone,
                },
                format,
            )
            .await
        }

        Command::Costs(CostsArgs { project, workspace }) => {
            commands::costs::costs(&client, project.as_deref(), workspace.as_deref(), format).await
        }

        Command::Plans(args) => commands::plans::run(&client, args, format).await,

        Command::Billing(args) => commands::invoicing::run(&client, args, format).await,
        Command::LegalNotices(args) => commands::legal_notices::run(&client, args, format).await,

        Command::Budget(BudgetArgs {
            project,
            amount,
            action,
        }) => {
            commands::costs::budget(
                &client,
                commands::costs::BudgetRequest {
                    project: &project,
                    amount,
                    action,
                },
                format,
            )
            .await
        }

        Command::Savings(SavingsArgs {
            project,
            verb,
            id,
            workspace,
            action,
            confirm,
        }) => {
            commands::costs::savings(
                &client,
                commands::costs::SavingsRequest {
                    project: project.as_deref(),
                    workspace: workspace.as_deref(),
                    verb: verb.as_deref(),
                    id: id.as_deref(),
                    action: action.as_deref(),
                    confirm: confirm.as_deref(),
                },
                format,
            )
            .await
        }

        Command::Digest { command } => match command {
            DigestCommand::Preview { workspace } => {
                commands::costs::digest_preview(&client, workspace.as_deref(), format).await
            }
            DigestCommand::Send { workspace } => {
                commands::costs::digest_send(&client, workspace.as_deref(), format).await
            }
            DigestCommand::On { workspace } => {
                commands::costs::digest_switch(&client, workspace.as_deref(), true, format).await
            }
            DigestCommand::Off { workspace } => {
                commands::costs::digest_switch(&client, workspace.as_deref(), false, format).await
            }
        },

        Command::PlatformStatus { command } => match command {
            None => commands::status::platform(&client, format).await,
            Some(StatusTimelineCommand::Incident { command }) => {
                platform_incident(&client, command, format).await
            }
            Some(StatusTimelineCommand::Maintenance { command }) => {
                platform_maintenance(&client, command, format).await
            }
        },

        Command::Previews { project, switch } => {
            commands::previews::run(
                &client,
                &project,
                switch.as_deref().map(|word| word == "on"),
                format,
            )
            .await
        }

        Command::Pull { project, service } => {
            commands::console::pull(&client, &project, &service, format).await
        }

        Command::Tasks { command } => match command {
            TasksCommand::List { project, service } => {
                commands::tasks::list(&client, &project, &service, format).await
            }
            TasksCommand::Add {
                project,
                service,
                name,
                schedule,
                command,
                paused,
            } => {
                commands::tasks::add(
                    &client,
                    commands::tasks::AddRequest {
                        project: &project,
                        service: &service,
                        name: &name,
                        schedule: &schedule,
                        command: &command,
                        paused,
                    },
                    format,
                )
                .await
            }
            TasksCommand::Edit {
                project,
                service,
                task,
                name,
                schedule,
                command,
                pause,
                resume,
            } => {
                commands::tasks::edit(
                    &client,
                    commands::tasks::EditRequest {
                        project: &project,
                        service: &service,
                        task: &task,
                        name: name.as_deref(),
                        schedule: schedule.as_deref(),
                        command: &command,
                        enabled: if pause {
                            Some(false)
                        } else if resume {
                            Some(true)
                        } else {
                            None
                        },
                    },
                    format,
                )
                .await
            }
            TasksCommand::Rm {
                project,
                service,
                task,
            } => commands::tasks::remove(&client, &project, &service, &task, format).await,
            TasksCommand::Run {
                project,
                service,
                task,
                no_wait,
            } => commands::tasks::run(&client, &project, &service, &task, !no_wait, format).await,
            TasksCommand::Runs {
                project,
                service,
                task,
            } => commands::tasks::runs(&client, &project, &service, &task, format).await,
        },

        Command::Files { command } => match command {
            FilesCommand::Ls {
                project,
                service,
                path,
            } => commands::files::list(&client, &project, &service, path.as_deref(), format).await,
            FilesCommand::Cat {
                project,
                service,
                path,
            } => commands::files::cat(&client, &project, &service, &path, format).await,
            FilesCommand::Get {
                project,
                service,
                path,
                output,
            } => {
                commands::files::get(
                    &client,
                    &project,
                    &service,
                    &path,
                    output.as_deref(),
                    format,
                )
                .await
            }
        },

        Command::Exec {
            project,
            service,
            command,
        } => commands::console::exec(&client, &project, &service, &command, format).await,

        Command::Run {
            project,
            service,
            print,
            command,
        } => {
            commands::local::run(
                &client,
                commands::local::LocalTarget {
                    project: &project,
                    service: &service,
                },
                &command,
                print,
                format,
            )
            .await
        }

        Command::Shell { project, service } => {
            commands::local::shell(
                &client,
                commands::local::LocalTarget {
                    project: &project,
                    service: &service,
                },
                format,
            )
            .await
        }

        Command::Maintenance {
            project,
            service,
            off,
            message,
        } => {
            commands::edge::maintenance(
                &client,
                &project,
                &service,
                !off,
                message.as_deref(),
                format,
            )
            .await
        }

        Command::Protect {
            project,
            service,
            user,
            password,
        } => {
            commands::edge::protect(
                &client,
                &project,
                &service,
                &user,
                password.as_deref(),
                format,
            )
            .await
        }

        Command::Unprotect { project, service } => {
            commands::edge::unprotect(&client, &project, &service, format).await
        }

        Command::Requests(RequestsArgs {
            project,
            service,
            status,
            method,
            path,
            follow,
            limit,
        }) => {
            commands::requests::run(
                &client,
                &project,
                &service,
                commands::requests::RequestQuery {
                    status: status.as_deref(),
                    method: method.as_deref(),
                    path: path.as_deref(),
                    follow,
                    limit,
                },
                format,
            )
            .await
        }

        Command::Allow(AllowArgs {
            project,
            service,
            entries,
            add,
            clear,
            list,
        }) => {
            commands::edge::allow(
                &client,
                &project,
                &service,
                commands::edge::AllowRequest {
                    entries: &entries,
                    add,
                    clear,
                    list,
                },
                format,
            )
            .await
        }

        Command::Ratelimit {
            project,
            service,
            rate,
        } => commands::edge::rate_limit(&client, &project, &service, &rate, format).await,

        Command::Encrypt {
            project,
            service,
            off,
        } => commands::manage::encryption(&client, &project, &service, !off).await,

        Command::Delete {
            project,
            service,
            confirm,
        } => {
            commands::manage::delete(&client, &project, &service, confirm.as_deref(), format).await
        }

        Command::Workspace { command } => match command {
            WorkspaceCommand::List => commands::workspace::list(&client, format).await,
            WorkspaceCommand::SecondFactor { switch, workspace } => {
                commands::workspace::require_second_factor(
                    &client,
                    workspace.as_deref(),
                    switch == "on",
                    format,
                )
                .await
            }
            WorkspaceCommand::Closure { workspace } => {
                commands::workspace::closure(&client, workspace.as_deref(), format).await
            }
            WorkspaceCommand::Close { workspace, confirm } => {
                commands::workspace::close(&client, &workspace, confirm.as_deref(), format).await
            }
            WorkspaceCommand::Reopen { workspace } => {
                commands::workspace::reopen(&client, &workspace, format).await
            }
            WorkspaceCommand::Members { workspace } => {
                commands::workspace::members(&client, workspace.as_deref(), format).await
            }
            WorkspaceCommand::Billing { workspace } => {
                commands::billing::show(&client, workspace.as_deref(), format).await
            }
            WorkspaceCommand::Credits { workspace } => {
                commands::workspace::credits(&client, workspace.as_deref(), format).await
            }
            WorkspaceCommand::Withdraw { workspace, confirm } => {
                commands::workspace::withdraw(
                    &client,
                    workspace.as_deref(),
                    confirm.as_deref(),
                    format,
                )
                .await
            }
            WorkspaceCommand::Invite {
                email,
                workspace,
                admin,
            } => {
                commands::workspace::invite(&client, workspace.as_deref(), &email, admin, format)
                    .await
            }
            WorkspaceCommand::Revoke {
                invitation_id,
                workspace,
            } => {
                commands::workspace::revoke(&client, workspace.as_deref(), &invitation_id, format)
                    .await
            }
            WorkspaceCommand::Remove { user_id, workspace } => {
                commands::workspace::remove(&client, workspace.as_deref(), &user_id, format).await
            }
        },

        Command::Forum(args) => match args.command {
            None => {
                commands::forum::list(
                    &client,
                    &api::client::ForumQuery {
                        category: args.category.as_deref(),
                        sort: args.sort.as_deref(),
                        search: args.search.as_deref(),
                        page: args.page,
                    },
                    format,
                )
                .await
            }
            Some(ForumCommand::Show { thread }) => {
                commands::forum::show(&client, &thread, format).await
            }
            Some(ForumCommand::Post(post)) => {
                commands::forum::post(
                    &client,
                    commands::forum::ForumDraft {
                        category: &post.category,
                        title: &post.title,
                        body: post.body.as_deref(),
                        file: post.file.as_deref(),
                    },
                    format,
                )
                .await
            }
            Some(ForumCommand::Reply(reply)) => {
                commands::forum::reply(
                    &client,
                    &reply.thread,
                    reply.body.as_deref(),
                    reply.file.as_deref(),
                    format,
                )
                .await
            }
            Some(ForumCommand::Vote { post }) => {
                commands::forum::vote(&client, &post, format).await
            }
            Some(ForumCommand::Solve {
                thread,
                reply,
                clear,
            }) => commands::forum::solve(&client, &thread, reply.as_deref(), clear, format).await,
            Some(ForumCommand::Moderate(moderation)) => {
                commands::forum::moderate(
                    &client,
                    &moderation.thread,
                    &commands::forum::ForumModeration {
                        pinned: either(moderation.pin, moderation.unpin),
                        locked: either(moderation.lock, moderation.unlock),
                        hidden: either(moderation.hide, moderation.unhide),
                    },
                    format,
                )
                .await
            }
        },

        Command::Chat(args) => chat(&client, args, format).await,

        Command::Board(args) => board(&client, args, format).await,

        Command::Email(args) => commands::email::run(&client, args, format).await,

        Command::Monitors { command } => match command {
            MonitorCommand::List { project } => {
                commands::monitors::list(&client, &project, format).await
            }
            MonitorCommand::Show { project, monitor } => {
                commands::monitors::show(&client, &project, &monitor, format).await
            }
            MonitorCommand::Add(args) => {
                commands::monitors::add(
                    &client,
                    commands::monitors::MonitorDraft {
                        project: &args.project,
                        service: args.service.as_deref(),
                        url: args.url.as_deref(),
                        path: args.path.as_deref(),
                        internal: args.internal,
                        every: args.every,
                        timeout: args.timeout,
                        expect: args.expect.as_deref(),
                        keyword: args.keyword.as_deref(),
                        failures: args.failures,
                        wake: args.wake,
                        name: args.name.as_deref(),
                        heartbeat: args.heartbeat,
                        cron: args.cron.as_deref(),
                        zone: args.zone.as_deref(),
                        grace: args.grace,
                        task: args.task.as_deref(),
                    },
                    format,
                )
                .await
            }
            MonitorCommand::Edit(args) => {
                commands::monitors::edit(
                    &client,
                    &args.project,
                    &args.monitor,
                    commands::monitors::MonitorChange {
                        name: args.name.as_deref(),
                        path: args.path.as_deref(),
                        url: args.url.as_deref(),
                        via: if args.internal {
                            Some("internal")
                        } else if args.public {
                            Some("public")
                        } else {
                            None
                        },
                        every: args.every,
                        timeout: args.timeout,
                        expect: args.expect.as_deref(),
                        keyword: if args.no_keyword {
                            Some(None)
                        } else {
                            args.keyword.as_deref().map(Some)
                        },
                        failures: args.failures,
                        wake: if args.wake {
                            Some(true)
                        } else if args.no_wake {
                            Some(false)
                        } else {
                            None
                        },
                        cron: args.cron.as_deref(),
                        zone: args.zone.as_deref(),
                        grace: args.grace,
                    },
                    format,
                )
                .await
            }
            MonitorCommand::Rotate {
                project,
                monitor,
                confirm,
            } => {
                commands::monitors::rotate(&client, &project, &monitor, confirm.as_deref(), format)
                    .await
            }
            MonitorCommand::Rm {
                project,
                monitor,
                confirm,
            } => {
                commands::monitors::remove(&client, &project, &monitor, confirm.as_deref(), format)
                    .await
            }
            MonitorCommand::Pause { project, monitor } => {
                commands::monitors::switch(&client, &project, &monitor, false, format).await
            }
            MonitorCommand::Resume { project, monitor } => {
                commands::monitors::switch(&client, &project, &monitor, true, format).await
            }
        },

        Command::Alerts { command } => match command {
            AlertCommand::List { project } => {
                commands::alerts::list(&client, &project, format).await
            }
            AlertCommand::Add(args) => {
                let kind = match (&args.logs, args.error_rate, args.latency) {
                    (Some(pattern), _, _) => commands::alerts::AlertKind::Logs(pattern),
                    (None, Some(percent), _) => commands::alerts::AlertKind::ErrorRate(percent),
                    (None, None, Some(millis)) => commands::alerts::AlertKind::Latency(millis),
                    (None, None, None) => {
                        return Err(exit::Refused::invalid(
                            "di qué vigilar, con --logs, --error-rate o --latency",
                        )
                        .into())
                    }
                };
                commands::alerts::add(
                    &client,
                    commands::alerts::AlertDraft {
                        project: &args.project,
                        service: &args.service,
                        kind,
                        regex: args.regex,
                        count: args.count,
                        minutes: args.minutes,
                        min_requests: args.min_requests,
                        cooldown: args.cooldown,
                        name: args.name.as_deref(),
                    },
                    format,
                )
                .await
            }
            AlertCommand::Edit(args) => {
                commands::alerts::edit(
                    &client,
                    &args.project,
                    &args.alert,
                    commands::alerts::AlertChange {
                        name: args.name.as_deref(),
                        pattern: args.pattern.as_deref(),
                        pattern_kind: if args.regex {
                            Some("regex")
                        } else if args.substring {
                            Some("substring")
                        } else {
                            None
                        },
                        threshold: args.threshold,
                        minutes: args.minutes,
                        min_requests: args.min_requests,
                        cooldown: args.cooldown,
                    },
                    format,
                )
                .await
            }
            AlertCommand::Rm {
                project,
                alert,
                confirm,
            } => {
                commands::alerts::remove(&client, &project, &alert, confirm.as_deref(), format)
                    .await
            }
            AlertCommand::Pause { project, alert } => {
                commands::alerts::switch(&client, &project, &alert, false, format).await
            }
            AlertCommand::Resume { project, alert } => {
                commands::alerts::switch(&client, &project, &alert, true, format).await
            }
        },
        Command::Rules(RulesArgs {
            project,
            service,
            trial,
            method,
            origin,
        }) => {
            let trial = trial.as_deref().map(|url| commands::rules::Trial {
                url,
                method: method.as_deref(),
                origin: origin.as_deref(),
            });
            commands::rules::show(&client, &project, &service, trial, format).await
        }

        Command::Redirects { command } => match command {
            RedirectCommand::List { project, service } => {
                let change = commands::rules::RedirectChange::List;
                commands::rules::redirects(&client, &project, &service, change, format).await
            }
            RedirectCommand::Add {
                project,
                service,
                from,
                to,
                status,
            } => {
                let change = commands::rules::RedirectChange::Add {
                    from: &from,
                    to: &to,
                    status,
                };
                commands::rules::redirects(&client, &project, &service, change, format).await
            }
            RedirectCommand::Rm {
                project,
                service,
                from,
            } => {
                let change = commands::rules::RedirectChange::Remove { from: &from };
                commands::rules::redirects(&client, &project, &service, change, format).await
            }
        },

        Command::Headers { command } => match command {
            HeaderCommand::List { project, service } => {
                let change = commands::rules::HeaderChange::List;
                commands::rules::headers(&client, &project, &service, change, format).await
            }
            HeaderCommand::Set {
                project,
                service,
                name,
                value,
                replaces,
            } => {
                let change = commands::rules::HeaderChange::Set {
                    name: &name,
                    value: &value,
                    replaces,
                };
                commands::rules::headers(&client, &project, &service, change, format).await
            }
            HeaderCommand::Rm {
                project,
                service,
                name,
            } => {
                let change = commands::rules::HeaderChange::Remove { name: &name };
                commands::rules::headers(&client, &project, &service, change, format).await
            }
            HeaderCommand::Security { project, service } => {
                let change = commands::rules::HeaderChange::Security;
                commands::rules::headers(&client, &project, &service, change, format).await
            }
        },

        Command::Cors(CorsArgs {
            project,
            service,
            origins,
            methods,
            headers,
            expose,
            credentials,
            max_age,
            off,
        }) => {
            let request = commands::rules::CorsRequest {
                origins: &origins,
                methods: &methods,
                headers: &headers,
                expose: &expose,
                credentials,
                max_age,
                off,
            };
            commands::rules::cors(&client, &project, &service, request, format).await
        }

        Command::Routes { command } => match command {
            RouteCommand::List { project, service } => {
                let change = commands::rules::RouteChange::List;
                commands::rules::routes(&client, &project, &service, change, format).await
            }
            RouteCommand::Add {
                project,
                service,
                prefix,
                target,
                strip,
            } => {
                let change = commands::rules::RouteChange::Add {
                    prefix: &prefix,
                    target: &target,
                    strip,
                };
                commands::rules::routes(&client, &project, &service, change, format).await
            }
            RouteCommand::Rm {
                project,
                service,
                prefix,
            } => {
                let change = commands::rules::RouteChange::Remove { prefix: &prefix };
                commands::rules::routes(&client, &project, &service, change, format).await
            }
        },

        Command::ErrorPage(ErrorPageArgs {
            project,
            service,
            page,
            file,
            default,
            off,
        }) => {
            let request = commands::rules::ErrorPageRequest {
                page: &page,
                file: file.as_deref(),
                default,
                off,
            };
            commands::rules::error_page(&client, &project, &service, request, format).await
        }

        Command::Freeze { command } => match command {
            FreezeCommand::Status { project } => {
                commands::release::status(&client, &project, format).await
            }
            FreezeCommand::Now(arguments) => {
                commands::release::freeze(
                    &client,
                    commands::release::FreezeRequest {
                        project: &arguments.project,
                        reason: &arguments.reason,
                        until: arguments.until.as_deref(),
                        window: None,
                        timezone: arguments.timezone.as_deref(),
                        env_only: arguments.env_only,
                    },
                    format,
                )
                .await
            }
            FreezeCommand::Window(arguments) => {
                commands::release::freeze(
                    &client,
                    commands::release::FreezeRequest {
                        project: &arguments.project,
                        reason: &arguments.reason,
                        until: arguments.until.as_deref(),
                        window: Some(&arguments.window),
                        timezone: arguments.timezone.as_deref(),
                        env_only: arguments.env_only,
                    },
                    format,
                )
                .await
            }
            FreezeCommand::Lift { project, freeze } => {
                commands::release::lift(&client, &project, &freeze, format).await
            }
        },

        Command::Schedule { command } => match command {
            ScheduleCommand::List { project, service } => {
                commands::release::actions(&client, &project, &service, format).await
            }
            ScheduleCommand::Add(arguments) => {
                commands::release::schedule(
                    &client,
                    commands::release::ActionRequest {
                        project: &arguments.project,
                        service: &arguments.service,
                        action: &arguments.action,
                        at: arguments.at.as_deref(),
                        cron: arguments.cron.as_deref(),
                        timezone: arguments.timezone.as_deref(),
                        confirm: arguments.protected.confirm.as_deref(),
                    },
                    format,
                )
                .await
            }
            ScheduleCommand::Rm {
                project,
                service,
                action,
            } => commands::release::unschedule(&client, &project, &service, &action, format).await,
        },

        Command::Ask(arguments) => {
            if arguments.list {
                commands::assistant::list(&client, format).await
            } else {
                commands::assistant::ask(
                    &client,
                    commands::assistant::AskRequest {
                        question: arguments.question.as_deref(),
                        project: arguments.project.as_deref(),
                        service: arguments.service.as_deref(),
                        conversation: arguments.conversation.as_deref(),
                    },
                    format,
                )
                .await
            }
        }
        Command::Search(arguments) => {
            commands::assistant::search(
                &client,
                &arguments.query,
                &arguments.kind,
                arguments.limit,
                format,
            )
            .await
        }
    }
}

fn connect_publicly(cli: &Cli) -> Result<ApiClient> {
    match &cli.url {
        Some(url) => ApiClient::new(url, cli.token.clone()),
        None => connect(cli),
    }
}

fn drain_draft<'a>(
    target: &'a DrainTargetArgs,
    headers: &'a [(String, String)],
    kind: Option<&'a str>,
    include_build: Option<bool>,
    enabled: Option<bool>,
) -> api::client::DrainDraft<'a> {
    api::client::DrainDraft {
        kind,
        name: target.name.as_deref(),
        url: target.endpoint.as_deref(),
        secret: target.secret.as_deref(),
        host: target.host.as_deref(),
        dataset: target.dataset.as_deref(),
        site: target.site.as_deref(),
        tenant: target.tenant.as_deref(),
        username: target.user.as_deref(),
        format: target.body_format.as_deref(),
        headers,
        services: target.services.as_deref(),
        environments: target.environments.as_deref(),
        include_build,
        enabled,
    }
}

fn incident_draft(fields: IncidentFields) -> commands::status::IncidentDraft {
    commands::status::IncidentDraft {
        title: fields.title,
        impact: fields.impact,
        services: fields
            .services
            .as_deref()
            .map(commands::visibility::services_of),
        state: fields.state,
        message: fields.message,
    }
}

fn update_body(fields: &UpdateFields) -> serde_json::Value {
    commands::status::update_body(
        fields.state.as_deref(),
        &fields.message,
        fields.impact.as_deref(),
    )
}

fn maintenance_draft(fields: MaintenanceFields) -> commands::status::MaintenanceDraft {
    commands::status::MaintenanceDraft {
        title: fields.title,
        starts: fields.starts,
        ends: fields.ends,
        services: fields
            .services
            .as_deref()
            .map(commands::visibility::services_of),
        message: fields.message,
    }
}

async fn chat(client: &ApiClient, args: ChatArgs, format: Format) -> Result<()> {
    use commands::chat;
    let project = args.project.as_deref();
    match args.command {
        None if project.is_some() => chat::channels(client, project, format).await,
        None | Some(ChatCommand::Inbox) => chat::inbox(client, format).await,
        Some(ChatCommand::Channels) => chat::channels(client, project, format).await,
        Some(ChatCommand::Read(read)) => {
            chat::read(
                client,
                &chat::ReadRequest {
                    project,
                    channel: read.channel.as_deref(),
                    before: read.before.as_deref(),
                    limit: read.limit,
                    thread: read.thread.as_deref(),
                    mark_read: read.mark_read,
                },
                format,
            )
            .await
        }
        Some(ChatCommand::Send(send)) => {
            chat::send(
                client,
                &chat::Outgoing {
                    project,
                    channel: send.channel.as_deref(),
                    thread: send.thread.as_deref(),
                    words: &send.text,
                },
                format,
            )
            .await
        }
        Some(ChatCommand::Edit { message, text }) => {
            chat::edit(client, project, &message, &text, format).await
        }
        Some(ChatCommand::Delete { message, confirm }) => {
            chat::delete(client, project, &message, confirm.as_deref(), format).await
        }
        Some(ChatCommand::React { message, emoji }) => {
            chat::react(client, project, &message, &emoji, format).await
        }
        Some(ChatCommand::Pin { message, unpin }) => {
            chat::pin(client, project, &message, unpin, format).await
        }
        Some(ChatCommand::Search { words }) => chat::search(client, project, &words, format).await,
        Some(ChatCommand::ChannelAdd(channel)) => {
            chat::add_channel(
                client,
                project,
                &chat::ChannelDraft {
                    name: &channel.name,
                    topic: channel.topic.as_deref(),
                    announces: channel.announces.as_deref(),
                },
                format,
            )
            .await
        }
        Some(ChatCommand::ChannelEdit(channel)) => {
            chat::edit_channel(
                client,
                project,
                &channel.channel,
                &chat::ChannelChange {
                    name: channel.name.as_deref(),
                    topic: channel.topic.as_deref(),
                    announces: channel.announces.as_deref(),
                    archived: either(channel.archive, channel.restore),
                },
                format,
            )
            .await
        }
    }
}

fn chosen_key(
    given: Option<&str>,
    key_of: fn(&str) -> Result<&'static str>,
) -> Result<Option<&'static str>> {
    given.map(key_of).transpose()
}

async fn board(client: &ApiClient, args: BoardArgs, format: Format) -> Result<()> {
    use commands::board::{self, column_key, priority_key, CardChange, CardDraft};
    use commands::team::{body_from, text_of};
    let project = args.project.as_deref();
    match args.command {
        None => {
            board::list(
                client,
                project,
                &api::client::BoardFilter {
                    assignee: args.assignee.as_deref(),
                    label: args.label.as_deref(),
                    service: args.service.as_deref(),
                    search: args.search.as_deref(),
                },
                format,
            )
            .await
        }
        Some(BoardCommand::Show { card }) => board::show(client, project, &card, format).await,
        Some(BoardCommand::Add(add)) => {
            let body = body_from(add.body.as_deref())?;
            board::add(
                client,
                project,
                &CardDraft {
                    title: text_of(&add.title)?,
                    body: body.as_deref(),
                    column: chosen_key(add.column.as_deref(), column_key)?,
                    priority: chosen_key(add.priority.as_deref(), priority_key)?,
                    assignee: add.assignee.as_deref(),
                    service: add.service.as_deref(),
                    labels: add.labels.as_deref(),
                    due: add.due.as_deref(),
                    message: add.from_message.as_deref(),
                },
                format,
            )
            .await
        }
        Some(BoardCommand::Move {
            card,
            column,
            position,
        }) => {
            let change = CardChange {
                column: Some(column_key(&column)?),
                position,
                ..CardChange::default()
            };
            board::change(client, project, &card, &change, format).await
        }
        Some(BoardCommand::Edit(edit)) => {
            let body = body_from(edit.body.as_deref())?;
            let change = CardChange {
                title: edit.title.as_deref(),
                body: body.as_deref(),
                priority: chosen_key(edit.priority.as_deref(), priority_key)?,
                assignee: edit.assignee.as_deref(),
                service: edit.service.as_deref(),
                labels: edit.labels.as_deref(),
                due: edit.due.as_deref(),
                ..CardChange::default()
            };
            board::change(client, project, &edit.card, &change, format).await
        }
        Some(BoardCommand::Archive { card }) => {
            board::archive(client, project, &card, format).await
        }
        Some(BoardCommand::Restore { card }) => {
            let change = CardChange {
                archived: Some(false),
                ..CardChange::default()
            };
            board::change(client, project, &card, &change, format).await
        }
        Some(BoardCommand::Comment { card, text }) => {
            board::comment(client, project, &card, &text, format).await
        }
        Some(BoardCommand::Archived) => board::archived(client, project, format).await,
    }
}

async fn project_incident(
    client: &ApiClient,
    command: ProjectIncidentCommand,
    format: Format,
) -> Result<()> {
    use commands::status::{self, StatusTarget};
    match command {
        ProjectIncidentCommand::List { project } => {
            status::incidents(client, StatusTarget::Project(&project), format).await
        }
        ProjectIncidentCommand::Open { project, incident } => {
            status::open_incident(
                client,
                StatusTarget::Project(&project),
                incident_draft(incident),
                format,
            )
            .await
        }
        ProjectIncidentCommand::Update {
            project,
            incident,
            update,
        } => {
            status::update_incident(
                client,
                StatusTarget::Project(&project),
                &incident,
                update_body(&update),
                format,
            )
            .await
        }
        ProjectIncidentCommand::Resolve {
            project,
            incident,
            message,
        } => {
            status::resolve_incident(
                client,
                StatusTarget::Project(&project),
                &incident,
                message.as_deref(),
                format,
            )
            .await
        }
        ProjectIncidentCommand::Rm { project, incident } => {
            status::remove_incident(client, StatusTarget::Project(&project), &incident, format)
                .await
        }
    }
}

async fn project_maintenance(
    client: &ApiClient,
    command: ProjectMaintenanceCommand,
    format: Format,
) -> Result<()> {
    use commands::status::{self, StatusTarget};
    match command {
        ProjectMaintenanceCommand::List { project } => {
            status::maintenance(client, StatusTarget::Project(&project), format).await
        }
        ProjectMaintenanceCommand::Add { project, window } => {
            status::schedule_maintenance(
                client,
                StatusTarget::Project(&project),
                maintenance_draft(window),
                format,
            )
            .await
        }
        ProjectMaintenanceCommand::Cancel {
            project,
            maintenance,
        } => {
            status::cancel_maintenance(
                client,
                StatusTarget::Project(&project),
                &maintenance,
                format,
            )
            .await
        }
    }
}

async fn platform_incident(
    client: &ApiClient,
    command: PlatformIncidentCommand,
    format: Format,
) -> Result<()> {
    use commands::status::{self, StatusTarget};
    match command {
        PlatformIncidentCommand::List => {
            status::incidents(client, StatusTarget::Platform, format).await
        }
        PlatformIncidentCommand::Open { incident } => {
            status::open_incident(
                client,
                StatusTarget::Platform,
                incident_draft(incident),
                format,
            )
            .await
        }
        PlatformIncidentCommand::Update { incident, update } => {
            status::update_incident(
                client,
                StatusTarget::Platform,
                &incident,
                update_body(&update),
                format,
            )
            .await
        }
        PlatformIncidentCommand::Resolve { incident, message } => {
            status::resolve_incident(
                client,
                StatusTarget::Platform,
                &incident,
                message.as_deref(),
                format,
            )
            .await
        }
        PlatformIncidentCommand::Rm { incident } => {
            status::remove_incident(client, StatusTarget::Platform, &incident, format).await
        }
    }
}

async fn platform_maintenance(
    client: &ApiClient,
    command: PlatformMaintenanceCommand,
    format: Format,
) -> Result<()> {
    use commands::status::{self, StatusTarget};
    match command {
        PlatformMaintenanceCommand::List => {
            status::maintenance(client, StatusTarget::Platform, format).await
        }
        PlatformMaintenanceCommand::Add { window } => {
            status::schedule_maintenance(
                client,
                StatusTarget::Platform,
                maintenance_draft(window),
                format,
            )
            .await
        }
        PlatformMaintenanceCommand::Cancel { maintenance } => {
            status::cancel_maintenance(client, StatusTarget::Platform, &maintenance, format).await
        }
    }
}

fn connect(cli: &Cli) -> Result<ApiClient> {
    if let (Some(url), Some(token)) = (&cli.url, &cli.token) {
        return ApiClient::new(url, Some(token.clone()));
    }

    let config = Config::load().context("could not read the configuration")?;
    let (name, profile) = config.profile(cli.profile.as_deref())?;
    let url = cli.url.as_deref().unwrap_or(&profile.url);

    if cli.token.is_none() && !config::same_host(url, &profile.url) {
        return Err(exit::Refused::invalid(format!(
            "--url points at {} but the profile \"{name}\" was saved for {}, so pass --token (or FUNDAIA_TOKEN) as well, or log in to that instance as its own profile",
            config::host_of(url),
            config::host_of(&profile.url)
        ))
        .into());
    }

    ApiClient::new(
        url,
        Some(cli.token.clone().unwrap_or_else(|| profile.token.clone())),
    )
}

#[derive(Subcommand)]
enum MonitorCommand {
    /// The monitors of a project, with each one's state, what it checks, its
    /// uptime over 24 hours and 30 days, and its last answer.
    List { project: String },

    /// One monitor, with its last answer, its uptime over 24 hours, 7 and 30
    /// days and the response time of the last day.
    Show { project: String, monitor: String },

    /// Check a service's path, any public http(s) address with --url, or wait
    /// for the pings of a cron job with --heartbeat.
    ///
    /// A heartbeat prints its secret ping address once, with snippets for
    /// crontab, the exit code and GitHub Actions.
    Add(MonitorAddArgs),

    /// Change what a monitor checks or how. Only what you pass changes.
    Edit(MonitorEditArgs),

    /// Give a heartbeat a new ping address and print it once. The old one
    /// answers 404 from then on, so once it has received pings this asks for
    /// the monitor's name with --confirm.
    Rotate {
        project: String,
        monitor: String,

        /// The monitor's own name, typed back.
        #[arg(long)]
        confirm: Option<String>,
    },

    /// Delete a monitor and its history.
    Rm {
        project: String,
        monitor: String,

        /// The monitor's own name, typed back.
        #[arg(long)]
        confirm: Option<String>,
    },

    /// Stop checking, keeping the history.
    Pause { project: String, monitor: String },

    /// Check again, from pending.
    Resume { project: String, monitor: String },
}

#[derive(Args)]
struct MonitorAddArgs {
    project: String,

    /// The service to check. Leave it out and pass --url to check any address.
    service: Option<String>,

    /// Any public http:// or https:// address, instead of a service.
    #[arg(long, conflicts_with = "service")]
    url: Option<String>,

    /// The path to ask the service for, e.g. /health. / by default.
    #[arg(long)]
    path: Option<String>,

    /// Straight to the container through the internal network, instead of its
    /// public address. For a service with no public address.
    #[arg(long)]
    internal: bool,

    /// How often, from 30s to 10m. 60s by default.
    #[arg(long, value_parser = commands::monitors::parse_seconds)]
    every: Option<u32>,

    /// How long to wait for an answer, shorter than --every. 10s by default.
    #[arg(long, value_parser = commands::monitors::parse_seconds)]
    timeout: Option<u32>,

    /// The status codes that count as up, such as 200, 2xx, 200-299 or 200,204.
    /// 2xx,3xx by default.
    #[arg(long)]
    expect: Option<String>,

    /// Text the answer must contain to count as up.
    #[arg(long)]
    keyword: Option<String>,

    /// Failures in a row before it is down and people are told. 3 by default.
    #[arg(long)]
    failures: Option<u32>,

    /// Wake a sleeping service to check it. By default it is skipped.
    #[arg(long)]
    wake: bool,

    /// What to call it. The service and path, or the host, by default.
    #[arg(long)]
    name: Option<String>,

    /// Wait for pings instead of checking, for a cron job, a backup or a
    /// worker. Say when with --every (1m to 30d), --cron or --task.
    #[arg(long, conflicts_with_all = ["service", "url"])]
    heartbeat: bool,

    /// A five-field cron saying when the job runs, read in --zone.
    #[arg(long, conflicts_with = "every")]
    cron: Option<String>,

    /// The IANA zone --cron is read in. Europe/Madrid by default.
    #[arg(long, requires = "cron")]
    zone: Option<String>,

    /// How late a ping may be before it is down, and how long a started run may
    /// take, from 1m to 7d. 10m by default.
    #[arg(long, value_parser = commands::monitors::parse_seconds)]
    grace: Option<u32>,

    /// The id of a scheduled task that pings it after every run; its cron is
    /// the schedule unless --every or --cron says otherwise.
    #[arg(long)]
    task: Option<String>,
}

#[derive(Args)]
struct MonitorEditArgs {
    project: String,

    /// Its name or id, as `monitors list` shows it.
    monitor: String,

    #[arg(long)]
    name: Option<String>,

    #[arg(long)]
    path: Option<String>,

    /// The new address of a URL monitor.
    #[arg(long)]
    url: Option<String>,

    /// Check straight through the internal network from now on.
    #[arg(long, conflicts_with = "public")]
    internal: bool,

    /// Check through the public address from now on.
    #[arg(long)]
    public: bool,

    #[arg(long, value_parser = commands::monitors::parse_seconds)]
    every: Option<u32>,

    #[arg(long, value_parser = commands::monitors::parse_seconds)]
    timeout: Option<u32>,

    #[arg(long)]
    expect: Option<String>,

    #[arg(long, conflicts_with = "no_keyword")]
    keyword: Option<String>,

    /// Stop looking for a keyword.
    #[arg(long)]
    no_keyword: bool,

    #[arg(long)]
    failures: Option<u32>,

    /// Wake a sleeping service to check it.
    #[arg(long, conflicts_with = "no_wake")]
    wake: bool,

    /// Skip a sleeping service again.
    #[arg(long)]
    no_wake: bool,

    /// A heartbeat's new cron, read in --zone (or its current zone).
    #[arg(long, conflicts_with = "every")]
    cron: Option<String>,

    /// A heartbeat's zone for its cron.
    #[arg(long)]
    zone: Option<String>,

    /// A heartbeat's new grace, from 1m to 7d.
    #[arg(long, value_parser = commands::monitors::parse_seconds)]
    grace: Option<u32>,
}

#[derive(Subcommand)]
enum AlertCommand {
    /// The alerts of a project, with each one's service, its rule in words,
    /// whether it is firing and when it last did.
    List { project: String },

    /// Watch a service with --logs, --error-rate or --latency.
    Add(AlertAddArgs),

    /// Change an alert. Changing what it measures calms it, without telling
    /// anyone, so it is judged again from scratch.
    Edit(AlertEditArgs),

    /// Delete an alert. Its past firings stay in the history.
    Rm {
        project: String,
        alert: String,

        /// The alert's own name, typed back.
        #[arg(long)]
        confirm: Option<String>,
    },

    /// Stop watching, keeping the rule.
    Pause { project: String, alert: String },

    /// Watch again.
    Resume { project: String, alert: String },
}

#[derive(Args)]
#[command(group(clap::ArgGroup::new("measure").required(true).args(["logs", "error_rate", "latency"])))]
struct AlertAddArgs {
    project: String,
    service: String,

    /// Fire when this text appears in what the service prints (case does not
    /// matter), --count times within --minutes.
    #[arg(long)]
    logs: Option<String>,

    /// Fire when more than this percentage of the gateway's answers of the last
    /// five minutes are 5xx.
    #[arg(long)]
    error_rate: Option<f64>,

    /// Fire when the p95 of the last five minutes passes this many
    /// milliseconds.
    #[arg(long)]
    latency: Option<u32>,

    /// Read --logs as a regular expression.
    #[arg(long, requires = "logs")]
    regex: bool,

    /// Matching lines that fire it. 5 by default.
    #[arg(long, requires = "logs")]
    count: Option<u32>,

    /// Within how many minutes the lines must appear. 5 by default.
    #[arg(long, requires = "logs")]
    minutes: Option<u32>,

    /// Requests the five minutes must hold before judging. 20 by default.
    #[arg(long)]
    min_requests: Option<u32>,

    /// Minutes before it may fire again once resolved. 30 by default.
    #[arg(long)]
    cooldown: Option<u32>,

    #[arg(long)]
    name: Option<String>,
}

#[derive(Args)]
struct AlertEditArgs {
    project: String,

    /// Its name or id, as `alerts list` shows it.
    alert: String,

    #[arg(long)]
    name: Option<String>,

    /// What a log alert looks for.
    #[arg(long)]
    pattern: Option<String>,

    /// Read the pattern as a regular expression.
    #[arg(long, conflicts_with = "substring")]
    regex: bool,

    /// Read the pattern as plain text.
    #[arg(long)]
    substring: bool,

    /// Lines, percentage or milliseconds, by the alert's kind.
    #[arg(long)]
    threshold: Option<f64>,

    /// The window of a log alert.
    #[arg(long)]
    minutes: Option<u32>,

    #[arg(long)]
    min_requests: Option<u32>,

    #[arg(long)]
    cooldown: Option<u32>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_should_ask_the_registry_before_a_command_that_talks_to_an_instance() {
        assert!(asks_the_registry(&Command::Status));
    }

    #[test]
    fn it_should_not_ask_the_registry_to_write_a_completion_script() {
        assert!(!asks_the_registry(&Command::Completions {
            shell: clap_complete::Shell::Bash,
        }));
    }

    #[test]
    fn it_should_not_ask_the_registry_to_describe_itself() {
        assert!(!asks_the_registry(&Command::Schema));
    }

    #[test]
    fn it_should_leave_the_daily_update_out_of_an_upgrade_that_only_checks() {
        let cli = Cli::try_parse_from(["fundaia", "upgrade", "--check"]).unwrap();
        assert!(!runs_the_daily_update(&cli.command));
    }

    #[test]
    fn it_should_run_the_daily_update_beside_a_command_that_talks_to_an_instance() {
        assert!(runs_the_daily_update(&Command::Status));
    }

    #[test]
    fn it_should_read_fix_with_one_id_as_an_incident() {
        let cli = Cli::try_parse_from(["fundaia", "fix", "inc_1"]).unwrap();
        assert!(matches!(
            cli.command,
            Command::Fix { id: Some(id), command: None } if id == "inc_1"
        ));
    }

    #[test]
    fn it_should_read_drains_with_a_project_as_the_list() {
        let cli = Cli::try_parse_from(["fundaia", "drains", "tienda"]).unwrap();
        assert!(matches!(
            cli.command,
            Command::Drains {
                project: Some(_),
                command: None
            }
        ));
    }

    #[test]
    fn it_should_read_drains_add_as_a_new_drain() {
        let cli = Cli::try_parse_from([
            "fundaia",
            "drains",
            "add",
            "tienda",
            "--kind",
            "betterstack",
            "--secret",
            "tok",
        ])
        .unwrap();
        assert!(matches!(
            cli.command,
            Command::Drains {
                command: Some(DrainsCommand::Add(_)),
                ..
            }
        ));
    }

    #[test]
    fn it_should_refuse_a_drain_kind_it_does_not_know() {
        assert!(Cli::try_parse_from([
            "fundaia",
            "drains",
            "add",
            "tienda",
            "--kind",
            "papertrail"
        ])
        .is_err());
    }

    #[test]
    fn it_should_read_a_repeated_header() {
        let cli = Cli::try_parse_from([
            "fundaia",
            "drains",
            "add",
            "tienda",
            "--kind",
            "http",
            "--header",
            "Authorization: Bearer x",
            "--header",
            "X-Equipo: web",
        ])
        .unwrap();
        let Command::Drains {
            command: Some(DrainsCommand::Add(args)),
            ..
        } = cli.command
        else {
            panic!("not a drain")
        };
        assert_eq!(args.target.headers.len(), 2);
    }

    #[test]
    fn it_should_read_analytics_off_in_the_settings() {
        let cli =
            Cli::try_parse_from(["fundaia", "settings", "tienda", "web", "--analytics", "off"])
                .unwrap();
        assert!(matches!(
            cli.command,
            Command::Settings(SettingsArgs {
                analytics: Some(false),
                ..
            })
        ));
    }

    #[test]
    fn it_should_read_the_range_of_the_site_analytics() {
        let cli = Cli::try_parse_from(["fundaia", "site", "analytics", "--range", "30d"]).unwrap();
        assert!(matches!(
            cli.command,
            Command::Site { command: SiteCommand::Analytics(SiteAnalyticsArgs { range }) } if range == "30d"
        ));
    }

    #[test]
    fn it_should_read_the_account_and_its_confirmation_to_exclude_from_the_site_analytics() {
        let cli = Cli::try_parse_from([
            "fundaia",
            "site",
            "exclude",
            "ana@example.com",
            "--confirm",
            "ana@example.com",
        ])
        .unwrap();
        assert!(matches!(
            cli.command,
            Command::Site { command: SiteCommand::Exclude { account, confirm: Some(typed) } } if account == "ana@example.com" && typed == "ana@example.com"
        ));
    }

    #[test]
    fn it_should_refuse_a_range_the_site_analytics_do_not_know() {
        assert!(Cli::try_parse_from(["fundaia", "site", "analytics", "--range", "1y"]).is_err());
    }

    #[test]
    fn it_should_read_the_analytics_of_a_whole_project() {
        let cli =
            Cli::try_parse_from(["fundaia", "analytics", "tienda", "--range", "30d"]).unwrap();
        assert!(matches!(
            cli.command,
            Command::Analytics(AnalyticsArgs { service: None, .. })
        ));
    }

    #[test]
    fn it_should_refuse_a_period_it_does_not_know() {
        assert!(Cli::try_parse_from(["fundaia", "analytics", "tienda", "--range", "1y"]).is_err());
    }

    #[test]
    fn it_should_still_read_a_project_and_a_switch_for_the_status_page() {
        let cli = Cli::try_parse_from(["fundaia", "status-page", "tienda", "on"]).unwrap();
        assert!(matches!(
            cli.command,
            Command::StatusPage(StatusPageArgs {
                project: Some(_),
                command: None,
                ..
            })
        ));
    }

    #[test]
    fn it_should_read_status_page_incident_open_as_an_incident() {
        let cli = Cli::try_parse_from([
            "fundaia",
            "status-page",
            "incident",
            "open",
            "tienda",
            "--title",
            "API lenta",
            "--message",
            "Mirando.",
            "--impact",
            "major",
        ])
        .unwrap();
        assert!(matches!(
            cli.command,
            Command::StatusPage(StatusPageArgs {
                command: Some(ProjectStatusCommand::Incident {
                    command: ProjectIncidentCommand::Open { .. }
                }),
                ..
            })
        ));
    }

    #[test]
    fn it_should_refuse_an_impact_it_does_not_know() {
        assert!(Cli::try_parse_from([
            "fundaia",
            "status-page",
            "incident",
            "open",
            "tienda",
            "--title",
            "x",
            "--message",
            "y",
            "--impact",
            "terrible",
        ])
        .is_err());
    }

    #[test]
    fn it_should_read_platform_status_alone_as_a_read() {
        let cli = Cli::try_parse_from(["fundaia", "platform-status"]).unwrap();
        assert!(matches!(
            cli.command,
            Command::PlatformStatus { command: None }
        ));
    }

    #[test]
    fn it_should_read_a_platform_maintenance_with_its_end() {
        let cli = Cli::try_parse_from([
            "fundaia",
            "platform-status",
            "maintenance",
            "add",
            "--title",
            "Reinicio",
            "--ends",
            "30m",
        ])
        .unwrap();
        assert!(matches!(
            cli.command,
            Command::PlatformStatus {
                command: Some(StatusTimelineCommand::Maintenance {
                    command: PlatformMaintenanceCommand::Add { .. }
                })
            }
        ));
    }

    #[test]
    fn it_should_read_fix_deployment_as_a_deployment() {
        let cli =
            Cli::try_parse_from(["fundaia", "fix", "deployment", "tienda", "api", "42"]).unwrap();
        assert!(matches!(
            cli.command,
            Command::Fix {
                command: Some(FixCommand::Deployment {
                    number: Some(42),
                    ..
                }),
                ..
            }
        ));
    }

    #[test]
    fn it_should_refuse_fix_with_nothing_to_fix() {
        assert!(Cli::try_parse_from(["fundaia", "fix"]).is_err());
    }

    #[test]
    fn it_should_parse_a_question_about_a_service() {
        let cli = Cli::try_parse_from([
            "fundaia",
            "ask",
            "¿por qué falla?",
            "--project",
            "tienda",
            "--service",
            "api",
        ])
        .unwrap();
        assert!(matches!(
            cli.command,
            Command::Ask(AskArgs { service: Some(ref service), .. }) if service == "api"
        ));
    }

    #[test]
    fn it_should_refuse_a_service_without_its_project() {
        assert!(Cli::try_parse_from(["fundaia", "ask", "hola", "--service", "api"]).is_err());
    }

    #[test]
    fn it_should_list_conversations_without_a_question() {
        assert!(Cli::try_parse_from(["fundaia", "ask", "--list"]).is_ok());
    }

    #[test]
    fn it_should_refuse_a_question_missing_without_list() {
        assert!(Cli::try_parse_from(["fundaia", "ask"]).is_err());
    }

    #[test]
    fn it_should_read_search_kinds_separated_by_commas() {
        let cli =
            Cli::try_parse_from(["fundaia", "search", "api", "--kind", "service,doc"]).unwrap();
        assert!(matches!(
            cli.command,
            Command::Search(SearchArgs { ref kind, .. }) if kind == &["service".to_owned(), "doc".to_owned()]
        ));
    }

    #[test]
    fn it_should_refuse_more_than_twenty_results_per_kind() {
        assert!(Cli::try_parse_from(["fundaia", "search", "api", "--limit", "50"]).is_err());
    }

    #[test]
    fn it_should_take_a_local_command_after_the_double_dash() {
        let cli = Cli::try_parse_from([
            "fundaia", "run", "tienda", "web", "--", "npm", "run", "dev", "--port", "3000",
        ])
        .unwrap();
        assert!(matches!(
            cli.command,
            Command::Run { command, .. } if command == ["npm", "run", "dev", "--port", "3000"]
        ));
    }

    #[test]
    fn it_should_refuse_a_run_with_nothing_to_run() {
        assert!(Cli::try_parse_from(["fundaia", "run", "tienda", "web"]).is_err());
    }

    #[test]
    fn it_should_print_the_variables_without_a_command() {
        assert!(Cli::try_parse_from(["fundaia", "run", "tienda", "web", "--print"]).is_ok());
    }

    #[test]
    fn it_should_read_the_environment_of_a_run() {
        let cli = Cli::try_parse_from([
            "fundaia", "run", "tienda", "web", "--env", "staging", "--", "env",
        ])
        .unwrap();
        assert_eq!(cli.environment.as_deref(), Some("staging"));
    }

    #[test]
    fn it_should_take_an_autoscaling_range_with_its_targets() {
        assert!(Cli::try_parse_from([
            "fundaia",
            "settings",
            "tienda",
            "web",
            "--autoscale",
            "1-5",
            "--target-cpu",
            "70",
            "--target-rpm",
            "600",
            "--cooldown",
            "5m",
        ])
        .is_ok());
    }

    #[test]
    fn it_should_refuse_an_autoscaling_target_without_a_range() {
        assert!(Cli::try_parse_from([
            "fundaia",
            "settings",
            "tienda",
            "web",
            "--target-cpu",
            "70"
        ])
        .is_err());
    }

    #[test]
    fn it_should_still_read_logs_with_a_project_and_a_service() {
        assert!(Cli::try_parse_from(["fundaia", "logs", "tienda", "api", "-n", "50"]).is_ok());
    }

    #[test]
    fn it_should_read_the_environment_to_work_in_before_any_command() {
        let cli =
            Cli::try_parse_from(["fundaia", "--env", "staging", "services", "tienda"]).unwrap();
        assert_eq!(cli.environment.as_deref(), Some("staging"));
    }

    #[test]
    fn it_should_read_the_environment_to_work_in_after_the_command_too() {
        let cli = Cli::try_parse_from(["fundaia", "deploy", "tienda", "api", "--env", "staging"])
            .unwrap();
        assert_eq!(cli.environment.as_deref(), Some("staging"));
    }

    #[test]
    fn it_should_refuse_an_environment_both_copied_and_empty() {
        assert!(Cli::try_parse_from([
            "fundaia", "env", "new", "tienda", "staging", "--from", "qa", "--empty"
        ])
        .is_err());
    }

    #[test]
    fn it_should_read_how_long_a_new_environment_lives() {
        let cli = Cli::try_parse_from(["fundaia", "env", "new", "tienda", "demo", "--ttl", "7d"])
            .unwrap();
        assert!(matches!(
            cli.command,
            Command::Env { command: EnvCommand::New { ttl: Some(ttl), .. } } if ttl == "7d"
        ));
    }

    #[test]
    fn it_should_read_the_services_a_promotion_is_limited_to() {
        let cli = Cli::try_parse_from([
            "fundaia",
            "env",
            "promote",
            "tienda",
            "staging",
            "production",
            "api",
            "web",
        ])
        .unwrap();
        assert!(matches!(
            cli.command,
            Command::Env { command: EnvCommand::Promote(arguments) } if arguments.services == ["api", "web"]
        ));
    }

    #[test]
    fn it_should_read_a_look_at_what_deleting_a_project_would_take() {
        let cli = Cli::try_parse_from(["fundaia", "project", "deletion", "tienda"]).unwrap();
        assert!(matches!(
            cli.command,
            Command::Project { command: ProjectCommand::Deletion { project } } if project == "tienda"
        ));
    }

    #[test]
    fn it_should_read_a_promotion_that_only_shows_its_plan() {
        let cli = Cli::try_parse_from([
            "fundaia",
            "env",
            "promote",
            "tienda",
            "staging",
            "production",
            "--dry-run",
        ])
        .unwrap();
        assert!(matches!(
            cli.command,
            Command::Env { command: EnvCommand::Promote(arguments) } if arguments.dry_run
        ));
    }

    #[test]
    fn it_should_read_the_confirmation_of_a_data_copy() {
        let cli = Cli::try_parse_from([
            "fundaia",
            "env",
            "copy-data",
            "tienda",
            "production",
            "staging",
            "--confirm",
            "staging",
        ])
        .unwrap();
        assert!(matches!(
            cli.command,
            Command::Env { command: EnvCommand::CopyData(arguments) } if arguments.confirm.as_deref() == Some("staging")
        ));
    }

    #[test]
    fn it_should_read_an_expiry_taken_away() {
        let cli = Cli::try_parse_from(["fundaia", "env", "expire", "tienda", "staging", "never"])
            .unwrap();
        assert!(matches!(
            cli.command,
            Command::Env { command: EnvCommand::Expire { ttl, .. } } if ttl == "never"
        ));
    }

    #[test]
    fn it_should_read_the_two_environments_to_compare() {
        let cli =
            Cli::try_parse_from(["fundaia", "env", "diff", "tienda", "production", "staging"])
                .unwrap();
        assert!(matches!(
            cli.command,
            Command::Env { command: EnvCommand::Diff { from, to, .. } } if from == "production" && to == "staging"
        ));
    }

    #[test]
    fn it_should_read_where_a_service_is_copied_to() {
        let cli =
            Cli::try_parse_from(["fundaia", "env", "copy", "tienda", "api", "--to", "staging"])
                .unwrap();
        assert!(matches!(
            cli.command,
            Command::Env { command: EnvCommand::Copy { to, .. } } if to == "staging"
        ));
    }

    #[test]
    fn it_should_not_ask_the_registry_to_hand_over_the_guide() {
        assert!(!asks_the_registry(&Command::Guide));
    }

    #[test]
    fn it_should_read_the_repository_a_compose_file_builds_from() {
        let cli = Cli::try_parse_from([
            "fundaia",
            "import",
            "docker-compose.yml",
            "--repo",
            "pepito/tienda",
        ])
        .unwrap();
        assert!(matches!(
            cli.command,
            Command::Import(ImportArgs { repo: Some(repo), .. }) if repo == "pepito/tienda"
        ));
    }

    #[test]
    fn it_should_still_read_templates_alone_as_the_list() {
        let cli = Cli::try_parse_from(["fundaia", "templates"]).unwrap();
        assert!(matches!(cli.command, Command::Templates { command: None }));
    }

    #[test]
    fn it_should_read_the_template_to_show() {
        let cli = Cli::try_parse_from(["fundaia", "templates", "show", "ghost"]).unwrap();
        assert!(matches!(
            cli.command,
            Command::Templates { command: Some(TemplatesCommand::Show { key }) } if key == "ghost"
        ));
    }

    #[test]
    fn it_should_read_a_deploy_link_for_a_repository_with_its_branch_and_folder() {
        let cli = Cli::try_parse_from([
            "fundaia",
            "deploy-link",
            "--repo",
            "pepito/tienda",
            "--branch",
            "produccion",
            "--root",
            "apps/web",
        ])
        .unwrap();
        assert!(matches!(
            cli.command,
            Command::DeployLink(DeployLinkArgs { root: Some(root), .. }) if root == "apps/web"
        ));
    }

    #[test]
    fn it_should_refuse_a_deploy_link_for_both_a_stack_and_a_repository() {
        assert!(Cli::try_parse_from([
            "fundaia",
            "deploy-link",
            "--stack",
            "ghost",
            "--repo",
            "pepito/tienda"
        ])
        .is_err());
    }

    #[test]
    fn it_should_refuse_a_branch_without_a_repository() {
        assert!(Cli::try_parse_from([
            "fundaia",
            "deploy-link",
            "--stack",
            "ghost",
            "--branch",
            "main"
        ])
        .is_err());
    }

    #[test]
    fn it_should_refuse_a_deploy_link_with_nothing_to_deploy() {
        assert!(Cli::try_parse_from(["fundaia", "deploy-link"]).is_err());
    }

    #[test]
    fn it_should_draw_the_dark_button_unless_told_otherwise() {
        let cli = Cli::try_parse_from(["fundaia", "deploy-link", "--stack", "ghost"]).unwrap();
        assert!(matches!(
            cli.command,
            Command::DeployLink(DeployLinkArgs { theme, .. }) if theme == "oscuro"
        ));
    }

    #[test]
    fn it_should_read_a_stack_added_to_a_project() {
        let cli = Cli::try_parse_from(["fundaia", "stack", "add", "tienda", "wordpress"]).unwrap();
        assert!(matches!(
            cli.command,
            Command::Stack { command: StackCommand::Add { stack, .. } } if stack == "wordpress"
        ));
    }

    #[test]
    fn it_should_read_the_name_of_a_duplicate() {
        let cli = Cli::try_parse_from([
            "fundaia",
            "duplicate",
            "tienda",
            "api",
            "api-2",
            "--no-deploy",
        ])
        .unwrap();
        assert!(matches!(
            cli.command,
            Command::Duplicate { name, no_deploy: true, .. } if name == "api-2"
        ));
    }

    #[test]
    fn it_should_read_the_keys_to_take_off_a_server() {
        let cli = Cli::try_parse_from([
            "fundaia", "servers", "label", "madrid", "ssd", "--rm", "region",
        ])
        .unwrap();
        assert!(matches!(
            cli.command,
            Command::Servers { command: ServersCommand::Label(ServerLabelArgs { remove, .. }) }
                if remove == ["region"]
        ));
    }

    #[test]
    fn it_should_refuse_to_require_nothing_without_saying_clear() {
        assert!(
            Cli::try_parse_from(["fundaia", "env", "require", "tienda", "production"]).is_err()
        );
    }

    #[test]
    fn it_should_refuse_labels_and_clear_together() {
        assert!(Cli::try_parse_from([
            "fundaia",
            "env",
            "require",
            "tienda",
            "production",
            "ssd",
            "--clear",
        ])
        .is_err());
    }

    #[test]
    fn it_should_read_a_metrics_range_of_a_week() {
        let cli = Cli::try_parse_from(["fundaia", "servers", "metrics", "madrid", "--range", "7d"])
            .unwrap();
        assert!(matches!(
            cli.command,
            Command::Servers { command: ServersCommand::Metrics { range, .. } } if range == "7d"
        ));
    }

    #[test]
    fn it_should_refuse_a_metrics_range_it_does_not_keep() {
        assert!(
            Cli::try_parse_from(["fundaia", "servers", "metrics", "madrid", "--range", "30d"])
                .is_err()
        );
    }

    #[test]
    fn it_should_read_how_often_a_monitor_checks() {
        let cli = Cli::try_parse_from([
            "fundaia", "monitors", "add", "tienda", "api", "--path", "/health", "--every", "5m",
        ])
        .unwrap();
        assert!(matches!(
            cli.command,
            Command::Monitors {
                command: MonitorCommand::Add(MonitorAddArgs {
                    every: Some(300),
                    ..
                })
            }
        ));
    }

    #[test]
    fn it_should_read_a_heartbeat_every_five_minutes() {
        let cli = Cli::try_parse_from([
            "fundaia",
            "monitors",
            "add",
            "tienda",
            "--heartbeat",
            "--every",
            "5m",
            "--grace",
            "2m",
        ])
        .unwrap();
        assert!(matches!(
            cli.command,
            Command::Monitors {
                command: MonitorCommand::Add(MonitorAddArgs {
                    heartbeat: true,
                    every: Some(300),
                    grace: Some(120),
                    ..
                })
            }
        ));
    }

    #[test]
    fn it_should_read_a_heartbeat_cron_in_a_zone() {
        let cli = Cli::try_parse_from([
            "fundaia",
            "monitors",
            "add",
            "tienda",
            "--heartbeat",
            "--cron",
            "0 3 * * *",
            "--zone",
            "Europe/Madrid",
        ])
        .unwrap();
        assert!(matches!(
            cli.command,
            Command::Monitors { command: MonitorCommand::Add(MonitorAddArgs { zone: Some(zone), .. }) } if zone == "Europe/Madrid"
        ));
    }

    #[test]
    fn it_should_refuse_a_heartbeat_of_a_service() {
        assert!(Cli::try_parse_from([
            "fundaia",
            "monitors",
            "add",
            "tienda",
            "api",
            "--heartbeat",
            "--every",
            "5m",
        ])
        .is_err());
    }

    #[test]
    fn it_should_read_a_rotation_with_its_confirmation() {
        let cli = Cli::try_parse_from([
            "fundaia",
            "monitors",
            "rotate",
            "tienda",
            "copia",
            "--confirm",
            "copia",
        ])
        .unwrap();
        assert!(matches!(
            cli.command,
            Command::Monitors { command: MonitorCommand::Rotate { confirm: Some(name), .. } } if name == "copia"
        ));
    }

    #[test]
    fn it_should_refuse_a_monitor_of_a_service_and_a_url_at_once() {
        assert!(Cli::try_parse_from([
            "fundaia",
            "monitors",
            "add",
            "tienda",
            "api",
            "--url",
            "https://example.com",
        ])
        .is_err());
    }

    #[test]
    fn it_should_refuse_an_alert_that_watches_nothing() {
        assert!(Cli::try_parse_from(["fundaia", "alerts", "add", "tienda", "api"]).is_err());
    }

    #[test]
    fn it_should_read_an_error_rate_alert() {
        let cli = Cli::try_parse_from([
            "fundaia",
            "alerts",
            "add",
            "tienda",
            "api",
            "--error-rate",
            "2.5",
        ])
        .unwrap();
        assert!(matches!(
            cli.command,
            Command::Alerts { command: AlertCommand::Add(AlertAddArgs { error_rate: Some(rate), .. }) } if rate == 2.5
        ));
    }

    #[test]
    fn it_should_read_the_status_of_a_redirect() {
        let cli = Cli::try_parse_from([
            "fundaia",
            "redirects",
            "add",
            "tienda",
            "web",
            "/blog/*",
            "https://blog.tienda.com/:splat",
            "--status",
            "308",
        ])
        .unwrap();
        assert!(matches!(
            cli.command,
            Command::Redirects {
                command: RedirectCommand::Add { status: 308, .. }
            }
        ));
    }

    #[test]
    fn it_should_ask_cors_for_an_origin_unless_it_is_turned_off() {
        assert!(Cli::try_parse_from(["fundaia", "cors", "tienda", "api"]).is_err());
    }

    #[test]
    fn it_should_not_take_an_origin_and_off_together() {
        assert!(Cli::try_parse_from([
            "fundaia",
            "cors",
            "tienda",
            "api",
            "--origin",
            "https://tienda.com",
            "--off"
        ])
        .is_err());
    }

    #[test]
    fn it_should_read_a_route_that_strips_its_prefix() {
        let cli = Cli::try_parse_from([
            "fundaia", "routes", "add", "tienda", "web", "/api", "api", "--strip",
        ])
        .unwrap();
        assert!(matches!(
            cli.command,
            Command::Routes {
                command: RouteCommand::Add { strip: true, .. }
            }
        ));
    }

    #[test]
    fn it_should_try_an_address_against_the_rules() {
        let cli =
            Cli::try_parse_from(["fundaia", "rules", "tienda", "web", "--try", "/viejo"]).unwrap();
        assert!(matches!(
            cli.command,
            Command::Rules(RulesArgs { trial: Some(url), .. }) if url == "/viejo"
        ));
    }

    #[test]
    fn it_should_refuse_asking_for_the_minor_and_the_major_at_once() {
        assert!(Cli::try_parse_from([
            "fundaia", "database", "upgrade", "tienda", "postgres", "--minor", "--major",
        ])
        .is_err());
    }

    #[test]
    fn it_should_read_the_environment_typed_back_on_a_database_rollback() {
        let cli = Cli::try_parse_from([
            "fundaia",
            "database",
            "rollback",
            "dbu_x",
            "--confirm",
            "production",
        ])
        .unwrap();
        assert!(matches!(
            cli.command,
            Command::Database {
                command: DatabaseCommand::Rollback { protected: ProtectedFlag { confirm: Some(name) }, .. }
            } if name == "production"
        ));
    }
}
