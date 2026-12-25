#![allow(dead_code)]

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::process::{Command, Output};
use std::sync::{Arc, Mutex};

pub struct Route {
    pub method: &'static str,
    pub path: &'static str,
    pub status: u16,
    pub body: &'static str,
}

pub fn route(method: &'static str, path: &'static str, body: &'static str) -> Route {
    Route {
        method,
        path,
        status: 200,
        body,
    }
}

pub fn answered(
    method: &'static str,
    path: &'static str,
    status: u16,
    body: &'static str,
) -> Route {
    Route {
        method,
        path,
        status,
        body,
    }
}

#[derive(Clone)]
pub struct Recorded {
    pub method: String,
    pub path: String,
    pub query: String,
    pub body: String,
}

pub struct FakeInstance {
    url: String,
    requests: Arc<Mutex<Vec<Recorded>>>,
}

impl FakeInstance {
    pub fn start(routes: Vec<Route>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a loopback port is free");
        let url = format!(
            "http://{}",
            listener.local_addr().expect("the listener has an address")
        );
        let requests = Arc::new(Mutex::new(Vec::new()));
        let recorded = Arc::clone(&requests);
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                serve(stream, &routes, &recorded).expect("the fake instance answers every request");
            }
        });
        Self { url, requests }
    }

    pub fn run(&self, arguments: &[&str]) -> Output {
        self.run_remembering(
            Path::new("/nonexistent/fundaia-invoicing/config.toml"),
            arguments,
        )
    }

    pub fn asked(&self) -> Vec<String> {
        self.requests
            .lock()
            .expect("no test thread panicked holding the log")
            .iter()
            .map(|request| match request.query.as_str() {
                "" => format!("{} {}", request.method, request.path),
                query => format!("{} {}?{query}", request.method, request.path),
            })
            .collect()
    }

    pub fn run_remembering(&self, config: &Path, arguments: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_fundaia"))
            .args(["--url", &self.url, "--token", "fdi_test_token"])
            .args(arguments)
            .env("FUNDAIA_CONFIG", config)
            .env("FUNDAIA_NO_UPDATE_CHECK", "1")
            .env("FUNDAIA_NO_SELF_UPDATE", "1")
            .env_remove("FUNDAIA_URL")
            .env_remove("FUNDAIA_TOKEN")
            .env_remove("FUNDAIA_PROFILE")
            .env_remove("FUNDAIA_JSON")
            .output()
            .expect("the binary this test suite was built alongside runs")
    }

    pub fn request(&self, method: &str, path: &str) -> Option<Recorded> {
        self.requests
            .lock()
            .expect("no test thread panicked holding the log")
            .iter()
            .find(|request| request.method == method && request.path == path)
            .cloned()
    }

    pub fn body_of(&self, method: &str, path: &str) -> serde_json::Value {
        self.request(method, path)
            .and_then(|request| serde_json::from_str(&request.body).ok())
            .unwrap_or(serde_json::Value::Null)
    }
}

fn serve(
    mut stream: TcpStream,
    routes: &[Route],
    recorded: &Mutex<Vec<Recorded>>,
) -> std::io::Result<()> {
    let mut reader = BufReader::new(&stream);
    let mut request_line = String::new();
    reader.read_line(&mut request_line)?;
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or_default().to_owned();
    let target = parts.next().unwrap_or_default();
    let (path, query) = target.split_once('?').unwrap_or((target, ""));

    let mut length = 0;
    loop {
        let mut header = String::new();
        reader.read_line(&mut header)?;
        if header.trim().is_empty() {
            break;
        }
        if let Some(value) = header.to_ascii_lowercase().strip_prefix("content-length:") {
            length = value.trim().parse().unwrap_or(0);
        }
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body)?;

    recorded
        .lock()
        .expect("no test thread panicked holding the log")
        .push(Recorded {
            method: method.clone(),
            path: path.to_owned(),
            query: query.to_owned(),
            body: String::from_utf8_lossy(&body).into_owned(),
        });

    let (status, answer) = routes
        .iter()
        .find(|route| route.method == method && route.path == path)
        .map_or(
            (
                404,
                r#"{ "error": "not_found", "message": "there is nothing there" }"#,
            ),
            |route| (route.status, route.body),
        );
    let response = format!(
        "HTTP/1.1 {status} Answer\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{answer}",
        answer.len()
    );
    stream.write_all(response.as_bytes())
}

pub fn stdout_of(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

pub fn json_of(output: &Output) -> serde_json::Value {
    serde_json::from_str(stdout_of(output).trim()).unwrap_or(serde_json::Value::Null)
}
