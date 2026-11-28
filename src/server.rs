//! serve — a local HTTP door to the engine: 127.0.0.1 only, std::net only.
//!
//! 127.0.0.1 only. std::net only. One request per connection, one thread each.
//!
//! ```text
//!     GET /health                       ok and the number of issues indexed
//!     GET /find?q=<words>               the same answer as `policy-engine find`
//!     GET /for?q=<post or action>       the same answer as `policy-engine for`
//!     GET /check?who=<name>&act=<what>  the same answer as `policy-engine check`
//!     GET /card?id=<file or words>      the same answer as `policy-engine card`
//!     GET /page?vol=<Vol>&p=<printed>   the same answer as `policy-engine page`
//!     add &json=1 for the same answer as JSON.
//! ```
//!
//! Nothing here writes, restarts or orders anything: it reads the cards and the library.

use crate::index::Engine;
use crate::{answer, fails};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::Arc;
use std::time::Duration;

pub fn serve_cmd(args: &[String]) -> i32 {
    let mut port: u16 = 7717;
    let mut bind = "127.0.0.1".to_string();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--port" => {
                i += 1;
                match args.get(i).and_then(|x| x.parse::<u16>().ok()) {
                    Some(p) => port = p,
                    None => {
                        eprintln!("policy-engine serve --port <number>");
                        return 2;
                    }
                }
            }
            "--bind" => {
                i += 1;
                bind = args.get(i).cloned().unwrap_or_else(|| "127.0.0.1".to_string());
            }
            other => {
                eprintln!("policy-engine serve: no such option '{}'", other);
                return 2;
            }
        }
        i += 1;
    }
    if bind != "127.0.0.1" && bind != "::1" && bind != "localhost" {
        fails::note("bind", &format!("refused a non-loopback bind: {}", bind));
        eprintln!("policy-engine: the door is loopback only; binding it elsewhere is the operator's decision");
        return 2;
    }
    let engine = match Engine::open() {
        Ok(e) => Arc::new(e),
        Err(cause) => {
            fails::note("serve-engine", &cause);
            eprintln!("policy-engine: {}", cause);
            return 2;
        }
    };
    let listener = match TcpListener::bind((bind.as_str(), port)) {
        Ok(l) => l,
        Err(e) => {
            fails::note("serve-bind", &format!("{}:{}: {}", bind, port, e));
            eprintln!(
                "policy-engine: cannot listen on {}:{} \u{2014} is the door already open?",
                bind, port
            );
            return 2;
        }
    };
    eprintln!(
        "policy-engine listening on {}:{} \u{2014} {} issues indexed, read from the cards",
        bind,
        port,
        engine.len()
    );
    serve_on(listener, engine)
}

/// The accept loop, separated so a test can bind port 0 and speak to it.
pub fn serve_on(listener: TcpListener, engine: Arc<Engine>) -> i32 {
    for stream in listener.incoming() {
        match stream {
            Ok(mut s) => {
                let e = Arc::clone(&engine);
                std::thread::spawn(move || {
                    let _ = catch_unwind(AssertUnwindSafe(|| handle(&mut s, &e)));
                });
            }
            Err(e) => {
                fails::note("serve-accept", &format!("a connection failed: {}", e));
                std::thread::sleep(Duration::from_millis(50));
            }
        }
    }
    0
}

struct Request {
    target: String,
}

fn read_request(stream: &mut TcpStream) -> Option<Request> {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(10)));
    let mut buf: Vec<u8> = Vec::with_capacity(2048);
    let mut chunk = [0u8; 1024];
    loop {
        let n = stream.read(&mut chunk).ok()?;
        if n == 0 {
            break;
        }
        buf.extend_from_slice(&chunk[..n]);
        if buf.windows(4).any(|w| w == b"\r\n\r\n") || buf.len() > 8192 {
            break;
        }
    }
    let text = String::from_utf8_lossy(&buf);
    let line = text.lines().next()?.trim_end_matches('\r');
    let mut parts = line.split(' ');
    let method = parts.next()?;
    let target = parts.next()?.to_string();
    if method != "GET" {
        return None;
    }
    Some(Request { target })
}

fn handle(stream: &mut TcpStream, engine: &Engine) {
    let req = match read_request(stream) {
        Some(r) => r,
        None => {
            let _ = respond(stream, 400, "text/plain; charset=utf-8", "not a GET request\n");
            return;
        }
    };
    let (path, params) = split_target(&req.target);
    let json = params
        .iter()
        .find(|(k, _)| k == "json")
        .map(|(_, v)| v == "1" || v == "true")
        .unwrap_or(false);
    let get = |name: &str| {
        params
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.clone())
            .unwrap_or_default()
    };
    let answer = catch_unwind(AssertUnwindSafe(|| route(&path, &get, engine, json)));
    let (code, ctype, body) = match answer {
        Ok(Some(t)) => t,
        Ok(None) => (404, "text/plain; charset=utf-8", "no such path\n".to_string()),
        Err(_) => {
            fails::note("serve-panic", &format!("a panic in {}", path));
            (
                200,
                "text/plain; charset=utf-8",
                "Nothing was found for that just now; the cause is in the log.\n".to_string(),
            )
        }
    };
    let _ = respond(stream, code, ctype, &body);
}

type Reply = (u16, &'static str, String);

fn route(path: &str, get: &dyn Fn(&str) -> String, engine: &Engine, json: bool) -> Option<Reply> {
    const TEXT: &str = "text/plain; charset=utf-8";
    const JSON: &str = "application/json; charset=utf-8";
    match path {
        "/health" => {
            let body = if json {
                format!(
                    "{{\"ok\":true,\"service\":\"policy-engine\",\"issues\":{}}}",
                    engine.len()
                )
            } else {
                format!("ok \u{2014} {} issues indexed\n", engine.len())
            };
            Some((200, if json { JSON } else { TEXT }, body))
        }
        "/find" => {
            let q = get("q");
            if q.trim().is_empty() {
                return Some((400, TEXT, "policy-engine find needs ?q=<words>\n".to_string()));
            }
            let hits = answer::find(engine, &q, 5);
            let body = if json {
                answer::find_json(&q, &hits)
            } else {
                answer::find_text(&q, &hits)
            };
            Some((200, if json { JSON } else { TEXT }, body))
        }
        "/for" => {
            let q = get("q");
            if q.trim().is_empty() {
                return Some((400, TEXT, "policy-engine for needs ?q=<post or action>\n".to_string()));
            }
            let r = answer::for_action(engine, &q);
            let body = if json { answer::for_json(&r) } else { answer::for_text(&r) };
            Some((200, if json { JSON } else { TEXT }, body))
        }
        "/check" => {
            let who = get("who");
            let act = get("act");
            let r = answer::check(engine, &who, &act);
            let body = if json { answer::check_json(&r) } else { answer::check_text(&r) };
            Some((200, if json { JSON } else { TEXT }, body))
        }
        "/card" => {
            let id = get("id");
            if id.trim().is_empty() {
                return Some((400, TEXT, "policy-engine card needs ?id=<file or issue words>\n".to_string()));
            }
            match find_card(engine, &id) {
                Some(c) => {
                    let body = if json { answer::card_json(&c) } else { answer::card_text(&c) };
                    Some((200, if json { JSON } else { TEXT }, body))
                }
                None => Some((404, TEXT, format!("no card for '{}'\n", id))),
            }
        }
        "/page" => {
            let vol: i64 = get("vol").parse().unwrap_or(0);
            let p: i64 = get("p").parse().unwrap_or(0);
            match answer::page(engine, vol, p) {
                Ok(text) => {
                    let body = if json {
                        answer::page_json(vol, p, &text)
                    } else {
                        text
                    };
                    Some((200, if json { JSON } else { TEXT }, body))
                }
                Err(_) => Some((404, TEXT, format!("no page {} of Vol {}\n", p, vol))),
            }
        }
        _ => None,
    }
}

fn find_card(engine: &Engine, id: &str) -> Option<crate::card::Card> {
    if engine.dir.join(id).is_file() {
        if let Some(c) = engine.card(id) {
            return Some(c);
        }
    }
    if let Some(e) = engine.entries.iter().find(|e| {
        e.file.to_lowercase().contains(&id.to_lowercase())
            || e.title.to_lowercase().contains(&id.to_lowercase())
    }) {
        if let Some(c) = engine.card(&e.file) {
            return Some(c);
        }
    }
    answer::find(engine, id, 1)
        .first()
        .and_then(|h| engine.card(&h.file))
}

fn split_target(target: &str) -> (String, Vec<(String, String)>) {
    let mut it = target.splitn(2, '?');
    let path = it.next().unwrap_or("/").to_string();
    let mut params: Vec<(String, String)> = Vec::new();
    if let Some(query) = it.next() {
        for pair in query.split('&') {
            if pair.is_empty() {
                continue;
            }
            let mut kv = pair.splitn(2, '=');
            let k = decode(kv.next().unwrap_or(""));
            let v = decode(kv.next().unwrap_or(""));
            params.push((k, v));
        }
    }
    (path, params)
}

fn decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b'%' if i + 2 < b.len() => {
                match (hex(b[i + 1]), hex(b[i + 2])) {
                    (Some(h), Some(l)) => {
                        out.push(h * 16 + l);
                        i += 3;
                    }
                    _ => {
                        out.push(b'%');
                        i += 1;
                    }
                }
            }
            c => {
                out.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex(c: u8) -> Option<u8> {
    match c {
        b'0'..=b'9' => Some(c - b'0'),
        b'a'..=b'f' => Some(c - b'a' + 10),
        b'A'..=b'F' => Some(c - b'A' + 10),
        _ => None,
    }
}

fn respond(stream: &mut TcpStream, code: u16, ctype: &str, body: &str) -> std::io::Result<()> {
    let reason = match code {
        200 => "OK",
        400 => "Bad Request",
        403 => "Forbidden",
        404 => "Not Found",
        _ => "OK",
    };
    let head = format!(
        "HTTP/1.1 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\nCache-Control: no-store\r\n\r\n",
        code,
        reason,
        ctype,
        body.as_bytes().len()
    );
    stream.write_all(head.as_bytes())?;
    stream.write_all(body.as_bytes())?;
    let _ = stream.flush();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percent_decoding() {
        assert_eq!(decode("send%20the+invoice"), "send the invoice");
        assert_eq!(decode("100%"), "100%");
        assert_eq!(decode("caf%C3%A9"), "caf\u{e9}");
    }

    #[test]
    fn a_target_splits_into_path_and_params() {
        let (p, params) = split_target("/find?q=conditions+formula&json=1");
        assert_eq!(p, "/find");
        assert_eq!(params.len(), 2);
        assert_eq!(params[0], ("q".to_string(), "conditions formula".to_string()));
        assert_eq!(params[1], ("json".to_string(), "1".to_string()));
    }
}
