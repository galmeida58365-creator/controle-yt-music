// A API que o celular e o Nintendo Switch usam, com as mesmas rotas do SolarMusic antigo.
use crate::{app::App, dados::Musica};
use serde_json::{Value, json};
use std::{io::Read, net::{IpAddr, Ipv4Addr, UdpSocket}, sync::Arc, time::Duration};
use tiny_http::{Header, Method, Request, Response, Server};

const PAGINA: &str = include_str!("../pagina/celular.html");
const COMANDOS: [&str; 12] = ["toggle-play", "play", "pause", "next", "previous", "volume", "toggle-mute", "seek-to", "shuffle", "switch-repeat", "like", "dislike"];

/// O IP deste PC na rede de casa. Não manda nada: só pergunta ao Windows por onde sairia.
pub fn meu_ip() -> Ipv4Addr {
    let por = |d: &str| { let s = UdpSocket::bind("0.0.0.0:0").ok()?; s.connect((d, 9)).ok()?; match s.local_addr().ok()?.ip() { IpAddr::V4(i) if i.is_private() => Some(i), _ => None } };
    ["192.168.0.1", "1.1.1.1", "10.0.0.1"].iter().filter_map(|d| por(d)).next().unwrap_or(Ipv4Addr::LOCALHOST)
}
pub fn decodificar(t: &str) -> String {
    let (b, mut r, mut i) = (t.as_bytes(), vec![], 0);
    while i < b.len() {
        match b[i] { b'%' if i + 2 < b.len() + 0 && t.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok()).is_some() => { r.push(u8::from_str_radix(&t[i + 1..i + 3], 16).unwrap()); i += 2; } b'+' => r.push(b' '), c => r.push(c) }
        i += 1;
    }
    String::from_utf8_lossy(&r).into_owned()
}
fn campo(q: &str, k: &str) -> String { q.split('&').find_map(|p| p.split_once('=').filter(|x| x.0 == k).map(|x| decodificar(x.1))).unwrap_or_default() }
fn cabecalho(r: &Request, k: &'static str) -> String { r.headers().iter().find(|h| h.field.equiv(k)).map(|h| h.value.as_str().to_ascii_lowercase()).unwrap_or_default() }

/// Aceita só quem chama pelo IP ou nome deste PC. Um site aberto em outro navegador não consegue mandar comandos.
fn permitido(host: &str, origem: &str, pc: &str) -> bool {
    let nome = host.rsplit_once(':').filter(|x| x.1.chars().all(|c| c.is_ascii_digit())).map_or(host, |x| x.0);
    (nome.parse::<Ipv4Addr>().is_ok() || nome == "localhost" || (!pc.is_empty() && nome == pc)) && (origem.is_empty() || origem == format!("http://{host}"))
}
fn id_ok(v: &Value) -> Option<String> { v.as_str().filter(|s| (6..=20).contains(&s.len()) && s.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_')).map(Into::into) }

fn get(a: &Arc<App>, rota: &str, q: &str) -> Option<Result<Value, String>> {
    let p = |nome: &str, args: Value, padrao: Value| Ok(a.motor.player(nome, args).unwrap_or(padrao));       // página ainda carregando
    Some(match rota {
        "/api/ping" => Ok(json!({ "app": "controle-yt-music", "versao": 1, "rust": true })),
        "/api/state" => p("musica", json!([]), json!({})),
        "/api/queue" => p("fila", json!([]), json!([])),
        "/api/volume" => p("volume", json!([]), json!({ "volume": 50, "isMuted": false })),
        "/api/repeat" => p("repetir", json!([]), json!({ "mode": null })),
        "/api/shuffle" => p("aleatorio", json!([]), json!({ "state": null })),
        "/api/lyrics" => a.motor.player("musica", json!([])).and_then(|v| serde_json::from_value::<Musica>(v).map_err(|e| e.to_string())).and_then(|m| {
            if m.title.is_empty() { return Ok(json!({ "title": "", "lyrics": null, "videoId": null })); }
            let l = a.letras.buscar(&m, &a.motor).unwrap_or_default();
            Ok(json!({ "title": m.title, "artist": m.artist, "videoId": m.video_id, "lyrics": if l.texto.is_empty() { Value::Null } else { json!(l.texto) }, "source": if l.fonte.is_empty() { Value::Null } else { json!(l.fonte) }, "letrasUrl": l.link }))
        }),
        "/api/playlists" => p("playlists", json!([]), json!({ "auth": false, "playlists": [], "erro": "Não consegui carregar as playlists. Confira se o SolarMusic está aberto no PC." })),
        "/api/playlist-tracks" => { let id: String = campo(q, "id").chars().take(100).collect(); if id.is_empty() { Ok(json!([])) } else { a.motor.player("faixas", json!([id])) } }
        "/api/search" => { let t: String = campo(q, "q").trim().chars().take(200).collect(); if t.is_empty() { Ok(json!([])) } else { a.motor.player("buscar", json!([t])) } }
        _ => return None,
    })
}
fn post(a: &Arc<App>, rota: &str, d: &Value) -> Option<Result<bool, String>> {
    let p = |nome: &str, args: Value| a.motor.player(nome, args).map(|v| v != false);
    let toca = || a.vai_tocar();
    Some(match rota {
        "/api/command" => match d["endpoint"].as_str().filter(|e| COMANDOS.contains(e)) { Some(e) => { if ["toggle-play", "play", "next", "previous"].contains(&e) { toca(); } p("comando", json!([e, if d["data"].is_object() { d["data"].clone() } else { json!({}) }])) } None => Ok(false) },
        "/api/play" => match id_ok(&d["videoId"]) { Some(i) => { toca(); p("tocar", json!([i])) } None => Ok(false) },
        "/api/add-queue" => match id_ok(&d["videoId"]) { Some(i) => { toca(); p("adicionar", json!([i])) } None => Ok(false) },
        "/api/queue-jump" => match d["index"].as_u64() { Some(i) => { toca(); p("pular", json!([i])) } None => Ok(false) },
        "/api/queue-remove" => match d["index"].as_u64() { Some(i) => p("tirar", json!([i])), None => Ok(false) },
        "/api/lyrics-save" => { let s = |k: &str| d[k].as_str().unwrap_or("").to_string(); let ok = !s("title").is_empty() && a.letras.salvar(&s("videoId"), &s("artist"), &s("title"), &s("lyrics")); if ok { a.letra_de_novo(); } Ok(ok) }
        _ => return None,
    })
}

fn atender(a: &Arc<App>, mut r: Request, pc: &str) {
    let manda = |r: Request, cod: u16, tipo: &str, corpo: Vec<u8>| {
        let h = |k: &str, v: &str| Header::from_bytes(k, v).unwrap();
        let _ = r.respond(Response::from_data(corpo).with_status_code(cod).with_header(h("Content-Type", tipo)).with_header(h("Cache-Control", "no-store")).with_header(h("X-Content-Type-Options", "nosniff")));
    };
    let json_ = |r: Request, cod: u16, v: Value| manda(r, cod, "application/json; charset=utf-8", v.to_string().into_bytes());
    if !permitido(&cabecalho(&r, "host"), &cabecalho(&r, "origin"), pc) { return json_(r, 403, json!({ "status": "error" })); }
    let url = r.url().to_string();
    let (rota, q) = url.split_once('?').unwrap_or((&url, ""));
    match r.method() {
        Method::Get | Method::Head => {
            if rota == "/" { return manda(r, 200, "text/html; charset=utf-8", PAGINA.into()); }
            if rota == "/api/capa" { return match a.capas.pegar(&campo(q, "u"), campo(q, "t").parse().unwrap_or(160)) { Some(c) => manda(r, 200, &c.1, c.0.clone()), None => json_(r, 404, json!({ "status": "error" })) }; }
            match get(a, rota, q) { Some(Ok(v)) => json_(r, 200, v), Some(Err(e)) => { eprintln!("[API] {rota}: {e}"); json_(r, 500, json!({ "status": "error", "message": "O player não respondeu." })) } None => json_(r, 404, json!({ "status": "error" })) }
        }
        Method::Post => {
            let mut t = vec![];
            if r.body_length().is_some_and(|n| n > 200_000) || r.as_reader().take(200_001).read_to_end(&mut t).is_err() || t.len() > 200_000 { return json_(r, 413, json!({ "status": "error" })); }
            let d: Value = if t.is_empty() { json!({}) } else { match serde_json::from_slice(&t) { Ok(v) => v, Err(_) => return json_(r, 400, json!({ "status": "error" })) } };
            // só deste PC: abrir de novo mostra a janela; o instalador pede para fechar
            if rota == "/api/janela" {
                if !r.remote_addr().is_some_and(|x| x.ip().is_loopback()) { return json_(r, 403, json!({ "status": "error" })); }
                let sair = d["acao"] == "sair";
                json_(r, 200, json!({ "status": "success" }));
                return crate::janela::pedir(if sair { crate::janela::Pedido::Sair } else { crate::janela::Pedido::Mostrar });
            }
            match post(a, rota, &d) { Some(Ok(true)) => json_(r, 200, json!({ "status": "success" })), Some(x) => { if let Err(e) = x { eprintln!("[API] {rota}: {e}"); } json_(r, 500, json!({ "status": "error" })) } None => json_(r, 404, json!({ "status": "error" })) }
        }
        _ => json_(r, 405, json!({ "status": "error" })),
    }
}

/// Se já tem um SolarMusic em Rust aberto neste PC, entrega o pedido para ele
pub fn ja_aberto(porta: u16, acao: &str) -> bool {
    let rede: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(Duration::from_millis(1200))).build().into();
    [porta, porta + 1].iter().any(|p| {
        let Ok(mut r) = rede.get(format!("http://127.0.0.1:{p}/api/ping")).call() else { return false };
        r.body_mut().read_json::<Value>().is_ok_and(|v| v["rust"] == true) && rede.post(format!("http://127.0.0.1:{p}/api/janela")).send_json(json!({ "acao": acao })).is_ok()
    })
}

pub fn ligar(a: &Arc<App>, porta: u16) {
    // se o SolarMusic antigo estiver aberto na porta 5000, usa a 5001
    let Some((s, p)) = [porta, porta + 1].iter().find_map(|p| Server::http(("0.0.0.0", *p)).ok().map(|s| (Arc::new(s), *p))) else {
        a.endereco.lock().unwrap().erro = format!("Outros programas já estão usando as portas {porta} e {}. Feche o SolarMusic antigo ou o iniciar_servidor.bat e abra este app de novo.", porta + 1);
        return;
    };
    let pc = std::env::var("COMPUTERNAME").unwrap_or_default().to_ascii_lowercase();
    for _ in 0..6 { let (a, s, pc) = (a.clone(), s.clone(), pc.clone()); std::thread::spawn(move || while let Ok(r) = s.recv() { atender(&a, r, &pc); }); }
    // o IP pode mudar com o app aberto
    let a = a.clone();
    std::thread::spawn(move || loop {
        let u = format!("http://{}:{p}", meu_ip());
        { let mut e = a.endereco.lock().unwrap(); if e.url != u { e.url = u; a.redesenhar(); } }
        std::thread::sleep(Duration::from_secs(10));
    });
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test]
    fn quem_pode_chamar() {
        for (h, o) in [("192.168.0.9:5000", ""), ("localhost:5000", "http://localhost:5000"), ("meupc:5000", ""), ("127.0.0.1", "")] { assert!(permitido(h, o, "meupc"), "{h}"); }
        for (h, o) in [("mal.com", ""), ("192.168.0.9:5000", "http://mal.com"), ("192.168.0.9:5000", "null"), ("", ""), ("192.168.0.9.mal.com:5000", "")] { assert!(!permitido(h, o, "meupc"), "{h} {o}"); }
    }
    #[test]
    fn enderecos() { assert_eq!(campo("q=rosa+do%20tempo%C3%A9&t=3", "q"), "rosa do tempoé"); assert_eq!(decodificar("%zz%4"), "%zz%4"); assert!(id_ok(&json!("uJfpkZ-7PtI")).is_some()); assert!(id_ok(&json!("a\"b;c()")).is_none()); }
}
