// O centro do app: guarda o que está tocando e faz os pedidos demorados fora da thread da tela.
use crate::{capas::Capas, dados::*, discord::Discord, letras::{Letra, Letras}, motor::Motor};
use serde_json::{Value, json};
use std::{collections::HashMap, path::PathBuf, sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock, atomic::{AtomicBool, AtomicU64, Ordering::Relaxed}}, time::{Duration, Instant}};

#[derive(Clone)]
pub enum Carga<T> { Indo, Pronta(Arc<T>), Erro(String) }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Sono { Nao, Ate(Instant), FimDaMusica }
#[derive(Clone, Default)]
pub struct Endereco { pub url: String, pub erro: String }

pub struct App {
    pub motor: Arc<Motor>, pub dados: PathBuf, cfg: Mutex<Config>, mudou: AtomicBool,
    agora: Mutex<(Agora, Instant)>, fila: Mutex<Arc<Vec<NaFila>>>, paginas: Mutex<HashMap<String, (Instant, Carga<Pagina>)>>,
    letra: Mutex<(String, Carga<Letra>)>, pub sugestoes: Mutex<(String, Vec<String>)>, pub playlists: Mutex<Vec<Item>>, pub espectro: Mutex<Vec<f32>>,
    pub letras: Letras, pub capas: Capas, pub discord: Discord, pub sono: Mutex<Sono>, aviso: Mutex<Option<(String, Instant)>>, pub endereco: Mutex<Endereco>,
    pub ctx: OnceLock<eframe::egui::Context>, quer_tocar: Mutex<Option<Instant>>, pub tela_visivel: AtomicBool, sino: (Mutex<bool>, Condvar), pub pronto: AtomicBool, pub entrando: AtomicBool, vez_fila: AtomicU64,
}
fn tranca<T>(m: &Mutex<T>) -> MutexGuard<'_, T> { m.lock().unwrap_or_else(|e| e.into_inner()) }

impl App {
    pub fn novo(dados: PathBuf, mudo: bool) -> Arc<Self> {
        let cfg: Config = ler_json(&dados.join("config.json")).unwrap_or_default();
        let antigo = std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join("SolarMusic").join("letras_salvas.json"));
        let discord = Discord::novo();
        discord.ligar(cfg.discord);
        let a = Arc::new(Self {
            motor: Motor::iniciar(dados.join("site"), false, mudo), letras: Letras::novo(dados.join("letras_salvas.json"), antigo.as_deref()), dados, cfg: Mutex::new(cfg), mudou: false.into(),
            agora: Mutex::new((Agora::default(), Instant::now())), fila: Default::default(), paginas: Default::default(), letra: Mutex::new((String::new(), Carga::Indo)), sugestoes: Default::default(), playlists: Default::default(), espectro: Default::default(),
            capas: Capas::nova(), discord, sono: Mutex::new(Sono::Nao), aviso: Default::default(), endereco: Default::default(), ctx: OnceLock::new(), quer_tocar: Default::default(), tela_visivel: true.into(), sino: Default::default(), pronto: false.into(), entrando: false.into(), vez_fila: 0.into(),
        });
        let b = a.clone();
        std::thread::Builder::new().name("vigia".into()).spawn(move || b.vigiar()).expect("thread do vigia");
        a
    }
    pub fn cfg(&self) -> MutexGuard<'_, Config> { tranca(&self.cfg) }
    pub fn fila(&self) -> Arc<Vec<NaFila>> { tranca(&self.fila).clone() }
    pub fn avisar(&self, t: impl Into<String>) { *tranca(&self.aviso) = Some((t.into(), Instant::now())); self.redesenhar(); }
    pub fn aviso(&self) -> Option<(String, f32)> { tranca(&self.aviso).as_ref().map(|(t, q)| (t.clone(), q.elapsed().as_secs_f32())).filter(|x| x.1 < 4.) }
    pub fn redesenhar(&self) { if let Some(c) = self.ctx.get() { c.request_repaint(); } }
    pub fn agora(&self) -> Agora { tranca(&self.agora).0.clone() }
    /// O tempo da música neste instante, entre uma leitura e outra
    pub fn tempo(&self) -> f64 {
        let (a, q) = &*tranca(&self.agora);
        let t = if a.pausado || a.anuncio { a.tempo } else { a.tempo + q.elapsed().as_secs_f64().min(3.) * if a.vel > 0. { a.vel } else { 1. } };
        if a.musica.song_duration > 0. { t.min(a.musica.song_duration) } else { t }
    }
    fn tocar_sino(&self) { *tranca(&self.sino.0) = true; self.sino.1.notify_all(); }

    /// Roda fora da tela e avisa se der errado
    pub fn fazer(self: &Arc<Self>, f: impl FnOnce(&Arc<Self>) -> Result<(), String> + Send + 'static) {
        let a = self.clone();
        std::thread::spawn(move || { if let Err(e) = f(&a) { eprintln!("[APP] {e}"); a.avisar(frase(&e)); } a.tocar_sino(); a.redesenhar(); });
    }

    // ---- o vigia: lê o player umas duas vezes por segundo

    fn vigiar(self: Arc<Self>) {
        let (mut marca, mut ultima, mut ultima_fila, mut falhas, mut descansando, mut tocando_desde) = (0., String::new(), Instant::now(), 0, false, None::<Instant>);
        loop {
            let tocando = { let a = &tranca(&self.agora).0; !a.pausado && !a.musica.video_id.is_empty() };
            let espera = if self.tela_visivel.load(Relaxed) && tocando { 500 } else if falhas > 0 && !self.pronto.load(Relaxed) { 150 } else { 1000 };
            { let mut s = tranca(&self.sino.0); if !*s { s = self.sino.1.wait_timeout(s, Duration::from_millis(espera)).unwrap_or_else(|e| e.into_inner()).0; } *s = false; }
            self.cuidar_do_sono();
            if self.mudou.swap(false, Relaxed) { let c = self.cfg().clone(); gravar_json(&self.dados.join("config.json"), &c); }
            if !self.motor.vivo.load(Relaxed) { std::thread::sleep(Duration::from_secs(1)); self.redesenhar(); continue; }
            let inicio = Instant::now();
            let n = match self.motor.chamar("__paginas", "agora", json!([]), Duration::from_secs(6)).and_then(|v| serde_json::from_value::<Agora>(v).map_err(|e| e.to_string())) {
                Ok(n) => n,
                Err(_) => { falhas += 1; if descansando { self.motor.descansar(false); descansando = false; } continue; }
            };
            if !n.pronto { falhas += 1; continue; }
            falhas = 0;
            let (video, pausado, anuncio, tempo) = (n.musica.video_id.clone(), n.pausado, n.anuncio, n.tempo);
            let antes = std::mem::replace(&mut *tranca(&self.agora), (n.clone(), inicio + inicio.elapsed() / 2)).0;
            if n.marca != marca {        // a página (re)carregou: aplica som e ajustes de novo
                if self.motor.chamar("__extras", "aplicar", json!([self.cfg().opcoes]), Duration::from_secs(6)).is_ok() { marca = n.marca; }
            }
            if !self.pronto.swap(true, Relaxed) || antes.logado != n.logado { tranca(&self.paginas).clear(); self.carregar_playlists(); self.redesenhar(); }
            if n.logado && self.entrando.swap(false, Relaxed) { self.motor.mostrar(false); crate::janela::pedir(crate::janela::Pedido::Mostrar); self.avisar("Pronto, você entrou na sua conta"); }
            // Página que nunca apareceu não toca. Fica acordada até a música andar; depois para de desenhar e economiza.
            tocando_desde = if !pausado && !anuncio && tempo > 0.5 { tocando_desde.or(Some(Instant::now())) } else { None };
            let quer = tranca(&self.quer_tocar).is_some_and(|q| q.elapsed() < Duration::from_secs(40));
            let firme = tocando_desde.is_some_and(|t| t.elapsed() > Duration::from_secs(3));
            if firme { *tranca(&self.quer_tocar) = None; }
            let pode = firme || (!quer && !anuncio && (pausado || video.is_empty()));
            if !self.motor.visivel.load(Relaxed) && pode != descansando { self.motor.descansar(pode); descansando = pode; } else if self.motor.visivel.load(Relaxed) { descansando = false; }

            if video != ultima {
                if *tranca(&self.sono) == Sono::FimDaMusica && !ultima.is_empty() { *tranca(&self.sono) = Sono::Nao; let _ = self.motor.player("comando", json!(["pause", {}])); self.avisar("Parei a música, como você pediu. Boa noite!"); }
                ultima = video.clone();
                self.ler_fila();
                ultima_fila = Instant::now();
                self.redesenhar();
            } else if ultima_fila.elapsed() > Duration::from_secs(if self.tela_visivel.load(Relaxed) { 4 } else { 20 }) { self.ler_fila(); ultima_fila = Instant::now(); }
            if !n.musica.title.is_empty() && self.cfg().painel == "letra" { self.pedir_letra(&n.musica); }
            self.discord.mostrar(&n);
            if (antes.pausado, antes.volume, &antes.gostei, &antes.repetir, antes.aleatorio, antes.anuncio, antes.mudo) != (n.pausado, n.volume, &n.gostei, &n.repetir, n.aleatorio, n.anuncio, n.mudo) || (antes.tempo - n.tempo).abs() > 2. || antes.musica != n.musica { self.redesenhar(); }
        }
    }
    fn cuidar_do_sono(&self) {
        if let Sono::Ate(t) = *tranca(&self.sono) { if Instant::now() >= t { *tranca(&self.sono) = Sono::Nao; let _ = self.motor.player("comando", json!(["pause", {}])); self.avisar("Parei a música, como você pediu. Boa noite!"); } }
    }
    fn ler_fila(&self) {
        let vez = self.vez_fila.fetch_add(1, Relaxed) + 1;
        if let Ok(f) = self.motor.player("fila", json!([])).and_then(|v| serde_json::from_value::<Vec<NaFila>>(v).map_err(|e| e.to_string())) {
            if self.vez_fila.load(Relaxed) != vez { return; }
            let mut g = tranca(&self.fila);
            if **g != f { *g = Arc::new(f); drop(g); self.redesenhar(); }
        }
    }

    // ---- comandos

    /// Antes de qualquer coisa que faça tocar: acorda a página
    pub fn vai_tocar(&self) { *tranca(&self.quer_tocar) = Some(Instant::now()); if !self.motor.visivel.load(Relaxed) { self.motor.descansar(false); } }
    pub fn comando(self: &Arc<Self>, nome: &'static str, dados: Value) {
        { let (a, q) = &mut *tranca(&self.agora);        // a tela responde na hora; o vigia confirma depois
            match nome {
                "toggle-play" => { if !a.pausado { a.tempo += q.elapsed().as_secs_f64(); } *q = Instant::now(); a.pausado = !a.pausado; }
                "seek-to" => { a.tempo = dados["seconds"].as_f64().unwrap_or(a.tempo); *q = Instant::now(); }
                "volume" => { a.volume = dados["volume"].as_f64().unwrap_or(a.volume); a.mudo = false; }
                "toggle-mute" => a.mudo = !a.mudo,
                "like" => a.gostei = if a.gostei == "LIKE" { "INDIFFERENT" } else { "LIKE" }.into(),
                "dislike" => a.gostei = if a.gostei == "DISLIKE" { "INDIFFERENT" } else { "DISLIKE" }.into(),
                _ => {}
            }
        }
        self.fazer(move |a| {
            if matches!(nome, "toggle-play" | "play" | "next" | "previous") { a.vai_tocar(); }
            if a.motor.player("comando", json!([nome, dados]))? == false { return Err(if matches!(nome, "like" | "dislike") { "Entre na sua conta para marcar músicas." } else { "não deu certo" }.into()); }
            std::thread::sleep(Duration::from_millis(250));
            if matches!(nome, "shuffle") { a.ler_fila(); }
            Ok(())
        });
    }
    /// Toca uma música dentro de uma lista (ou a lista inteira, sem música)
    pub fn tocar(self: &Arc<Self>, lista: String, video: String, misturar: bool) {
        self.fazer(move |a| {
            a.vai_tocar();
            let antes = a.fila();
            for _ in 0..100 { if a.pronto.load(Relaxed) { break; } std::thread::sleep(Duration::from_millis(200)); }        // clicou enquanto o site ainda abria
            if a.motor.chamar("__paginas", "tocarLista", json!([lista, video]), Duration::from_secs(14))? == false && !misturar { return Err("O YouTube Music não abriu esta música. Tente de novo.".into()); }
            if misturar {
                // espera a lista nova entrar na fila e embaralha
                for _ in 0..25 { std::thread::sleep(Duration::from_millis(200)); a.ler_fila(); if *a.fila() != *antes && a.fila().len() > 1 { break; } }
                if a.motor.player("aleatorio", json!([]))?["state"] == false { a.motor.player("comando", json!(["shuffle", {}]))?; }
                a.ler_fila();
            }
            Ok(())
        });
    }
    pub fn na_fila(self: &Arc<Self>, video: String, a_seguir: bool) {
        self.fazer(move |a| {
            a.vai_tocar();
            let ok = a.motor.player(if a_seguir { "aSeguir" } else { "adicionar" }, json!([video]))?;
            if ok == false { return Err("Não consegui colocar na fila.".into()); }
            a.ler_fila();
            a.avisar(if a_seguir { "Vai tocar a seguir" } else { "Entrou no fim da fila" });
            Ok(())
        });
    }
    pub fn fila_ir(self: &Arc<Self>, i: usize) { self.fazer(move |a| { a.vai_tocar(); a.motor.player("pular", json!([i]))?; a.ler_fila(); Ok(()) }); }
    pub fn fila_tirar(self: &Arc<Self>, i: usize) { self.fazer(move |a| { a.motor.player("tirar", json!([i]))?; std::thread::sleep(Duration::from_millis(80)); a.ler_fila(); Ok(()) }); }

    // ---- páginas

    /// Devolve o que já tem; se não tem (ou está velho), manda buscar. Chave: endereço da página ou a busca.
    pub fn pagina(self: &Arc<Self>, id: &str, params: &str) -> Carga<Pagina> {
        let chave = format!("{id}|{params}");
        let mut g = tranca(&self.paginas);
        if let Some((q, c)) = g.get(&chave) { let velha = q.elapsed() > Duration::from_secs(if matches!(c, Carga::Erro(_)) { 60 } else { 900 }); if !velha { return c.clone(); } }
        if !self.pronto.load(Relaxed) { return Carga::Indo; }
        if g.len() > 40 { let k = g.iter().min_by_key(|x| x.1.0).map(|x| x.0.clone()); if let Some(k) = k { g.remove(&k); } }
        g.insert(chave.clone(), (Instant::now(), Carga::Indo));
        drop(g);
        let (a, id, params) = (self.clone(), id.to_string(), params.to_string());
        std::thread::spawn(move || {
            let r = match id.strip_prefix("busca:") { Some(t) => a.motor.chamar("__paginas", "buscar", json!([t, params]), Duration::from_secs(20)), None => a.motor.chamar("__paginas", "pagina", json!([id, params]), Duration::from_secs(20)) };
            let c = match r.and_then(|v| serde_json::from_value::<Pagina>(v).map_err(|e| e.to_string())) { Ok(p) => Carga::Pronta(Arc::new(p)), Err(e) => { eprintln!("[PAGINA] {id}: {e}"); Carga::Erro(frase(&e)) } };
            tranca(&a.paginas).insert(chave, (Instant::now(), c));
            a.redesenhar();
        });
        Carga::Indo
    }
    pub fn esquecer(&self, id: &str, params: &str) { tranca(&self.paginas).remove(&format!("{id}|{params}")); }
    /// Rolou até o fim: busca o próximo pedaço e junta
    pub fn mais(self: &Arc<Self>, id: &str, params: &str, p: &Arc<Pagina>) {
        if p.mais.is_empty() { return; }
        let chave = format!("{id}|{params}");
        let ficha = p.mais.clone();
        { let mut g = tranca(&self.paginas); let Some((_, Carga::Pronta(x))) = g.get_mut(&chave) else { return }; if x.mais != ficha { return; } let mut n = (**x).clone(); n.mais.clear(); *x = Arc::new(n); }
        let a = self.clone();
        std::thread::spawn(move || {
            match a.motor.chamar("__paginas", "continuar", json!([ficha]), Duration::from_secs(20)).and_then(|v| serde_json::from_value::<Pagina>(v).map_err(|e| e.to_string())) {
                Ok(novo) => if let Some((_, Carga::Pronta(x))) = tranca(&a.paginas).get_mut(&chave) {
                    let mut n = (**x).clone();
                    for s in novo.secoes { match n.secoes.last_mut() { Some(u) if s.titulo.is_empty() && u.faixas == s.faixas => u.itens.extend(s.itens), _ => n.secoes.push(s) } }
                    n.mais = novo.mais;
                    *x = Arc::new(n);
                },
                Err(e) => eprintln!("[MAIS] {e}"),
            }
            a.redesenhar();
        });
    }
    fn carregar_playlists(self: &Arc<Self>) {
        let a = self.clone();
        std::thread::spawn(move || {
            if !a.agora().logado { tranca(&a.playlists).clear(); return; }
            let Ok(p) = a.motor.chamar("__paginas", "pagina", json!(["FEmusic_liked_playlists"]), Duration::from_secs(20)).and_then(|v| serde_json::from_value::<Pagina>(v).map_err(|e| e.to_string())) else { return };
            *tranca(&a.playlists) = p.secoes.into_iter().flat_map(|s| s.itens).filter(|i| i.id.starts_with("VL")).collect();
            a.redesenhar();
        });
    }
    pub fn sugerir(self: &Arc<Self>, termo: String) {
        let a = self.clone();
        std::thread::spawn(move || { if let Ok(l) = a.motor.chamar("__paginas", "sugestoes", json!([termo]), Duration::from_secs(8)).and_then(|v| serde_json::from_value(v).map_err(|e| e.to_string())) { *tranca(&a.sugestoes) = (termo, l); a.redesenhar(); } });
    }

    // ---- letra

    pub fn letra(&self, video: &str) -> Carga<Letra> { let g = tranca(&self.letra); if g.0 == video { g.1.clone() } else { Carga::Indo } }
    pub fn pedir_letra(self: &Arc<Self>, m: &Musica) {
        if m.video_id.is_empty() || m.song_duration <= 0. { return; }
        { let mut g = tranca(&self.letra); if g.0 == m.video_id { return; } *g = (m.video_id.clone(), Carga::Indo); }
        let (a, m) = (self.clone(), m.clone());
        std::thread::spawn(move || {
            let r = match a.letras.buscar(&m, &a.motor) { Ok(l) => Carga::Pronta(l), Err(e) => { eprintln!("[LETRA] {e}"); Carga::Erro("Não consegui buscar a letra. Confira a internet.".into()) } };
            let mut g = tranca(&a.letra);
            if g.0 == m.video_id { g.1 = r; }
            drop(g);
            a.redesenhar();
        });
    }
    pub fn letra_de_novo(self: &Arc<Self>) { tranca(&self.letra).0.clear(); let m = self.agora().musica; self.pedir_letra(&m); }

    pub fn entrar_na_conta(self: &Arc<Self>) {
        self.entrando.store(true, Relaxed);
        self.motor.mostrar(true);
        self.fazer(|a| a.motor.chamar("__paginas", "entrar", json!([]), Duration::from_secs(8)).map(|_| ()));
    }

    // ---- ajustes

    pub fn mudar(self: &Arc<Self>, f: impl FnOnce(&mut Config)) {
        let (antes, depois) = { let mut c = self.cfg(); let a = c.opcoes.clone(); f(&mut c); (a, c.clone()) };
        self.mudou.store(true, Relaxed);
        self.discord.ligar(depois.discord);
        if antes != depois.opcoes { self.fazer(move |a| a.motor.chamar("__extras", "aplicar", json!([depois.opcoes]), Duration::from_secs(8)).map(|_| ())); }
    }
    pub fn encerrar(&self) {
        let c = self.cfg().clone();
        gravar_json(&self.dados.join("config.json"), &c);
        self.discord.ligar(false);
        self.motor.sair();
        for _ in 0..25 { if !self.motor.vivo.load(Relaxed) { break; } std::thread::sleep(Duration::from_millis(80)); }
    }
}

/// Erros da página viram uma frase que dá para entender
fn frase(e: &str) -> String {
    if e.contains("carreg") { "O YouTube Music ainda está abrindo. Tente de novo em alguns segundos.".into() }
    else if e.contains("fetch") || e.contains("network") || e.contains("demorou") { "O YouTube Music não respondeu. Confira a internet.".into() }
    else if e.contains("fechou") { "O navegador do Windows fechou. Abra o app de novo.".into() }
    else if e.starts_with(|c: char| c.is_uppercase()) && !e.contains("Error") && !e.contains("Cannot") { e.into() } else { "Algo deu errado no YouTube Music. Tente de novo.".into() }
}
