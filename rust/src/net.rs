//! Client HTTP/1.1 minimal, bloquant et annulable.
//!
//! Il remplace une pile asynchrone complète : une requête = un petit thread qui
//! disparaît à la fin. Les sockets sont non bloquants, ce qui permet d'arrêter
//! une génération à tout moment et de libérer le serveur aussitôt.

use std::io::{self, BufRead, BufReader, ErrorKind, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

const CONNECT: Duration = Duration::from_secs(10);
const POLL: Duration = Duration::from_millis(8);
const MAX_LINE: u64 = 16 * 1024 * 1024;

#[derive(Clone, Debug, Default)]
pub struct Cancel(Arc<AtomicBool>);

impl Cancel {
    pub fn cancel(&self) {
        self.0.store(true, Ordering::Relaxed);
    }
    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

struct Url<'a> {
    https: bool,
    host: &'a str,
    port: u16,
    authority: &'a str,
    path: &'a str,
}

fn parse(url: &str) -> io::Result<Url<'_>> {
    let bad = |why: &str| io::Error::new(ErrorKind::InvalidInput, format!("adresse invalide ({why})"));
    if url.bytes().any(|b| b <= b' ' || b == 0x7f) {
        return Err(bad("espace interdit"));
    }
    let (scheme, rest) = url.split_once("://").ok_or_else(|| bad("http:// ou https:// attendu"))?;
    let https = match scheme.to_ascii_lowercase().as_str() {
        "http" => false,
        "https" => true,
        _ => return Err(bad("http:// ou https:// attendu")),
    };
    let rest = rest.split('#').next().unwrap_or_default();
    let cut = rest.find(['/', '?']).unwrap_or(rest.len());
    let (authority, path) = rest.split_at(cut);
    let default = if https { 443 } else { 80 };
    let (host, port) = if let Some(v6) = authority.strip_prefix('[') {
        let (host, tail) = v6.split_once(']').ok_or_else(|| bad("IPv6"))?;
        (host, tail.strip_prefix(':'))
    } else {
        match authority.split_once(':') {
            Some((host, port)) => (host, Some(port)),
            None => (authority, None),
        }
    };
    let port = match port {
        Some(port) => port.parse().map_err(|_| bad("port"))?,
        None => default,
    };
    if host.is_empty() || authority.contains('@') {
        return Err(bad("hôte"));
    }
    Ok(Url { https, host, port, authority, path })
}

/// Socket non bloquant qui surveille l'annulation et le délai.
#[derive(Debug)]
struct Socket {
    tcp: TcpStream,
    cancel: Cancel,
    deadline: Instant,
}

impl Socket {
    fn wait<T>(&mut self, mut op: impl FnMut(&mut TcpStream) -> io::Result<T>) -> io::Result<T> {
        loop {
            if self.cancel.is_cancelled() {
                return Err(io::Error::other("génération arrêtée"));
            }
            match op(&mut self.tcp) {
                Err(err) if err.kind() == ErrorKind::WouldBlock => {
                    if Instant::now() >= self.deadline {
                        return Err(io::Error::new(ErrorKind::TimedOut, "le serveur ne répond pas"));
                    }
                    std::thread::sleep(POLL);
                }
                Err(err) if err.kind() == ErrorKind::Interrupted => {}
                other => return other,
            }
        }
    }
}

impl Read for Socket {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.wait(|tcp| tcp.read(buf))
    }
}

impl Write for Socket {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.wait(|tcp| tcp.write(buf))
    }
    fn flush(&mut self) -> io::Result<()> {
        self.wait(|tcp| tcp.flush())
    }
}

trait Stream: Read + Write {}
impl<T: Read + Write> Stream for T {}

fn connect(url: &Url, cancel: &Cancel, timeout: Duration) -> io::Result<Box<dyn Stream>> {
    let deadline = Instant::now() + timeout;
    let mut last = io::Error::new(ErrorKind::NotFound, "hôte introuvable");
    let addresses = (url.host, url.port)
        .to_socket_addrs()
        .map_err(|_| io::Error::new(ErrorKind::NotFound, format!("connexion impossible : hôte {} introuvable", url.host)))?;
    for address in addresses {
        match TcpStream::connect_timeout(&address, CONNECT.min(timeout)) {
            Ok(tcp) => {
                tcp.set_nodelay(true)?;
                tcp.set_nonblocking(true)?;
                let socket = Socket { tcp, cancel: cancel.clone(), deadline };
                if !url.https {
                    return Ok(Box::new(socket));
                }
                let tls = native_tls::TlsConnector::new().map_err(io::Error::other)?;
                return match tls.connect(url.host, socket) {
                    Ok(stream) => Ok(Box::new(stream)),
                    Err(err) => Err(io::Error::other(format!("connexion TLS refusée ({err})"))),
                };
            }
            Err(err) => last = err,
        }
    }
    let why = match last.kind() {
        ErrorKind::ConnectionRefused => "refusée, le serveur est-il lancé ?".to_owned(),
        ErrorKind::TimedOut => "délai dépassé".to_owned(),
        _ => last.to_string(),
    };
    Err(io::Error::new(last.kind(), format!("connexion impossible : {why}")))
}

enum Framing {
    /// Octets restants du bloc en cours ; `None` avant le premier bloc.
    Chunked(Option<u64>),
    Length(u64),
    UntilClose,
    Done,
}

pub struct Response {
    pub status: u16,
    location: Option<String>,
    framing: Framing,
    stream: BufReader<Box<dyn Stream>>,
}

impl Read for Response {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        let left = match &mut self.framing {
            Framing::Done => return Ok(0),
            Framing::UntilClose => return self.stream.read(buf),
            Framing::Length(left) => left,
            Framing::Chunked(state) => {
                if !matches!(state, Some(1..)) {
                    let mut line = String::new();
                    if state.is_some() {
                        self.stream.read_line(&mut line)?; // fin du bloc précédent
                        line.clear();
                    }
                    (&mut self.stream).take(1024).read_line(&mut line)?;
                    let size = line.split(';').next().unwrap_or_default().trim();
                    *state = Some(u64::from_str_radix(size, 16).map_err(|_| interrupted())?);
                }
                state.as_mut().unwrap()
            }
        };
        if *left == 0 {
            self.framing = Framing::Done;
            return Ok(0);
        }
        let max = buf.len().min(usize::try_from(*left).unwrap_or(usize::MAX));
        let read = self.stream.read(&mut buf[..max])?;
        if read == 0 {
            return Err(interrupted());
        }
        *left -= read as u64;
        Ok(read)
    }
}

fn interrupted() -> io::Error {
    io::Error::new(ErrorKind::UnexpectedEof, "connexion interrompue par le serveur")
}

impl Response {
    pub fn ok(&self) -> bool {
        (200..300).contains(&self.status)
    }

    pub fn text(self) -> io::Result<String> {
        let mut bytes = Vec::new();
        self.take(MAX_LINE).read_to_end(&mut bytes)?;
        Ok(String::from_utf8_lossy(&bytes).into_owned())
    }
}

fn header_line(stream: &mut impl BufRead) -> io::Result<String> {
    let mut line = Vec::new();
    stream.take(64 * 1024).read_until(b'\n', &mut line)?;
    if line.is_empty() {
        return Err(interrupted());
    }
    Ok(String::from_utf8_lossy(&line).trim_end().to_owned())
}

/// Envoie une requête et rend la réponse dès que les en-têtes sont lus.
pub fn request(
    url: &str,
    headers: &[(&str, &str)],
    body: Option<&[u8]>,
    timeout: Duration,
    cancel: &Cancel,
) -> io::Result<Response> {
    let mut target = url.to_owned();
    for hop in 0..6 {
        let response = single(&target, if hop == 0 { headers } else { &[] }, body, timeout, cancel)?;
        let Some(next) = response.location.as_ref().filter(|_| body.is_none() && (300..400).contains(&response.status))
        else {
            return Ok(response);
        };
        let from = parse(&target)?;
        let next = if next.starts_with('/') {
            format!("{}://{}{}", if from.https { "https" } else { "http" }, from.authority, next)
        } else {
            next.clone()
        };
        if from.https && !parse(&next)?.https {
            return Err(io::Error::other("redirection non sécurisée refusée"));
        }
        target = next;
    }
    Err(io::Error::other("trop de redirections"))
}

fn single(
    url: &str,
    headers: &[(&str, &str)],
    body: Option<&[u8]>,
    timeout: Duration,
    cancel: &Cancel,
) -> io::Result<Response> {
    let url = parse(url)?;
    let mut head = format!(
        "{} {}{} HTTP/1.1\r\nHost: {}\r\nConnection: close\r\nUser-Agent: Allium/{}\r\n",
        if body.is_some() { "POST" } else { "GET" },
        if url.path.starts_with('/') { "" } else { "/" },
        url.path,
        url.authority,
        env!("CARGO_PKG_VERSION"),
    );
    for (name, value) in headers {
        if value.bytes().any(|b| b < b' ' || b == 0x7f) {
            return Err(io::Error::new(ErrorKind::InvalidInput, "la clé API contient un caractère interdit"));
        }
        head.push_str(&format!("{name}: {value}\r\n"));
    }
    if let Some(body) = body {
        // Le serveur exige un Content-Length.
        head.push_str(&format!("Content-Type: application/json; charset=utf-8\r\nContent-Length: {}\r\n", body.len()));
    }
    head.push_str("\r\n");

    let mut stream = connect(&url, cancel, timeout)?;
    stream.write_all(head.as_bytes())?;
    stream.write_all(body.unwrap_or_default())?;
    stream.flush()?;

    let mut stream = BufReader::with_capacity(4096, stream);
    loop {
        let line = header_line(&mut stream)?;
        let status: u16 = line
            .strip_prefix("HTTP/")
            .and_then(|line| line.split_whitespace().nth(1))
            .and_then(|code| code.parse().ok())
            .ok_or_else(|| io::Error::new(ErrorKind::InvalidData, "réponse inattendue du serveur"))?;
        let mut framing = Framing::UntilClose;
        let mut location = None;
        loop {
            let line = header_line(&mut stream)?;
            if line.is_empty() {
                break;
            }
            let Some((name, value)) = line.split_once(':') else { continue };
            let value = value.trim();
            if name.eq_ignore_ascii_case("transfer-encoding") && value.to_ascii_lowercase().contains("chunked") {
                framing = Framing::Chunked(None);
            } else if name.eq_ignore_ascii_case("content-length") && matches!(framing, Framing::UntilClose) {
                framing = value.parse().map_or(Framing::UntilClose, Framing::Length);
            } else if name.eq_ignore_ascii_case("location") {
                location = Some(value.to_owned());
            }
        }
        if (100..200).contains(&status) {
            continue;
        }
        if status == 204 || status == 304 {
            framing = Framing::Done;
        }
        return Ok(Response { status, location, framing, stream });
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::net::TcpListener;

    /// Serveur jetable : une réponse brute par connexion.
    pub fn serve(replies: Vec<&'static str>) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            for reply in replies {
                let (mut tcp, _) = listener.accept().unwrap();
                let mut reader = BufReader::new(tcp.try_clone().unwrap());
                let mut length = 0;
                loop {
                    let mut line = String::new();
                    reader.read_line(&mut line).unwrap();
                    if let Some(value) = line.strip_prefix("Content-Length: ") {
                        length = value.trim().parse().unwrap();
                    }
                    if line.trim().is_empty() {
                        break;
                    }
                }
                reader.read_exact(&mut vec![0; length]).unwrap();
                // Coupé en petits morceaux pour vérifier les lectures partielles.
                for piece in reply.as_bytes().chunks(7) {
                    tcp.write_all(piece).unwrap();
                    tcp.flush().unwrap();
                }
            }
        });
        url
    }

    fn get(url: &str) -> io::Result<Response> {
        request(url, &[], None, Duration::from_secs(5), &Cancel::default())
    }

    #[test]
    fn urls() {
        let url = parse("https://[::1]:8443/v1?x=1#y").unwrap();
        assert_eq!((url.https, url.host, url.port, url.path), (true, "::1", 8443, "/v1?x=1"));
        assert_eq!(parse("http://localhost").unwrap().port, 80);
        for bad in ["", "localhost:80", "ftp://a", "http://", "http://a b/", "http://a\r\nX: y", "http://u@h/", "http://h:99999/"] {
            assert!(parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn chunked_and_length() {
        let url = serve(vec![
            "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n5\r\nhello\r\n6;x=y\r\n world\r\n0\r\n\r\n",
            "HTTP/1.1 200 OK\r\nContent-Length: 4\r\n\r\nabcdEXTRA",
            "HTTP/1.1 200 OK\r\nContent-Length: 40\r\n\r\ncourt",
            "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n5\r\nhello\r\n",
        ]);
        assert_eq!(get(&url).unwrap().text().unwrap(), "hello world");
        assert_eq!(get(&url).unwrap().text().unwrap(), "abcd");
        assert!(get(&url).unwrap().text().is_err());
        assert!(get(&url).unwrap().text().is_err());
    }

    #[test]
    fn redirects() {
        let url = serve(vec![
            "HTTP/1.1 302 Found\r\nLocation: /ailleurs\r\nContent-Length: 0\r\n\r\n",
            "HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok",
        ]);
        assert_eq!(get(&url).unwrap().text().unwrap(), "ok");
    }

    #[test]
    fn cancel_unblocks() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let cancel = Cancel::default();
        let other = cancel.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(100));
            other.cancel();
        });
        let start = Instant::now();
        assert!(request(&url, &[], None, Duration::from_secs(30), &cancel).is_err());
        assert!(start.elapsed() < Duration::from_secs(2));
    }
}
