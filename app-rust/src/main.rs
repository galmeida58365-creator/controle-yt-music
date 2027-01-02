#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod app; mod capas; mod dados; mod discord; mod fotos; mod janela; mod letras; mod motor; mod servidor; mod tela;
#[cfg(debug_assertions)] mod roteiro;
use std::path::PathBuf;
use windows::{Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MessageBoxW}, core::{HSTRING, w}};

// SolarMusic em Rust. "--oculto" abre só com o ícone perto do relógio; "--sair" fecha o que já está aberto.
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let pega = |k: &str| a.iter().position(|x| x == k).and_then(|i| a.get(i + 1)).cloned();
    let tem = |k: &str| a.iter().any(|x| x == k);
    let dados = pega("--dados").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(std::env::var_os("LOCALAPPDATA").expect("LOCALAPPDATA")).join("SolarMusicRust"));
    let _ = std::fs::create_dir_all(&dados);
    // se o app quebrar, o motivo fica em erro.txt, na pasta de dados
    let (arq, padrao) = (dados.join("erro.txt"), std::panic::take_hook());
    std::panic::set_hook(Box::new(move |i| { let _ = std::fs::write(&arq, format!("SolarMusic {}\n{i}\n{}", env!("CARGO_PKG_VERSION"), std::backtrace::Backtrace::force_capture())); padrao(i); }));
    #[cfg(debug_assertions)]
    if let Some(r) = pega("--roteiro") { return roteiro::rodar(&r, &dados); }
    let porta = pega("--porta").and_then(|p| p.parse().ok()).unwrap_or(5000);
    if servidor::ja_aberto(porta, if tem("--sair") { "sair" } else { "mostrar" }) || tem("--sair") { return; }
    let app = app::App::novo(dados, tem("--mudo"));
    servidor::ligar(&app, porta);
    if let Err(e) = tela::abrir(app.clone(), tem("--oculto")) { unsafe { MessageBoxW(None, &HSTRING::from(format!("Não consegui abrir a janela: {e}")), w!("SolarMusic"), MB_ICONERROR); } }
    app.encerrar();
}
