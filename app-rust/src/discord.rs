// Mostra no Discord o que está tocando ("Ouvindo SolarMusic").
// Conversa com o Discord aberto neste PC, por um canal local do Windows. Não usa senha nem token.
use serde_json::{Value, json};
use std::{fs::{File, OpenOptions}, io::{Read, Write}, sync::{Arc, Condvar, Mutex}, time::{Duration, Instant, SystemTime, UNIX_EPOCH}};
use crate::dados::Agora;

const ID: &str = "1586816140766748785";          // público: é só o nome do app no Discord
#[derive(Default)]
struct Quero { ligado: bool, atividade: Option<Value>, inicio: Option<(String, f64, f64)> }
#[derive(Clone)]
pub struct Discord(Arc<(Mutex<Quero>, Condvar)>);

fn texto(t: &str) -> String {
    let t = t.trim();
    let n = t.chars().count();
    if n > 128 { t.chars().take(127).collect::<String>() + "…" } else if n < 2 { format!("{t}\u{200b}\u{200b}") } else { t.into() }        // o Discord exige 2 letras
}
fn atividade(a: &Agora, ini: f64) -> Value {
    let m = &a.musica;
    let mut v = json!({ "type": 2, "details": texto(&m.title), "state": texto(if m.artist.is_empty() { "YouTube Music" } else { &m.artist }), "timestamps": { "start": ini as u64 },
        "buttons": [{ "label": "Ouvir no YouTube Music", "url": format!("https://music.youtube.com/watch?v={}", m.video_id) }] });
    if m.song_duration > 0. { v["timestamps"]["end"] = json!((ini + m.song_duration * 1000. / a.vel.max(0.25)) as u64); }
    if m.image_src.starts_with("https://") && m.image_src.len() <= 256 { v["assets"] = json!({ "large_image": m.image_src, "large_text": texto(&m.title) }); }
    v
}
fn mandar(f: &mut File, tipo: u32, v: &Value) -> std::io::Result<()> {
    let c = v.to_string().into_bytes();
    let mut b = [tipo.to_le_bytes(), (c.len() as u32).to_le_bytes()].concat();
    b.extend(c);
    f.write_all(&b)
}
fn receber(f: &mut File) -> std::io::Result<(u32, Value)> {
    let mut c = [0; 8];
    f.read_exact(&mut c)?;
    let (tipo, tam) = (u32::from_le_bytes(c[..4].try_into().unwrap()), u32::from_le_bytes(c[4..].try_into().unwrap()) as usize);
    if tam > 1_000_000 { return Err(std::io::ErrorKind::InvalidData.into()); }
    let mut b = vec![0; tam];
    f.read_exact(&mut b)?;
    Ok((tipo, serde_json::from_slice(&b).unwrap_or_default()))
}
/// Manda um pedido e lê até vir a resposta dele
fn pedir(f: &mut File, a: Option<&Value>) -> std::io::Result<()> {
    let n = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos()).to_string();
    mandar(f, 1, &json!({ "cmd": "SET_ACTIVITY", "args": { "pid": std::process::id(), "activity": a }, "nonce": n }))?;
    for _ in 0..20 {
        let (tipo, v) = receber(f)?;
        match tipo { 3 => mandar(f, 4, &v)?, 2 => return Err(std::io::ErrorKind::ConnectionAborted.into()), _ if v["nonce"] == n.as_str() => { if v["evt"] == "ERROR" { eprintln!("[DISCORD] {}", v["data"]["message"]); } return Ok(()); } _ => {} }
    }
    Ok(())
}
fn conectar() -> Option<File> {
    (0..10).find_map(|n| {
        let mut f = OpenOptions::new().read(true).write(true).open(format!(r"\\?\pipe\discord-ipc-{n}")).ok()?;
        mandar(&mut f, 0, &json!({ "v": 1, "client_id": ID })).ok()?;
        let (_, v) = receber(&mut f).ok()?;
        (v["evt"] == "READY").then_some(f)
    })
}
impl Discord {
    pub fn novo() -> Self {
        let d = Self(Default::default());
        let e = d.clone();
        std::thread::Builder::new().name("discord".into()).spawn(move || e.rodar()).expect("thread do discord");
        d
    }
    pub fn ligar(&self, sim: bool) { self.0.0.lock().unwrap().ligado = sim; self.0.1.notify_all(); }
    /// Pausado ou sem música some do perfil
    pub fn mostrar(&self, a: &Agora) {
        let q = &mut *self.0.0.lock().unwrap();
        if !q.ligado { return; }
        let m = &a.musica;
        let nova = if m.title.is_empty() || a.pausado || a.anuncio { q.inicio = None; None } else {
            // o começo é calculado pelo tempo da música; diferença pequena é só atraso de leitura
            let vel = a.vel.max(0.25);
            let c = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0., |d| d.as_secs_f64() * 1000.) - a.tempo * 1000. / vel;
            if !q.inicio.as_ref().is_some_and(|(i, v, x)| *i == m.video_id && *v == vel && (x - c).abs() < 3000.) { q.inicio = Some((m.video_id.clone(), vel, c)); }
            Some(atividade(a, q.inicio.as_ref().unwrap().2))
        };
        if nova != q.atividade { q.atividade = nova; self.0.1.notify_all(); }
    }
    fn rodar(&self) {
        let (mut f, mut enviada, mut tentou): (Option<File>, Option<Option<Value>>, Option<Instant>) = (None, None, None);
        loop {
            let (ligado, quer) = {
                let q = self.0.0.lock().unwrap();
                let pronto = |q: &Quero| !q.ligado && f.is_none() || q.ligado && f.is_some() && enviada.as_ref() == Some(&q.atividade) || q.ligado && f.is_none() && tentou.is_some_and(|t| t.elapsed() < Duration::from_secs(15));
                let espera = Duration::from_secs(if f.is_none() && !q.ligado { 3600 } else { 15 });
                let q = if pronto(&q) { self.0.1.wait_timeout(q, espera).unwrap().0 } else { q };
                (q.ligado, q.atividade.clone())
            };
            if !ligado { if let Some(mut x) = f.take() { let _ = pedir(&mut x, None); } enviada = None; tentou = None; continue; }
            if f.is_none() && tentou.is_none_or(|t| t.elapsed() >= Duration::from_secs(15)) { f = conectar(); enviada = None; tentou = Some(Instant::now()); }
            if let Some(x) = &mut f {
                if enviada.as_ref() != Some(&quer) {
                    if pedir(x, quer.as_ref()).is_ok() { enviada = Some(quer); std::thread::sleep(Duration::from_secs(4)); }       // o Discord aceita umas 5 mudanças a cada 20 s
                    else { f = None; tentou = Some(Instant::now()); }
                }
            }
        }
    }
}
