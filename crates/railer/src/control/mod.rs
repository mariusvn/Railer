//! Local HTTP API used by scripts to act on the game and check the result.

mod batch;
pub mod commands;
pub mod editor;
pub mod editor_view;

use std::io::{Cursor, Read};
use std::net::Ipv4Addr;
use std::sync::{Arc, mpsc};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use anyhow::anyhow;
use railer_renderer::Screenshot;
use serde_json::{Value, json};
use tiny_http::{Header, Request, Response, Server};
use winit::event_loop::EventLoopProxy;

use crate::app::{AppEvent, RunningGame};
use commands::{Command, CommandInput, CommandOutput, CommandResult, ControlError, all_commands};

const MAXIMUM_BODY_LENGTH: usize = 64 * 1024;
/// Above this announced length, a request is abandoned without a reply. See `refuse_large_body`.
const MAXIMUM_DISCARDED_LENGTH: usize = 16 * 1024 * 1024;
/// Between two looks at what a command waits for.
const WAIT_INTERVAL: Duration = Duration::from_millis(20);
const SHUTDOWN_TIMEOUT: Duration = Duration::from_secs(2);

/// What a command does, waiting to run on the main thread, between two frames.
pub struct ControlRequest(Box<dyn FnOnce(&mut RunningGame) + Send>);

pub fn execute(request: ControlRequest, game: &mut RunningGame) {
    (request.0)(game);
}

pub struct ControlServer {
    server: Arc<Server>,
    worker: JoinHandle<()>,
}

impl ControlServer {
    pub fn start(port: u16, event_proxy: EventLoopProxy<AppEvent>) -> anyhow::Result<Self> {
        let server = Server::http((Ipv4Addr::LOCALHOST, port))
            .map_err(|error| anyhow!("cannot listen on 127.0.0.1:{port}: {error}"))?;
        let server = Arc::new(server);
        let worker_server = Arc::clone(&server);
        let worker = thread::Builder::new()
            .name("control-api".to_owned())
            .spawn(move || serve(&worker_server, port, &event_proxy))?;
        log::info!("control API listening on http://localhost:{port}/");
        Ok(Self { server, worker })
    }
}

impl Drop for ControlServer {
    /// Lets the worker finish its current reply (the one to /quit), but a client that stopped
    /// reading or writing must not keep the game open: tiny_http has no socket timeout.
    fn drop(&mut self) {
        self.server.unblock();
        let deadline = Instant::now() + SHUTDOWN_TIMEOUT;
        while !self.worker.is_finished() && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(5));
        }
    }
}

fn serve(server: &Server, port: u16, event_proxy: &EventLoopProxy<AppEvent>) {
    for mut request in server.incoming_requests() {
        if let Some(announced_length) = request.body_length()
            && announced_length > MAXIMUM_BODY_LENGTH
        {
            refuse_large_body(request, announced_length);
            continue;
        }
        let result = run_command(&mut request, port, event_proxy);
        if let Err(error) = request.respond(build_response(result)) {
            log::warn!("cannot send a control API reply: {error}");
        }
    }
}

/// When a request is dropped, tiny_http waits for the rest of the body and allocates a buffer of
/// the announced size. So the wait happens on its own thread, and a request announcing a size that
/// could exhaust the memory and abort the game is never dropped.
fn refuse_large_body(request: Request, announced_length: usize) {
    if announced_length > MAXIMUM_DISCARDED_LENGTH {
        log::warn!("control API: ignored a request announcing {announced_length} bytes");
        std::mem::forget(request);
        return;
    }
    thread::spawn(move || {
        let _ = request.respond(build_response(Err(body_too_large())));
    });
}

fn body_too_large() -> ControlError {
    ControlError::new(
        413,
        format!("body: expected at most {MAXIMUM_BODY_LENGTH} bytes"),
    )
}

/// Runs on the worker thread. Blocks until the main thread has applied the command.
fn run_command(
    request: &mut Request,
    port: u16,
    event_proxy: &EventLoopProxy<AppEvent>,
) -> CommandResult {
    check_sender(request.headers())?;

    let (command, query) = find_command(request.url())?;
    if request.method().as_str() != command.method {
        return Err(ControlError::new(
            405,
            format!(
                "{}: expected method {}, got {}",
                command.path,
                command.method,
                request.method()
            ),
        ));
    }
    let body = read_body(request)?;
    let input = CommandInput { port, query, body };
    if command.path == batch::PATH {
        batch::run_batch(&input, |command, input| run(command, input, event_proxy))
    } else {
        run(command, input, event_proxy)
    }
}

/// From the address, with its parameters.
fn find_command(url: &str) -> Result<(&'static Command, Vec<(String, String)>), ControlError> {
    let (path, query) = url.split_once('?').unwrap_or((url, ""));
    let command = all_commands()
        .find(|command| command.path == path)
        .ok_or_else(|| {
            ControlError::new(
                404,
                format!("unknown path {path}, see the list of commands at /"),
            )
        })?;
    Ok((command, parse_query(query, command)?))
}

/// Blocks until the main thread has applied the command, and what it waits for has happened.
fn run(
    command: &'static Command,
    input: CommandInput,
    event_proxy: &EventLoopProxy<AppEvent>,
) -> CommandResult {
    let result = on_main_thread(event_proxy, move |game| (command.handler)(&input, game))?;
    let Ok(CommandOutput::Waiting(waiting)) = result else {
        return result;
    };
    let deadline = Instant::now() + waiting.longest;
    let is_over = waiting.is_over;
    loop {
        if let Some(result) = on_main_thread(event_proxy, move |game| is_over(game))? {
            return result;
        }
        if Instant::now() > deadline {
            return Err(ControlError::new(
                504,
                format!("still waiting after {} s", waiting.longest.as_secs()),
            ));
        }
        thread::sleep(WAIT_INTERVAL);
    }
}

fn on_main_thread<T: Send + 'static>(
    event_proxy: &EventLoopProxy<AppEvent>,
    work: impl FnOnce(&mut RunningGame) -> T + Send + 'static,
) -> Result<T, ControlError> {
    let (reply_sender, reply_receiver) = mpsc::channel();
    let request = ControlRequest(Box::new(move |game| {
        // Fails only when the worker is gone, and then nobody is waiting for the reply.
        let _ = reply_sender.send(work(game));
    }));
    let game_is_closing = || ControlError::new(503, "the game is closing");
    event_proxy
        .send_event(AppEvent::Control(request))
        .map_err(|_| game_is_closing())?;
    // The event loop drops the requests it did not run, which ends this wait.
    reply_receiver.recv().map_err(|_| game_is_closing())
}

/// Refuses web pages. A page on another site carries `Origin` or `Sec-Fetch-Site`; one that
/// pointed its own domain name to 127.0.0.1 (DNS rebinding) is betrayed by `Host`.
fn check_sender(headers: &[Header]) -> Result<(), ControlError> {
    let mut has_host = false;
    for header in headers {
        let value = header.value.as_str();
        if header.field.equiv("Origin") || (header.field.equiv("Sec-Fetch-Site") && value != "none")
        {
            return Err(ControlError::new(
                403,
                "requests coming from a web page are refused",
            ));
        }
        if header.field.equiv("Host") {
            if !is_local_host(value) {
                return Err(ControlError::new(
                    403,
                    format!("Host: expected localhost or 127.0.0.1, got {value}"),
                ));
            }
            has_host = true;
        }
    }
    if has_host {
        Ok(())
    } else {
        Err(ControlError::new(
            403,
            "Host: expected localhost or 127.0.0.1, but the header is missing",
        ))
    }
}

fn is_local_host(host: &str) -> bool {
    let name = match host.rsplit_once(':') {
        Some((name, port)) if port.parse::<u16>().is_ok() => name,
        _ => host,
    };
    name.eq_ignore_ascii_case("localhost") || name == "127.0.0.1"
}

fn parse_query(query: &str, command: &Command) -> Result<Vec<(String, String)>, ControlError> {
    query
        .split('&')
        .filter(|parameter| !parameter.is_empty())
        .map(|parameter| {
            let (name, value) = parameter.split_once('=').unwrap_or((parameter, ""));
            if command.query_parameters.contains(&name) {
                return Ok((name.to_owned(), value.to_owned()));
            }
            let expected = if command.query_parameters.is_empty() {
                "none".to_owned()
            } else {
                command.query_parameters.join(", ")
            };
            Err(ControlError::new(
                400,
                format!("unknown query parameter {name}, expected: {expected}"),
            ))
        })
        .collect()
}

fn read_body(request: &mut Request) -> Result<Vec<u8>, ControlError> {
    let is_chunked = request
        .headers()
        .iter()
        .any(|header| header.field.equiv("Transfer-Encoding"));
    let read_limit = match request.body_length() {
        Some(announced_length) => announced_length,
        None if is_chunked => MAXIMUM_BODY_LENGTH + 1,
        None => 0,
    };
    let mut body = Vec::new();
    request
        .as_reader()
        .take(read_limit as u64)
        .read_to_end(&mut body)
        .map_err(|error| ControlError::new(400, format!("body: cannot be read: {error}")))?;
    if body.len() > MAXIMUM_BODY_LENGTH {
        return Err(body_too_large());
    }
    Ok(body)
}

/// Encoded on the worker thread, so that the game does not freeze meanwhile.
fn encode_image(image: &Screenshot) -> Result<Vec<u8>, ControlError> {
    let mut png_file = Vec::new();
    image
        .write_png(&mut png_file)
        .map_err(|error| ControlError::new(500, format!("cannot encode the image: {error}")))?;
    Ok(png_file)
}

fn build_response(result: CommandResult) -> Response<Cursor<Vec<u8>>> {
    let encoded = result.and_then(|output| match output {
        CommandOutput::Image(image) => Ok(("image/png", encode_image(&image)?)),
        output => Ok((
            "application/json",
            format!("{:#}\n", output.into_json()?).into_bytes(),
        )),
    });
    let (status, content_type, body) = match encoded {
        Ok((content_type, body)) => (200, content_type, body),
        Err(error) => {
            let mut description = json!({ "error": error.message });
            if let Some(results) = error.results {
                description["results"] = Value::Array(results);
            }
            (
                error.status,
                "application/json",
                format!("{description:#}\n").into_bytes(),
            )
        }
    };
    let content_type_header =
        Header::from_bytes("Content-Type", content_type).expect("the header is plain ASCII");
    Response::from_data(body)
        .with_status_code(status)
        .with_header(content_type_header)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_local_tools_are_accepted() {
        let is_accepted = |headers: &[(&str, &str)]| {
            let headers: Vec<Header> = headers
                .iter()
                .map(|(field, value)| Header::from_bytes(*field, *value).unwrap())
                .collect();
            check_sender(&headers).is_ok()
        };

        assert!(is_accepted(&[("Host", "localhost:4777")]));
        assert!(is_accepted(&[("host", "127.0.0.1")]));
        assert!(is_accepted(&[
            ("Host", "LOCALHOST:4777"),
            ("Sec-Fetch-Site", "none")
        ]));

        assert!(!is_accepted(&[]));
        assert!(!is_accepted(&[("Host", "attacker.example:4777")]));
        assert!(!is_accepted(&[("Host", "localhost.attacker.example")]));
        assert!(!is_accepted(&[("Host", "127.0.0.1:4777:80")]));
        assert!(!is_accepted(&[
            ("Host", "localhost"),
            ("Host", "attacker.example")
        ]));
        for origin in ["https://attacker.example", "http://localhost:4777", "null"] {
            assert!(!is_accepted(&[("Host", "localhost"), ("Origin", origin)]));
        }
        for site in ["cross-site", "same-site", "same-origin"] {
            assert!(!is_accepted(&[
                ("Host", "localhost"),
                ("sec-fetch-site", site)
            ]));
        }
    }
}
