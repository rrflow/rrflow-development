//! Serves the panels on a loopback port. Every request renders the page again from the
//! files, so a run saved a moment ago shows on the next reload.

use crate::error::{Error, Result};
use std::io::{BufRead, BufReader, Write};
use std::net::{SocketAddr, TcpListener};

/// Listens on `127.0.0.1:<port>` until the process is stopped. `render` makes the page.
pub fn serve(
    port: u16,
    render: &dyn Fn() -> Result<String>,
    announce: &dyn Fn(&str),
) -> Result<()> {
    let address = SocketAddr::from(([127, 0, 0, 1], port));
    let listener = TcpListener::bind(address).map_err(|error| Error::io(address, error))?;
    announce(&format!("panels at http://{address}/ (Ctrl-C stops)"));
    for stream in listener.incoming() {
        let Ok(mut stream) = stream else { continue };
        let mut request_line = String::new();
        let mut reader = BufReader::new(&stream);
        if reader.read_line(&mut request_line).is_err() {
            continue;
        }
        loop {
            let mut header = String::new();
            match reader.read_line(&mut header) {
                Ok(0) | Err(_) => break,
                Ok(_) if header == "\r\n" || header == "\n" => break,
                Ok(_) => {}
            }
        }
        let path = request_line.split_whitespace().nth(1).unwrap_or("/");
        let (status, kind, body) = match path {
            "/" | "/index.html" => match render() {
                Ok(page) => ("200 OK", "text/html; charset=utf-8", page),
                Err(error) => (
                    "500 Internal Server Error",
                    "text/plain; charset=utf-8",
                    error.to_string(),
                ),
            },
            _ => (
                "404 Not Found",
                "text/plain; charset=utf-8",
                "not found\n".to_string(),
            ),
        };
        let _ = write!(
            stream,
            "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
    }
    Ok(())
}
