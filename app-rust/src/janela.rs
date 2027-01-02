// Coisas do Windows: mostrar e esconder a janela, o ícone perto do relógio e abrir junto com o Windows.
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering::SeqCst};
use windows::{Win32::{Foundation::*, System::Registry::*, UI::WindowsAndMessaging::*}, core::*};

#[derive(Clone, Copy, PartialEq)]
pub enum Pedido { Mostrar, Esconder, Alternar, Sair }
pub static JANELA: AtomicIsize = AtomicIsize::new(0);
pub static SAIR: AtomicBool = AtomicBool::new(false);
pub static ABRIR_MAXIMIZADA: AtomicBool = AtomicBool::new(false);
pub static CTX: std::sync::OnceLock<eframe::egui::Context> = std::sync::OnceLock::new();

fn j() -> HWND { HWND(JANELA.load(SeqCst) as _) }
pub fn visivel() -> bool { unsafe { IsWindowVisible(j()).as_bool() && !IsIconic(j()).as_bool() } }

/// Põe a janela no lugar (em pixels). Sem lugar guardado, no meio da tela.
pub fn colocar(lugar: Option<(i32, i32)>) {
    unsafe {
        let mut r = RECT::default();
        let _ = GetWindowRect(j(), &mut r);
        let (x, y) = lugar.unwrap_or(((GetSystemMetrics(SM_CXSCREEN) - (r.right - r.left)) / 2, ((GetSystemMetrics(SM_CYSCREEN) - (r.bottom - r.top)) / 2).max(0)));
        let _ = SetWindowPos(j(), None, x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
    }
}

/// Escondido, o app não precisa de quase nada: devolve ao Windows a memória parada
pub fn aliviar() { unsafe { let _ = windows::Win32::System::ProcessStatus::EmptyWorkingSet(windows::Win32::System::Threading::GetCurrentProcess()); } }

/// Pode ser chamado de qualquer thread, mesmo com a janela escondida
pub fn pedir(p: Pedido) {
    unsafe {
        match p {
            Pedido::Mostrar => { let _ = ShowWindow(j(), if ABRIR_MAXIMIZADA.swap(false, SeqCst) { SW_SHOWMAXIMIZED } else if IsIconic(j()).as_bool() { SW_RESTORE } else { SW_SHOW }); let _ = SetForegroundWindow(j()); }
            Pedido::Esconder => { let _ = ShowWindow(j(), SW_HIDE); }
            Pedido::Alternar => return pedir(if visivel() && GetForegroundWindow() == j() { Pedido::Esconder } else { Pedido::Mostrar }),
            Pedido::Sair => { SAIR.store(true, SeqCst); std::thread::spawn(|| { std::thread::sleep(std::time::Duration::from_secs(5)); std::process::exit(0); }); }        // segurança: nunca fica preso
        }
    }
    if let Some(c) = CTX.get() { c.request_repaint(); }
}

const CHAVE: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const NOME: PCWSTR = w!("SolarMusicRust");
pub fn abre_com_windows() -> bool { unsafe { RegGetValueW(HKEY_CURRENT_USER, CHAVE, NOME, RRF_RT_REG_SZ, None, None, None).is_ok() } }
pub fn abrir_com_windows(sim: bool) -> bool {
    unsafe {
        if sim {
            let Ok(e) = std::env::current_exe() else { return false };
            let t = HSTRING::from(format!("\"{}\" --oculto", e.display()));
            let b: Vec<u8> = t.iter().chain(&[0]).flat_map(|c| c.to_le_bytes()).collect();
            let _ = RegSetKeyValueW(HKEY_CURRENT_USER, CHAVE, NOME, REG_SZ.0, Some(b.as_ptr().cast()), b.len() as u32);
        } else { let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, CHAVE, NOME); }
    }
    abre_com_windows()
}

// ---------------------------------------------------------------- ícone perto do relógio

use tray_icon::{TrayIcon, TrayIconBuilder, TrayIconEvent, MouseButton, MouseButtonState, menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem}};
pub struct Bandeja { icone: TrayIcon, musica: MenuItem, tocar: MenuItem, prox: MenuItem, ant: MenuItem, chave: String }

pub fn bandeja(app: std::sync::Arc<crate::app::App>) -> Option<Bandeja> {
    let i = image::load_from_memory(include_bytes!("../icone.png")).ok()?.thumbnail(32, 32).to_rgba8();
    let (w, h) = i.dimensions();
    let m = Menu::new();
    let item = |t: &str, id: &str, on: bool| MenuItem::with_id(id, t, on, None);
    let (musica, tocar, prox, ant) = (item("Nada tocando", "-", false), item("Tocar", "toggle-play", false), item("Próxima", "next", false), item("Anterior", "previous", false));
    m.append_items(&[&musica, &PredefinedMenuItem::separator(), &tocar, &prox, &ant, &PredefinedMenuItem::separator(), &item("Abrir a janela", "abrir", true), &item("Sair", "sair", true)]).ok()?;
    let icone = TrayIconBuilder::new().with_menu(Box::new(m)).with_menu_on_left_click(false).with_tooltip("SolarMusic").with_icon(tray_icon::Icon::from_rgba(i.into_raw(), w, h).ok()?).build().ok()?;
    TrayIconEvent::set_event_handler(Some(|e| if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e { pedir(Pedido::Alternar); }));
    MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |e: MenuEvent| match e.id().as_ref() {
        "abrir" => pedir(Pedido::Mostrar), "sair" => pedir(Pedido::Sair),
        "toggle-play" => app.comando("toggle-play", serde_json::json!({})), "next" => app.comando("next", serde_json::json!({})), "previous" => app.comando("previous", serde_json::json!({})), _ => {}
    })));
    Some(Bandeja { icone, musica, tocar, prox, ant, chave: String::new() })
}
impl Bandeja {
    pub fn atualizar(&mut self, titulo: &str, artista: &str, pausado: bool) {
        let chave = format!("{titulo}|{artista}|{pausado}");
        if chave == self.chave { return; }
        self.chave = chave;
        let tem = !titulo.is_empty();
        let curto = |t: &str, n: usize| if t.chars().count() > n { t.chars().take(n - 1).collect::<String>() + "…" } else { t.to_string() };
        self.musica.set_text(if tem { curto(titulo, 45).replace('&', "&&") } else { "Nada tocando".into() });
        self.tocar.set_text(if pausado { "Tocar" } else { "Pausar" });
        for i in [&self.tocar, &self.prox, &self.ant] { i.set_enabled(tem); }
        let _ = self.icone.set_tooltip(Some(if tem { format!("{}\n{}", curto(titulo, 60), curto(artista, 50)) } else { "SolarMusic".into() }));
    }
}
