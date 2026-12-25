use clap::{CommandFactory, Parser, Subcommand};

use crate::commands;

#[derive(Parser)]
#[command(
    name = "fundaia",
    version,
    about = "Proyectos, servicios, variables, despliegues, logs y métricas",
    long_about = None,
    propagate_version = true
)]
pub struct Cli {
    /// Which configured instance to talk to.
    #[arg(long, short, global = true, env = "FUNDAIA_PROFILE")]
    pub profile: Option<String>,

    /// Override the address, without saving it. Useful in CI.
    #[arg(long, global = true, env = "FUNDAIA_URL")]
    pub url: Option<String>,

    /// Override the token, without saving it. Useful in CI.
    #[arg(long, global = true, env = "FUNDAIA_TOKEN", hide_env_values = true)]
    pub token: Option<String>,

    /// Never colour the output, whatever the terminal says.
    #[arg(long, global = true)]
    pub no_color: bool,

    /// Answer in JSON, as one compact value or one object per line on a stream.
    /// For scripts and AI agents; `FUNDAIA_JSON=1` says the same thing.
    #[arg(long, global = true)]
    pub json: bool,

    /// Only these fields of the JSON answer, separated by commas, with a dot
    /// to go inside one (`number,status`, `service.name`). Implies --json.
    #[arg(long, global = true, value_name = "CAMPOS")]
    pub fields: Option<String>,

    /// Which environment of the project to work in, by name or slug. Every
    /// command that names a project or a service reads and changes that one;
    /// without it, the project's default environment (production).
    #[arg(
        long = "env",
        global = true,
        env = "FUNDAIA_ENV",
        value_name = "ENTORNO"
    )]
    pub environment: Option<String>,

    #[command(subcommand)]
    pub command: Command,
}

#[derive(Subcommand)]
pub enum Command {
    /// Authorise this terminal through the browser.
    Login(commands::login::LoginArgs),

    /// Forget a profile on this machine.
    Logout(commands::login::LogoutArgs),

    /// The profiles saved on this machine, one per account or instance.
    ///
    /// Each `fundaia login --as-profile <name>` saves one; the marked one is
    /// what every command uses unless `--profile` or `FUNDAIA_PROFILE` names
    /// another.
    Profiles,

    /// Make a saved profile the one every command uses.
    Use(commands::profiles::UseArgs),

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
    Changelog(commands::changelog::ChangelogArgs),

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
    /// Name a command to get only that one (`fundaia schema logs`), or pass
    /// `--brief` for an index of one line per command.
    ///
    /// No instance, no token and no network.
    Schema(commands::schema::cli::SchemaArgs),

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
        command: Option<commands::skill::SkillCommand>,
    },

    /// Everything, in one screen.
    Status,

    /// Projects on this instance.
    Projects,

    /// Make one, rename one, delete one, or hand one to another space.
    Project {
        #[command(subcommand)]
        command: commands::projects::ProjectCommand,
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
        command: commands::environments::cli::EnvCommand,
    },

    /// The machines this instance deploys onto, and moving environments
    /// between them. `principal` is the one the platform runs on; the rest are
    /// driven through podman over SSH. Owner only.
    Servers {
        #[command(subcommand)]
        command: commands::servers::cli::ServersCommand,
    },

    /// Where a project announces its deployments, crashes and failed workflows,
    /// such as Slack, Discord or any HTTPS endpoint.
    Webhooks { project: String },

    /// Add a webhook, change one, remove one, or send it a test.
    Webhook {
        #[command(subcommand)]
        command: commands::webhooks::WebhookCommand,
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
        command: Option<commands::drains::cli::DrainsCommand>,
    },

    /// Visitors and page views of a published service, counted at the gateway
    /// with no script and no cookies. It shows totals against the previous
    /// period, a sparkline, and the top pages, sources, countries, browsers,
    /// systems and devices. Without a service, the whole project.
    Analytics(commands::analytics::AnalyticsArgs),

    /// This instance's own public website, measured on the server with no
    /// cookies. Owner only.
    Site {
        #[command(subcommand)]
        command: commands::site::SiteCommand,
    },

    /// Services in a project.
    Services { project: String },

    /// One service in detail.
    Service { project: String, service: String },

    /// The picture of a project, which shows where each service sits and how to move it.
    Canvas {
        #[command(subcommand)]
        command: commands::canvas::CanvasCommand,
    },

    /// Create a service.
    New(commands::creation::cli::NewArgs),

    /// What a Claude Code component runs on, and changing it.
    ///
    /// With no option it prints the model, the effort and whether a token is
    /// configured, never the token. Each option changes one thing and only
    /// that; the container restarts to pick it up.
    Agent(commands::agent::AgentArgs),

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
        command: Option<commands::catalogue::TemplatesCommand>,
    },

    /// El botón Desplegar en Fundaia para el README de una plantilla o de un
    /// repositorio de GitHub.
    ///
    /// Imprime el Markdown listo para pegar (`--html` para HTML). Quien lo pulse
    /// entra, elige su espacio y confirma. No se crea nada al generarlo. Con
    /// `--json`, el enlace, la imagen del botón, los dos fragmentos y lo que crea.
    DeployLink(commands::catalogue::DeployLinkArgs),

    /// Send the code in a directory and deploy it.
    ///
    /// For a service created with `--upload`, where there is no repository to
    /// read, this *is* the push. The directory is packed honouring `.gitignore`
    /// and `.fundaiaignore`, with `.git` and `node_modules` always left out.
    Up(commands::upload::cli::UpArgs),

    /// What has been uploaded to a service, newest first.
    Uploads { project: String, service: String },

    /// Deploy a service, and watch the pipeline.
    Deploy(commands::deploy::cli::DeployArgs),

    /// Build one deployment's own commit again, with today's variables.
    ///
    /// Between `deploy`, which reads the branch and ships whatever landed on it
    /// since, and `rollback`, which reuses the image and never builds.
    Redeploy(commands::deploy::cli::RedeployArgs),

    /// Put a previous deployment back, by its number.
    ///
    /// Never frozen, because going back is the way out of a bad release.
    Rollback(commands::deploy::cli::RollbackArgs),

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
    Stop(commands::services::StopArgs),

    /// Deploy, restart, sleep or wake several services at once, or all of an
    /// environment.
    ///
    /// Without service names, every service of the environment (`--env`, or the
    /// default one). Deploying goes providers first, through the same checks as
    /// one deployment; each refusal comes back with its reason and never stops
    /// the rest. It does not wait, and `history` follows each one.
    Bulk(commands::bulk::BulkArgs),

    /// Secret URLs that deploy a service from outside, such as a CI job, a CMS or a cron.
    Hooks {
        #[command(subcommand)]
        command: commands::hooks::HookCommand,
    },

    /// The deployments of a service, newest first.
    History {
        project: String,
        service: String,

        /// How many of the newest, at most 100.
        #[arg(long, short = 'n', default_value_t = 15)]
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
    Commit(commands::history::CommitArgs),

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
        command: commands::account::AccountCommand,
    },

    /// The platform's GitHub App on your GitHub account, which it clones your
    /// repositories through.
    Github {
        #[command(subcommand)]
        command: commands::github::GithubCommand,
    },

    /// The sessions open right now, and closing one.
    ///
    /// A different question from `sign-ins`, which is history. This is the
    /// present tense, and the only one of the two with anything to press.
    Sessions {
        #[command(subcommand)]
        command: Option<commands::sessions::SessionCommand>,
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
    Logs(commands::logs::LogsArgs),

    /// Everything that is not fine, across every project you reach, worst first.
    ///
    /// Each item says what to call next, arguments filled in.
    #[command(alias = "inbox")]
    Attention,

    /// One verdict for a project, and one line per service.
    Health { project: String },

    /// What is wrong with one service, and what to run next.
    ///
    /// `--evidence` answers the calls that usually follow in the same one.
    Diagnose(commands::insights::cli::DiagnoseArgs),

    /// Log lines containing a text, in any service of a project, newest first.
    ///
    /// For an error message whose service you do not know. A sibling of `logs`
    /// rather than a subcommand of it, because `logs <project> <service>` is
    /// positional.
    Grep(commands::insights::cli::GrepArgs),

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
    Import(commands::creation::cli::ImportArgs),

    /// Ready-made stacks of several services, made in one go, such as
    /// WordPress, Ghost, Metabase, Umami, n8n, Directus, Plausible, Gitea,
    /// Uptime Kuma and Listmonk.
    Stack {
        #[command(subcommand)]
        command: commands::creation::cli::StackCommand,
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
        command: commands::repair::SecurityCommand,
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
        command: commands::workflows::cli::WorkflowCommand,
    },

    /// What a service keeps getting wrong, folded and counted.
    Incidents {
        project: String,

        /// One service. Without it, every service of the project.
        service: Option<String>,

        /// Include the ones already resolved or ignored.
        #[arg(long)]
        decided: bool,

        /// How many of the latest to show; 0 shows them all.
        #[arg(long, short = 'n', default_value_t = 25)]
        limit: usize,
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
        command: Option<commands::repair::FixCommand>,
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
    Autofix(commands::incidents::AutofixArgs),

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
        command: commands::variables::VariableCommand,
    },

    /// Variables written once that every service of a project receives. A
    /// service's own key of the same name wins; `--env` picks the environment.
    Shared {
        #[command(subcommand)]
        command: commands::shared::SharedCommand,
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
        command: commands::data::cli::DataCommand,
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
        command: commands::access::AccessCommand,
    },

    /// Copies of a service's volume, and putting one back.
    #[command(alias = "backup")]
    Backups {
        #[command(subcommand)]
        command: commands::backups::BackupCommand,
    },

    /// Versiones nuevas de una base PostgreSQL del catálogo, para verlas con su
    /// tiempo estimado, actualizar esperando cada fase y volver atrás una mayor.
    Database {
        #[command(subcommand)]
        command: commands::database::cli::DatabaseCommand,
    },

    /// Hostnames a service answers on.
    Domains {
        #[command(subcommand)]
        command: commands::domains::DomainCommand,
    },

    /// Tu cuenta de Cloudflare conectada, para que Fundaia cree por ti los
    /// registros de tus dominios propios.
    ///
    /// Con una conexión que llegue a la zona, `fundaia domains add … --auto`
    /// crea el TXT de verificación y el CNAME sin que copies nada. Las
    /// conexiones son tuyas, no de la instancia.
    Dns {
        #[command(subcommand)]
        command: commands::dns::cli::DnsCommand,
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
        command: commands::volumes::VolumeCommand,
    },

    /// The Containerfile a service builds with.
    Recipe {
        #[command(subcommand)]
        command: commands::recipe::RecipeCommand,
    },

    /// The routes a load balancer or an API gateway serves.
    Config {
        #[command(subcommand)]
        command: commands::service_config::ConfigCommand,
    },

    /// What a service turned out to offer (framework, port, endpoints).
    #[command(alias = "offers")]
    Capabilities { project: String, service: String },

    /// The shared spaces this account belongs to.
    #[command(alias = "workspaces")]
    Workspace {
        #[command(subcommand)]
        command: commands::workspace::cli::WorkspaceCommand,
    },

    /// How much of the machine is left.
    Capacity,

    /// Change a service's settings. Only what you pass is touched.
    Settings(commands::services::SettingsArgs),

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
    StatusPage(commands::status::cli::StatusPageArgs),

    /// What a project, or a whole workspace, has spent this month and what it
    /// will have spent by the end of it at the last 7 days' pace, per service.
    ///
    /// The month is the workspace's billing period, or the calendar month in
    /// Madrid without one. For a workspace it also says what will be billed
    /// beyond the usage the plan includes.
    #[command(alias = "costes")]
    Costs(commands::costs::cli::CostsArgs),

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
    Budget(commands::costs::cli::BudgetArgs),

    /// Where to spend less, such as memory nobody uses, apps nobody visits that
    /// never sleep, idle environments, oversized volumes and idle replicas.
    /// Each with its monthly saving and the action that resolves it.
    ///
    /// `apply <id>` resolves one (`--action` to choose, `--confirm <slug>` to
    /// delete an environment); `dismiss <id>` hides it.
    #[command(alias = "ahorro")]
    Savings(commands::costs::cli::SavingsArgs),

    /// The weekly digest each member receives on Mondays at 08:00 (Madrid).
    #[command(alias = "resumen")]
    Digest {
        #[command(subcommand)]
        command: commands::costs::cli::DigestCommand,
    },

    /// The status page of this instance, at /estado, with its own components
    /// measured live, its incidents and its maintenance. Anyone can read it;
    /// only an owner of the instance posts with `incident` and `maintenance`.
    PlatformStatus {
        #[command(subcommand)]
        command: Option<commands::status::cli::StatusTimelineCommand>,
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
        command: commands::tasks::cli::TasksCommand,
    },

    /// The files in a service's volumes, read from its running container.
    Files {
        #[command(subcommand)]
        command: commands::files::FilesCommand,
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
    Requests(commands::requests::RequestsArgs),

    /// Let only these IP addresses or networks reach a public service; the
    /// rest get a 403 from the gateway, before anything wakes. The list
    /// becomes exactly these unless `--add`.
    Allow(commands::edge::AllowArgs),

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
        command: commands::monitors::cli::MonitorCommand,
    },

    /// Alerts on a service, for a pattern in what it prints or for its 5xx rate
    /// or p95 latency at the gateway over the last five minutes.
    ///
    /// Firing and resolving email the workspace, post `log-alert`,
    /// `error-rate-high` or `latency-high` (and their `-resolved`) to the
    /// project's webhooks and land in its history.
    Alerts {
        #[command(subcommand)]
        command: commands::alerts::cli::AlertCommand,
    },
    /// The rules the gateway applies to a public service (redirects, response
    /// headers, CORS, path routes and error pages). `--try` says what it would
    /// do with an address, without sending anything.
    Rules(commands::rules::cli::RulesArgs),

    /// Redirects the gateway answers itself, without waking the service, either
    /// from one of its hostnames to another host, keeping path and query, or
    /// from a path (`/old`, `/blog/*` with `:splat` in the target).
    Redirects {
        #[command(subcommand)]
        command: commands::rules::cli::RedirectCommand,
    },

    /// Headers the gateway adds to every answer of a public service, its own
    /// pages included, where they never replace the gateway's own.
    Headers {
        #[command(subcommand)]
        command: commands::rules::cli::HeaderCommand,
    },

    /// Which browser origins may call a public service. The gateway answers the
    /// preflight without waking it and replaces the service's own CORS headers.
    Cors(commands::rules::cli::CorsArgs),

    /// Send a path prefix of a service's hostnames to another public service of
    /// the same environment, as if asked by its own host. Longest prefix first.
    Routes {
        #[command(subcommand)]
        command: commands::rules::cli::RouteCommand,
    },

    /// Custom HTML for the gateway's own 502, 503 and 504, shown to browsers,
    /// and the waiting page a browser sees while a sleeping service wakes.
    ErrorPage(commands::rules::cli::ErrorPageArgs),

    /// Freeze deployments now, until a moment, or on a recurring window.
    ///
    /// While frozen, what deploys on its own (a push, a tag, a new image, a
    /// deploy hook, a scheduled deploy, an automatic promotion) waits and goes
    /// out when the freeze ends; a deploy by hand needs `--force`, and the
    /// override stays in the history. Rollbacks and restarts are never frozen.
    Freeze {
        #[command(subcommand)]
        command: commands::release::cli::FreezeCommand,
    },

    /// Restarts, deploys, sleeps and wakes of a service at a moment or on a
    /// cron (UTC). Not `tasks`, which run commands inside the container.
    Schedule {
        #[command(subcommand)]
        command: commands::release::cli::ScheduleCommand,
    },

    /// Ask Fundaia's assistant in plain words. It investigates with your own
    /// permissions and answers with what it found.
    ///
    /// A change it suggests (a deploy, a variable, a monitor) runs only after
    /// you answer y to it in a terminal; with --json or without a terminal it
    /// stays pending, never confirmed on its own. It needs the instance's
    /// ANTHROPIC_API_KEY and each answer is paid from the workspace's prepaid
    /// credit.
    Ask(commands::assistant::cli::AskArgs),

    /// Find anything by name across every project you can see, including
    /// projects, services, environments, deployments (sha prefix, commit
    /// message or author), domains, variable names, monitors, workflow runs and
    /// guides.
    Search(commands::assistant::cli::SearchArgs),
    /// The community forum of this instance, with questions, ideas and
    /// projects, readable by anyone and indexed by search engines.
    ///
    /// Without a subcommand, the conversations of the moment, pinned first.
    /// Writing needs a signed-in account; at most five conversations and thirty
    /// replies an hour, instance owners excepted (exit 8 says when to retry).
    Forum(commands::forum::cli::ForumArgs),

    /// El chat del equipo de un proyecto, con canales, hilos, reacciones,
    /// menciones y mensajes fijados.
    ///
    /// Sin subcomando, la bandeja con lo que no has leído en cada proyecto y
    /// dónde te mencionaron; con --project, los canales de ese proyecto. #general
    /// existe en todos, y en él Fundaia avisa por sí sola de despliegues, caídas,
    /// monitores y alertas. Una mención se escribe @login o @Nombre (o
    /// <@usr_…>), @todos avisa a todo el equipo y T-12 enlaza la tarjeta.
    Chat(commands::chat::cli::ChatArgs),

    /// El tablero kanban de un proyecto, con tarjetas T-1, T-2… en Por hacer, En
    /// curso, En revisión y Hecho.
    ///
    /// Sin subcomando, el tablero por columnas con el resumen. Un commit que
    /// nombra T-12 la lleva a En revisión cuando llega a producción, y "cierra
    /// T-12" (closes, fixes, arregla, resuelve) a Hecho.
    Board(commands::board::cli::BoardArgs),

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

pub fn built() -> clap::Command {
    let mut command = Cli::command();
    command.build();
    command
}
