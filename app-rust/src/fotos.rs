// Capas na tela: baixa em segundo plano, guarda as que estão sendo vistas e solta as antigas.
use crate::{app::App, capas};
use eframe::egui::*;
use std::{collections::HashMap, sync::{Arc, Condvar, Mutex, mpsc::{Receiver, channel}}};

type Chave = (String, u32);
struct Foto { quadro: u64, textura: Option<TextureHandle>, cor: Option<Color32> }
pub struct Fotos { mapa: HashMap<Chave, Foto>, pilha: Arc<(Mutex<Vec<Chave>>, Condvar)>, recebe: Receiver<(Chave, Option<(ColorImage, Option<Color32>)>)>, quadro: u64 }

/// A cor mais viva da capa, clareada para servir de destaque
fn cor_viva(i: &image::RgbImage) -> Option<Color32> {
    let m = image::imageops::thumbnail(i, 24, 24);
    let (mut s, mut peso) = ([0f32; 3], 0f32);
    for p in m.pixels() { let (a, b) = (*p.0.iter().max()? as f32, *p.0.iter().min()? as f32); let w = ((a - b) / a.max(1.)).powi(2) * (a / 255.); for k in 0..3 { s[k] += p.0[k] as f32 * w; } peso += w; }
    if peso < 6. { return None; }          // capa sem cor: fica com a do tema
    let c = s.map(|x| x / peso);
    let maior = c.iter().cloned().fold(1., f32::max);
    let c = c.map(|x| (x / maior * 255. * 0.8 + 255. * 0.2).min(255.) as u8);
    Some(Color32::from_rgb(c[0], c[1], c[2]))
}
impl Fotos {
    pub fn novo(app: &Arc<App>) -> Self {
        let (manda, recebe) = channel();
        let pilha: Arc<(Mutex<Vec<Chave>>, Condvar)> = Default::default();
        for _ in 0..4 {
            let (p, m, a) = (pilha.clone(), manda.clone(), app.clone());
            std::thread::spawn(move || loop {
                let k = { let mut g = p.0.lock().unwrap(); loop { if let Some(k) = g.pop() { break k; } g = p.1.wait(g).unwrap(); } };        // a última pedida primeiro: é a que está na tela
                let i = a.capas.pegar(&k.0, k.1).and_then(|c| capas::abrir(&c.0, k.1)).map(|i| (ColorImage::from_rgb([i.width() as usize, i.height() as usize], &i), if k.1 >= 300 { cor_viva(&i) } else { None }));
                if m.send((k, i)).is_err() { return; }
                a.redesenhar();
            });
        }
        Self { mapa: HashMap::new(), pilha, recebe, quadro: 0 }
    }
    pub fn comecar(&mut self, ctx: &Context) {
        self.quadro += 1;
        while let Ok((k, i)) = self.recebe.try_recv() { if let Some(f) = self.mapa.get_mut(&k) { if let Some((i, cor)) = i { f.textura = Some(ctx.load_texture("capa", i, TextureOptions::LINEAR)); f.cor = cor; } } }
        if self.mapa.len() > 140 { let lim = self.quadro.saturating_sub(90); self.mapa.retain(|_, f| f.quadro > lim); }
    }
    /// Janela escondida: devolve a memória das capas
    pub fn soltar(&mut self) { self.mapa.clear(); self.pilha.0.lock().unwrap().clear(); }
    fn pegar(&mut self, url: &str, lado: u32) -> Option<(TextureId, Option<Color32>)> {
        if url.is_empty() { return None; }
        let k = (url.to_string(), lado);
        let q = self.quadro;
        let f = self.mapa.entry(k.clone()).or_insert_with(|| { self.pilha.0.lock().unwrap().push(k); self.pilha.1.notify_one(); Foto { quadro: q, textura: None, cor: None } });
        f.quadro = q;
        f.textura.as_ref().map(|t| (t.id(), f.cor))
    }
    pub fn cor(&mut self, url: &str) -> Option<Color32> { self.pegar(url, 544).and_then(|x| x.1) }
    pub fn desenhar(&mut self, p: &Painter, r: Rect, url: &str, canto: f32, fundo: Color32) {
        if !p.clip_rect().intersects(r) { return; }
        let px = r.width() * p.ctx().pixels_per_point();
        let lado = if px <= 70. { 72 } else if px <= 130. { 128 } else if px <= 260. { 256 } else { 544 };
        match self.pegar(url, lado) {
            Some((t, _)) => { p.add(epaint::RectShape::filled(r, canto, Color32::WHITE).with_texture(t, Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)))); }
            None => { p.rect_filled(r, canto, fundo); }
        }
    }
}
