use anyhow::Result;
use clap::{Args, Subcommand};

use crate::api::client::ApiClient;
use crate::output::Format;

#[derive(Subcommand)]
pub enum DnsCommand {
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
pub struct DnsConnectArgs {
    /// El proveedor que conectar.
    #[arg(value_parser = ["cloudflare"])]
    pub provider: String,

    /// Lee el token de API de la entrada estándar en vez de abrir el
    /// navegador, por ejemplo con `fundaia dns connect cloudflare --token-stdin < token.txt`.
    /// En un terminal lo pide sin que se vea al escribir.
    #[arg(long)]
    pub token_stdin: bool,
}

pub async fn run(client: &ApiClient, command: DnsCommand, format: Format) -> Result<()> {
    match command {
        DnsCommand::Providers => super::providers(client, format).await,
        DnsCommand::Detect { host } => super::detect(client, &host, format).await,
        DnsCommand::Connections => super::connections(client, format).await,
        DnsCommand::Connect(DnsConnectArgs {
            provider,
            token_stdin,
        }) => super::connect(client, &provider, token_stdin, format).await,
        DnsCommand::Disconnect { connection_id } => {
            super::disconnect(client, &connection_id, format).await
        }
    }
}
