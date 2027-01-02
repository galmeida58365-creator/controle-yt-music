// O motor do som: o site do YouTube Music aberto no navegador do Windows (WebView2), numa janela escondida.
// O resto do app conversa com ele por aqui. A janela só aparece para entrar na conta ou ver o vídeo.
use serde_json::{Value, json};
use std::{cell::RefCell, collections::HashMap, path::PathBuf, sync::{Arc, Mutex, atomic::{AtomicBool, AtomicIsize, AtomicU64, Ordering::SeqCst}, mpsc::{Receiver, Sender, channel}}, time::Duration};
use webview2_com::{Microsoft::Web::WebView2::Win32::*, *};
use windows::{Win32::{Foundation::*, Graphics::Gdi::UpdateWindow, System::{Com::*, LibraryLoader::GetModuleHandleW}, UI::WindowsAndMessaging::*}, core::*};

pub const INICIO: &str = "https://music.youtube.com/";
const ACORDAR: u32 = WM_APP + 1;

const PONTE: &str = r#"
(() => {
  const manda = window.chrome.webview.postMessage.bind(window.chrome.webview);
  Object.defineProperty(window, '__chamar', { value: async (n, objeto, nome, args) => {
    let r;
    try {
      const o = window[objeto];
      if (!o || !Object.hasOwn(o, nome)) throw new Error('a página ainda está carregando');
      const ok = await o[nome](...args);
      r = { n, ok: ok === undefined ? null : ok };
    } catch (e) { r = { n, erro: String((e && e.message) || e).slice(0, 300) }; }
    manda(JSON.stringify(r));
  } });
})();
"#;

enum Ordem { Js(String), Mostrar(bool), Descansar(bool), Sair }
type Espera = Sender<std::result::Result<Value, String>>;

pub struct Motor {
    fila: Sender<Ordem>, janela: Arc<AtomicIsize>, espera: Arc<Mutex<HashMap<u64, Espera>>>, n: AtomicU64,
    pub visivel: Arc<AtomicBool>, pub vivo: Arc<AtomicBool>, pub erro: Arc<Mutex<Option<String>>>,
}

impl Motor {
    /// dados: onde ficam os cookies do login. mostrar: já abre com a janela na tela
    pub fn iniciar(dados: PathBuf, mostrar: bool, mudo: bool) -> Arc<Self> {
        let (fila, recebe) = channel();
        let m = Arc::new(Self { fila, janela: Default::default(), espera: Default::default(), n: 1.into(), visivel: Arc::new(mostrar.into()), vivo: Arc::new(true.into()), erro: Default::default() });
        let (j, e, v, vivo, erro) = (m.janela.clone(), m.espera.clone(), m.visivel.clone(), m.vivo.clone(), m.erro.clone());
        std::thread::Builder::new().name("motor".into()).spawn(move || {
            if let Err(x) = rodar(dados, mostrar, mudo, recebe, j.clone(), e.clone(), v) {
                eprintln!("[MOTOR] {x}");
                *erro.lock().unwrap() = Some(x.to_string());
            }
            j.store(0, SeqCst);
            vivo.store(false, SeqCst);
            e.lock().unwrap().clear();         // quem esperava resposta recebe erro na hora
        }).expect("thread do motor");
        m
    }
    fn mandar(&self, o: Ordem) {
        if self.fila.send(o).is_ok() { let j = self.janela.load(SeqCst); if j != 0 { unsafe { let _ = PostMessageW(Some(HWND(j as _)), ACORDAR, WPARAM(0), LPARAM(0)); } } }
    }
    pub fn mostrar(&self, sim: bool) { self.mandar(Ordem::Mostrar(sim)); }
    pub fn descansar(&self, sim: bool) { self.mandar(Ordem::Descansar(sim)); }
    pub fn sair(&self) { self.mandar(Ordem::Sair); }
    /// Chama uma função do player.js na página e espera a resposta. Nunca usar na thread da tela.
    pub fn chamar(&self, objeto: &str, nome: &str, args: Value, limite: Duration) -> std::result::Result<Value, String> {
        if !self.vivo.load(SeqCst) { return Err("o navegador do Windows fechou".into()); }
        let n = self.n.fetch_add(1, SeqCst);
        let (manda, recebe) = channel();
        self.espera.lock().unwrap().insert(n, manda);
        // se a página ainda não tem a ponte, a resposta vem na hora em vez de esperar o limite
        self.mandar(Ordem::Js(format!("window.__chamar ? (window.__chamar({n},{},{},{}),1) : window.chrome.webview.postMessage({})", json!(objeto), json!(nome), args, json!(json!({"n": n, "erro": "a página ainda está carregando"}).to_string()))));
        let r = recebe.recv_timeout(limite).unwrap_or_else(|_| Err("o YouTube Music demorou demais".into()));
        self.espera.lock().unwrap().remove(&n);
        r
    }
    pub fn player(&self, nome: &str, args: Value) -> std::result::Result<Value, String> { self.chamar("__controle", nome, args, Duration::from_secs(20)) }
}

// ---------------------------------------------------------------- a janela escondida

struct Janela { controle: ICoreWebView2Controller, visivel: Arc<AtomicBool>, recebe: Receiver<Ordem> }
thread_local! { static JANELA: RefCell<Option<Janela>> = const { RefCell::new(None) }; }

// Sites que podem abrir aqui: o player e o login do Google. O resto não abre.
pub fn pode_abrir(url: &str) -> bool {
    let Some(r) = url.strip_prefix("https://") else { return false };
    let host = r.split(['/', '?', '#']).next().unwrap_or("").to_ascii_lowercase();
    if ["music.youtube.com", "youtube.com", "www.youtube.com", "accounts.youtube.com", "consent.youtube.com", "myaccount.google.com", "gds.google.com"].contains(&host.as_str()) { return true; }
    // accounts.google.com, accounts.google.com.br, consent.google.pt...
    ["accounts.google.", "consent.google."].iter().any(|p| host.strip_prefix(p).is_some_and(|f| matches!(f.split('.').collect::<Vec<_>>()[..], [a] if (2..=3).contains(&a.len())) || matches!(f.split('.').collect::<Vec<_>>()[..], ["com" | "co", b] if b.len() == 2)))
}

// Escondido, o site fica pequeno: o vídeo vem na menor qualidade e gasta menos
fn encaixar(j: HWND, c: &ICoreWebView2Controller, visivel: bool) {
    unsafe {
        let mut r = RECT { left: 0, top: 0, right: 720, bottom: 480 };
        if visivel && (GetClientRect(j, &mut r).is_err() || r.right <= 0) { return; }
        let _ = c.SetBounds(r);
    }
}

fn aparecer(j: HWND, x: &Janela, sim: bool) {
    unsafe {
        x.visivel.store(sim, SeqCst);
        if sim { let _ = x.controle.SetIsVisible(true); let _ = ShowWindow(j, if IsIconic(j).as_bool() { SW_RESTORE } else { SW_SHOW }); let _ = SetForegroundWindow(j); encaixar(j, &x.controle, x.visivel.load(SeqCst)); }
        else { let _ = ShowWindow(j, SW_HIDE); encaixar(j, &x.controle, false); let _ = x.controle.SetIsVisible(true); }
        memoria(x, !sim);
    }
}
// Descansando, o navegador devolve a memória que não está usando
fn memoria(x: &Janela, pouca: bool) { unsafe { if let Ok(w) = x.controle.CoreWebView2().and_then(|w| w.cast::<ICoreWebView2_19>()) { let _ = w.SetMemoryUsageTargetLevel(if pouca { COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW } else { COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL }); } } }

extern "system" fn eventos(j: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_SIZE => { JANELA.with_borrow(|x| if let Some(x) = x { encaixar(j, &x.controle, x.visivel.load(SeqCst)); }); LRESULT(0) }
        WM_CLOSE => { JANELA.with_borrow(|x| if let Some(x) = x { aparecer(j, x, false); }); LRESULT(0) }
        WM_DESTROY => { unsafe { PostQuitMessage(0) }; LRESULT(0) }
        ACORDAR => {
            JANELA.with_borrow(|x| if let Some(x) = x {
                while let Ok(o) = x.recebe.try_recv() {
                    match o {
                        Ordem::Js(t) => unsafe { if let Ok(w) = x.controle.CoreWebView2() { let t = CoTaskMemPWSTR::from(t.as_str()); let _ = w.ExecuteScript(*t.as_ref().as_pcwstr(), None); } },
                        // janela escondida e música já tocando: a página para de desenhar, e o som continua
                        Ordem::Descansar(s) => if !x.visivel.load(SeqCst) { unsafe { let _ = x.controle.SetIsVisible(!s); } memoria(x, s); },
                        Ordem::Mostrar(s) => aparecer(j, x, s),
                        Ordem::Sair => unsafe { let _ = PostMessageW(Some(j), WM_APP + 2, WPARAM(0), LPARAM(0)); },
                    }
                }
            });
            LRESULT(0)
        }
        x if x == WM_APP + 2 => { let t = JANELA.take(); if let Some(t) = t { unsafe { let _ = t.controle.Close(); } } unsafe { let _ = DestroyWindow(j); } LRESULT(0) }
        _ => unsafe { DefWindowProcW(j, m, w, l) },
    }
}

// Medido com a música tocando: sem a placa de vídeo e com o JavaScript econômico, o site gasta uns 20 a 30% menos
// memória, e o processador fica igual. Como a página quase nunca aparece, a placa não faz falta.
fn argumentos() -> String {
    const SEMPRE: &str = "--autoplay-policy=no-user-gesture-required";
    #[cfg(debug_assertions)]
    if let Ok(x) = std::env::var("SOLAR_ARGS") { return format!("{SEMPRE} {x}"); }
    format!("{SEMPRE} --disable-gpu --js-flags=--optimize-for-size")
}

fn rodar(dados: PathBuf, mostrar: bool, mudo: bool, recebe: Receiver<Ordem>, guarda: Arc<AtomicIsize>, espera: Arc<Mutex<HashMap<u64, Espera>>>, visivel: Arc<AtomicBool>) -> webview2_com::Result<()> {
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().map_err(webview2_com::Error::WindowsError)?;
        let eu: HINSTANCE = GetModuleHandleW(None).map_err(webview2_com::Error::WindowsError)?.into();
        let classe = w!("SolarMusicSite");
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(eventos), hInstance: eu, lpszClassName: classe, hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(), ..Default::default() });
        let j = CreateWindowExW(WINDOW_EX_STYLE(0), classe, w!("SolarMusic: YouTube Music"), WS_OVERLAPPEDWINDOW, CW_USEDEFAULT, CW_USEDEFAULT, 1180, 800, None, None, Some(eu), None).map_err(webview2_com::Error::WindowsError)?;

        let op = CoreWebView2EnvironmentOptions::default();
        op.set_additional_browser_arguments(argumentos());       // o celular pode dar play
        op.set_language("pt-BR".into());
        let op: ICoreWebView2EnvironmentOptions = op.into();
        let pasta = dados.to_string_lossy().to_string();
        let (manda, chega) = channel();
        CreateCoreWebView2EnvironmentCompletedHandler::wait_for_async_operation(
            Box::new(move |h| { let p = CoTaskMemPWSTR::from(pasta.as_str()); CreateCoreWebView2EnvironmentWithOptions(PCWSTR::null(), *p.as_ref().as_pcwstr(), &op, &h).map_err(webview2_com::Error::WindowsError) }),
            Box::new(move |e, a| { e?; let _ = manda.send(a); Ok(()) }))?;
        let ambiente: ICoreWebView2Environment = chega.recv().ok().flatten().ok_or(webview2_com::Error::WindowsError(E_POINTER.into()))?;
        let (manda, chega) = channel();
        CreateCoreWebView2ControllerCompletedHandler::wait_for_async_operation(
            Box::new(move |h| ambiente.CreateCoreWebView2Controller(j, &h).map_err(webview2_com::Error::WindowsError)),
            Box::new(move |e, c| { e?; let _ = manda.send(c); Ok(()) }))?;
        let controle: ICoreWebView2Controller = chega.recv().ok().flatten().ok_or(webview2_com::Error::WindowsError(E_POINTER.into()))?;
        configurar(&controle, espera).map_err(webview2_com::Error::WindowsError)?;
        if mudo { if let Ok(w) = controle.CoreWebView2().and_then(|w| w.cast::<ICoreWebView2_8>()) { let _ = w.SetIsMuted(true); } }      // só nos testes
        let x = Janela { controle, visivel, recebe };
        aparecer(j, &x, mostrar);
        let _ = UpdateWindow(j);
        JANELA.set(Some(x));
        guarda.store(j.0 as isize, SeqCst);
        let _ = PostMessageW(Some(j), ACORDAR, WPARAM(0), LPARAM(0));       // o que chegou antes de a janela existir
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).0 > 0 { let _ = TranslateMessage(&m); DispatchMessageW(&m); }
        Ok(())
    }
}

fn configurar(c: &ICoreWebView2Controller, espera: Arc<Mutex<HashMap<u64, Espera>>>) -> windows::core::Result<()> {
    unsafe {
        let w = c.CoreWebView2()?;
        let s = w.Settings()?;
        s.SetAreDevToolsEnabled(cfg!(debug_assertions))?;
        s.SetIsStatusBarEnabled(false)?;
        s.SetAreHostObjectsAllowed(false)?;
        // só na página principal do YouTube Music, nunca no login do Google nem dentro de quadros
        let script = format!("if (window.top === window && location.origin === 'https://music.youtube.com') {{\n{PONTE}\n{}\n{}\n{}\n}}", include_str!("../pagina/player.js"), include_str!("../pagina/extras.js"), include_str!("../pagina/paginas.js"));
        let script = CoTaskMemPWSTR::from(script.as_str());
        w.AddScriptToExecuteOnDocumentCreated(*script.as_ref().as_pcwstr(), None)?;
        let mut ficha = 0i64;
        w.add_WebMessageReceived(&WebMessageReceivedEventHandler::create(Box::new(move |_, a| {
            let Some(a) = a else { return Ok(()) };
            let (mut de, mut t) = (PWSTR::null(), PWSTR::null());
            a.Source(&mut de)?;
            if !take_pwstr(de).starts_with(INICIO) || a.TryGetWebMessageAsString(&mut t).is_err() { return Ok(()); }
            let Ok(mut v) = serde_json::from_str::<Value>(&take_pwstr(t)) else { return Ok(()) };
            let Some(n) = v["n"].as_u64() else { return Ok(()) };
            if let Some(quem) = espera.lock().unwrap().remove(&n) { let _ = quem.send(match v["erro"].as_str() { Some(e) => Err(e.to_string()), None => Ok(v["ok"].take()) }); }
            Ok(())
        })), &mut ficha)?;
        w.add_NavigationStarting(&NavigationStartingEventHandler::create(Box::new(|_, a| {
            let Some(a) = a else { return Ok(()) };
            let mut u = PWSTR::null();
            a.Uri(&mut u)?;
            if !pode_abrir(&take_pwstr(u)) { a.SetCancel(true)?; }
            Ok(())
        })), &mut ficha)?;
        w.add_NewWindowRequested(&NewWindowRequestedEventHandler::create(Box::new(|w, a| {
            let (Some(w), Some(a)) = (w, a) else { return Ok(()) };
            let mut u = PWSTR::null();
            a.Uri(&mut u)?;
            a.SetHandled(true)?;
            let u = take_pwstr(u);
            if pode_abrir(&u) { let u = CoTaskMemPWSTR::from(u.as_str()); w.Navigate(*u.as_ref().as_pcwstr())?; }
            Ok(())
        })), &mut ficha)?;
        // câmera, microfone, localização, notificações: não
        w.add_PermissionRequested(&PermissionRequestedEventHandler::create(Box::new(|_, a| { if let Some(a) = a { a.SetState(COREWEBVIEW2_PERMISSION_STATE_DENY)?; } Ok(()) })), &mut ficha)?;
        let u = CoTaskMemPWSTR::from(INICIO);
        w.Navigate(*u.as_ref().as_pcwstr())
    }
}

#[cfg(test)]
mod testes {
    #[test]
    fn enderecos() {
        for u in ["https://music.youtube.com/watch?v=a", "https://accounts.google.com/signin", "https://accounts.google.com.br/x", "https://consent.google.pt/", "https://accounts.youtube.com/a"] { assert!(super::pode_abrir(u), "{u}"); }
        for u in ["http://music.youtube.com/", "https://music.youtube.com.mal.com/", "https://accounts.google.mal.com/", "https://accounts.google.evil/", "https://a@mal.com/", "https://music.youtube.com@mal.com/", "file:///c:/x", "https://mal.com/#https://music.youtube.com/"] { assert!(!super::pode_abrir(u), "{u}"); }
    }
}
