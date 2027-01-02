// Testes: roda uma lista de pedidos na página, sem som e sem mostrar janela, e grava as respostas num arquivo.
// Cada linha do roteiro: {"o":"__paginas","f":"pagina","a":["FEmusic_home"],"e":500,"max":3000} ; "e" = espera antes, em ms
use crate::motor::Motor;
use serde_json::{Value, json};
use std::{fmt::Write, path::Path, time::{Duration, Instant}};

pub fn rodar(arquivo: &str, dados: &Path) {
    let t = Instant::now();
    let passos: Vec<Value> = std::fs::read_to_string(arquivo).expect("roteiro").lines().filter(|l| l.starts_with('{')).map(|l| serde_json::from_str(l).expect(l)).collect();
    let m = Motor::iniciar(dados.join("site"), false, true);
    while m.chamar("__controle", "fila", json!([]), Duration::from_secs(3)).is_err() && t.elapsed().as_secs() < 15 { std::thread::sleep(Duration::from_millis(100)); }
    let mut saida = format!("pronto em {:.1}s\n", t.elapsed().as_secs_f32());
    for p in passos {
        std::thread::sleep(Duration::from_millis(p["e"].as_u64().unwrap_or(0)));
        if let Some(s) = p["descansar"].as_bool() { m.descansar(s); continue; }
        let i = Instant::now();
        let r = m.chamar(p["o"].as_str().unwrap_or("__paginas"), p["f"].as_str().unwrap_or("estado"), p.get("a").cloned().unwrap_or(json!([])), Duration::from_secs(20));
        let r = match r { Ok(v) => v.to_string(), Err(e) => format!("ERRO {e}") };
        let _ = writeln!(saida, "## {:.1}s {} {} ({} ms, {} letras)\n{}", t.elapsed().as_secs_f32(), p["f"], p["a"], i.elapsed().as_millis(), r.len(), r.chars().take(p["max"].as_u64().unwrap_or(900) as usize).collect::<String>());
        let _ = std::fs::write(format!("{arquivo}.txt"), &saida);
    }
    m.sair();
    for _ in 0..30 { if !m.vivo.load(std::sync::atomic::Ordering::SeqCst) { break; } std::thread::sleep(Duration::from_millis(100)); }
    saida.push_str("FIM\n");
    let _ = std::fs::write(format!("{arquivo}.txt"), &saida);
}

// ---------------------------------------------------------------- fotos da janela, sem ela aparecer
// "--fotos roteiro.jsonl": cada linha é um passo: {"e":800,"ir":["FEmusic_home",""],"painel":"fila","clique":[10,20],"foto":"a.png"}
use crate::tela::{Onde, Tela};
use eframe::egui::*;
macro_rules! diz { ($($a:tt)*) => {{ let t = format!($($a)*); println!("{t}"); if let Some(f) = ARQ.get() { use std::io::Write as _; if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(f) { let _ = writeln!(f, "{t}"); } } }}; }
static ARQ: std::sync::OnceLock<String> = std::sync::OnceLock::new();
pub struct Teste { passos: std::collections::VecDeque<Value>, quando: Instant, eventos: Vec<Event>, inicio: Instant }
impl Teste {
    pub fn ler() -> Option<Self> {
        let a: Vec<String> = std::env::args().collect();
        let f = a.iter().position(|x| x == "--fotos").and_then(|i| a.get(i + 1))?;
        let _ = ARQ.set(format!("{f}.txt"));
        let _ = std::fs::remove_file(format!("{f}.txt"));
        Some(Self { passos: std::fs::read_to_string(f).ok()?.lines().filter(|l| l.starts_with('{')).map(|l| serde_json::from_str(l).expect(l)).collect(), quando: Instant::now(), eventos: vec![], inicio: Instant::now() })
    }
    pub fn entrada(&mut self, _: &Context, i: &mut RawInput) {
        i.focused = true;
        // aperta num quadro e solta no outro, como um clique de verdade
        if !self.eventos.is_empty() { i.events.push(self.eventos.remove(0)); }
    }
    pub fn passo(&mut self, ctx: &Context, t: &mut Tela) {
        ctx.send_viewport_cmd(ViewportCommand::RequestPaintWhileHidden);
        ctx.request_repaint_after(Duration::from_millis(30));
        if !self.eventos.is_empty() { return; }
        let Some(p) = self.passos.front() else { return };
        if self.quando.elapsed() < Duration::from_millis(p["e"].as_u64().unwrap_or(0)) { return; }
        let p = self.passos.pop_front().unwrap();
        self.quando = Instant::now();
        let pos = |v: &Value| pos2(v[0].as_f64().unwrap_or(0.) as f32, v[1].as_f64().unwrap_or(0.) as f32);
        if let Some(a) = p["ir"].as_array() { t.ir(Onde::Pagina(a[0].as_str().unwrap().into(), a[1].as_str().unwrap_or("").into())); }
        if let Some(b) = p["busca"].as_str() { t.ir(Onde::Busca(b.into(), String::new())); }
        if let Some(x) = p["painel"].as_str() { t.app.mudar(|c| c.painel = x.into()); }
        if let Some(a) = p["tocar"].as_array() { t.app.tocar(a[0].as_str().unwrap().into(), a[1].as_str().unwrap_or("").into(), false); }
        if let Some(o) = p["opcao"].as_str() { t.app.mudar(|c| match o { "neon" => c.neon = !c.neon, "cor" => c.cor_album = !c.cor_album, "discord" => c.discord = !c.discord, "visual" => c.opcoes.visualizador = !c.opcoes.visualizador, _ => {} }); }
        if p["mover"].is_array() { self.eventos.push(Event::PointerMoved(pos(&p["mover"]))); }
        for (k, b) in [("clique", PointerButton::Primary), ("direito", PointerButton::Secondary)] { if p[k].is_array() { let q = pos(&p[k]); self.eventos.push(Event::PointerMoved(q)); for a in [true, false] { self.eventos.push(Event::PointerButton { pos: q, button: b, pressed: a, modifiers: Modifiers::NONE }); } } }
        if let Some(x) = p["texto"].as_str() { self.eventos.push(Event::Text(x.into())); }
        if let Some(k) = p["tecla"].as_str().and_then(Key::from_name) { for a in [true, false] { self.eventos.push(Event::Key { key: k, physical_key: None, pressed: a, repeat: false, modifiers: Modifiers::NONE }); } }
        if let Some(f) = p["foto"].as_str() {
            let (f, q) = (f.to_string(), self.inicio.elapsed().as_secs_f32());
            ctx.send_viewport_cmd(ViewportCommand::Screenshot(ScreenshotCallback::new(move |i| {
                let d: Vec<u8> = i.pixels().iter().flat_map(|c| [c.r(), c.g(), c.b()]).collect();
                let r = image::RgbImage::from_raw(i.width() as u32, i.height() as u32, d).unwrap().save(&f);
                diz!("{q:.1}s foto {f} {}x{} {r:?}", i.width(), i.height());
            })));
        }
        if p["estado"] == true { let a = t.app.agora(); diz!("{:.1}s {} - {} | {:.1}/{} pausado {} anuncio {} fila {} vol {} gostei {} | {:?}", self.inicio.elapsed().as_secs_f32(), a.musica.title, a.musica.artist, t.app.tempo(), a.musica.song_duration, a.pausado, a.anuncio, t.app.fila().len(), a.volume, a.gostei, t.app.aviso()); }
        if p["pagina"] == true { let (a, q) = (t.app.clone(), self.inicio); std::thread::spawn(move || { let r = a.motor.chamar("__paginas", "estado", json!([]), Duration::from_secs(5)); diz!("{:.1}s site {r:?}", q.elapsed().as_secs_f32()); }); }
        if let Some(c) = p["comando"].as_str() { let c: &'static str = c.to_string().leak(); t.app.comando(c, p["dados"].clone()); }
        if let Some(f) = p["chamar"].as_str() { let (a, q, f, g) = (t.app.clone(), self.inicio, f.to_string(), p["a"].clone()); std::thread::spawn(move || { let r = a.motor.chamar("__paginas", &f, g, Duration::from_secs(15)); diz!("{:.1}s {f} {}", q.elapsed().as_secs_f32(), format!("{r:?}").chars().take(700).collect::<String>()); }); }
        if p["fim"] == true { crate::janela::pedir(crate::janela::Pedido::Sair); }
    }
}
