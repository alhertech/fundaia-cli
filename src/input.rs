use std::io::{BufRead, IsTerminal, Read};
use std::sync::mpsc;
use std::time::Duration;

use anyhow::{Context, Result};

use crate::exit::Refused;

const PATIENCE: Duration = Duration::from_secs(30);

pub fn everything(what: &str) -> Result<String> {
    heard(what, |mut input| {
        let mut text = String::new();
        input.read_to_string(&mut text).map(|_| text)
    })
}

pub fn first_line(what: &str) -> Result<String> {
    heard(what, |mut input| {
        let mut line = String::new();
        input.read_line(&mut line).map(|_| line)
    })
}

fn heard(
    what: &str,
    read: impl FnOnce(std::io::StdinLock<'static>) -> std::io::Result<String> + Send + 'static,
) -> Result<String> {
    let input = std::io::stdin();
    if input.is_terminal() {
        return read(input.lock()).with_context(|| unread(what));
    }
    let (began, beginning) = mpsc::channel();
    let (done, outcome) = mpsc::channel();
    std::thread::spawn(move || {
        let mut input = std::io::stdin().lock();
        let first = input.fill_buf().map(<[u8]>::len);
        let delivered = began.send(()).is_ok();
        if delivered {
            drop(done.send(first.and_then(|_| read(input))));
        }
    });
    within(&beginning, PATIENCE, what)?;
    outcome
        .recv()
        .with_context(|| unread(what))?
        .with_context(|| unread(what))
}

fn within(beginning: &mpsc::Receiver<()>, patience: Duration, what: &str) -> Result<()> {
    beginning.recv_timeout(patience).map_err(|_| {
        Refused::invalid(format!(
            "nadie ha escrito {what} en la entrada estándar en {} segundos. Pásalo como opción, desde un archivo o con una tubería",
            patience.as_secs()
        ))
        .into()
    })
}

fn unread(what: &str) -> String {
    format!("no se pudo leer {what} de la entrada estándar")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_should_give_up_on_an_input_nobody_writes_to() {
        let (_open, beginning) = mpsc::channel();
        let refused = within(&beginning, Duration::ZERO, "el texto").unwrap_err();
        assert_eq!(crate::exit::classify(&refused).code(), 4);
    }

    #[test]
    fn it_should_go_on_as_soon_as_something_arrives() {
        let (writer, beginning) = mpsc::channel();
        writer.send(()).unwrap();
        assert!(within(&beginning, Duration::ZERO, "el texto").is_ok());
    }
}
