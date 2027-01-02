// Baixa as capas dos servidores do Google e guarda as últimas na memória.
use std::{collections::HashMap, sync::{Arc, Mutex}};

const HOSTS: [&str; 4] = [".googleusercontent.com", ".ytimg.com", ".ggpht.com", ".gstatic.com"];
type Pronta = Arc<(Vec<u8>, String)>;
pub struct Capas { rede: ureq::Agent, guardadas: Mutex<(u64, HashMap<String, (u64, Pronta)>)> }

/// Só imagens do Google/YouTube, e já no tamanho pedido
pub fn endereco(u: &str, lado: u32) -> Option<String> {
    let r = u.strip_prefix("https://")?;
    let host = r.split(['/', '?', '#']).next()?;
    if host.contains([':', '@', '\\']) || !HOSTS.iter().any(|h| host.ends_with(h)) || u.chars().any(|c| c.is_whitespace() || c.is_control()) { return None; }
    // "...=w60-h60-l90-rj" -> "...=w300-h300-l90-rj"
    if let Some((a, b)) = u.rsplit_once("=w") { if !b.contains('/') && b.split_once("-h").is_some_and(|(w, _)| w.chars().all(|c| c.is_ascii_digit())) { return Some(format!("{a}=w{lado}-h{lado}-p-l90-rj")); } }
    Some(u.into())
}
impl Capas {
    pub fn nova() -> Self { Self { rede: crate::letras::rede(), guardadas: Default::default() } }
    pub fn pegar(&self, u: &str, lado: u32) -> Option<Pronta> {
        let u = endereco(u, lado.clamp(60, 720))?;
        { let g = &mut *self.guardadas.lock().unwrap(); g.0 += 1; if let Some(x) = g.1.get_mut(&u) { x.0 = g.0; return Some(x.1.clone()); } }
        let mut r = self.rede.get(&u).call().ok().filter(|r| r.status() == 200)?;
        let tipo = r.headers().get("content-type")?.to_str().ok()?.to_string();
        if !tipo.starts_with("image/") || tipo.contains("svg") { return None; }
        let d = r.body_mut().with_config().limit(6_000_000).read_to_vec().ok()?;
        let p = Arc::new((d, tipo));
        let g = &mut *self.guardadas.lock().unwrap();
        if g.1.len() >= 60 { if let Some(k) = g.1.iter().min_by_key(|x| x.1.0).map(|x| x.0.clone()) { g.1.remove(&k); } }
        g.1.insert(u, (g.0, p.clone()));
        Some(p)
    }
}
/// Abre a imagem e corta no meio, quadrada
pub fn abrir(d: &[u8], lado: u32) -> Option<image::RgbImage> {
    let mut l = image::ImageReader::new(std::io::Cursor::new(d)).with_guessed_format().ok()?;
    let mut lim = image::Limits::default();
    (lim.max_image_width, lim.max_image_height, lim.max_alloc) = (Some(5000), Some(5000), Some(120 << 20));
    l.limits(lim);
    let i = l.decode().ok()?;
    let m = i.width().min(i.height());
    let i = i.crop_imm((i.width() - m) / 2, (i.height() - m) / 2, m, m);
    Some(if m > lado { i.thumbnail_exact(lado, lado) } else { i }.to_rgb8())
}

#[cfg(test)]
mod testes {
    use super::endereco;
    #[test]
    fn so_do_google() {
        assert_eq!(endereco("https://yt3.googleusercontent.com/abc=w60-h60-l90-rj", 300).unwrap(), "https://yt3.googleusercontent.com/abc=w300-h300-p-l90-rj");
        assert_eq!(endereco("https://i.ytimg.com/vi/x/hq720.jpg?sqp=-oaymwEKCN", 300).unwrap(), "https://i.ytimg.com/vi/x/hq720.jpg?sqp=-oaymwEKCN");
        for u in ["http://i.ytimg.com/a", "https://mal.com/a", "https://i.ytimg.com.mal.com/a", "https://i.ytimg.com:80/a", "https://x@i.ytimg.com/a", "https://ytimg.com/a", "", "https://mal.com/?.ytimg.com"] { assert!(endereco(u, 300).is_none(), "{u}"); }
    }
}
