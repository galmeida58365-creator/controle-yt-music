// A janela do app: tudo desenhado pelo Rust, sem página web.
use crate::{app::{App, Carga, Sono}, dados::*, fotos::Fotos, janela::{self, Pedido}, letras::Letra};
use eframe::egui::*;
use serde_json::json;
use std::{sync::{Arc, atomic::Ordering::Relaxed}, time::{Duration, Instant}};

#[derive(Clone, PartialEq, Debug)]
pub enum Onde { Pagina(String, String), Busca(String, String) }
impl Onde { fn chave(&self) -> (String, String) { match self { Onde::Pagina(i, p) => (i.clone(), p.clone()), Onde::Busca(t, f) => (format!("busca:{t}"), f.clone()) } } }

#[derive(Clone, Copy)]
struct Cores { f1: Color32, f2: Color32, c1: Color32, c2: Color32, texto: Color32, fraco: Color32, borda: Color32, vidro: Color32, menu: Color32, tinta: Color32 }
fn branco(a: u8) -> Color32 { Color32::from_white_alpha(a) }
fn cores(neon: bool) -> Cores {
    let c = Color32::from_rgb;
    if neon { Cores { f1: c(12, 18, 48), f2: c(6, 8, 19), c1: c(58, 140, 230), c2: c(60, 220, 255), texto: c(242, 244, 250), fraco: c(163, 168, 186), borda: branco(23), vidro: branco(16), menu: c(20, 27, 58), tinta: c(4, 16, 31) } }
    else { Cores { f1: c(18, 18, 18), f2: c(8, 8, 8), c1: c(214, 214, 214), c2: c(255, 255, 255), texto: c(242, 242, 242), fraco: c(168, 168, 168), borda: branco(23), vidro: branco(18), menu: c(34, 34, 34), tinta: c(16, 16, 16) } }
}

// Ícones da fonte que já vem no Windows
mod ic { pub const TOCAR: &str = "\u{E768}"; pub const PAUSAR: &str = "\u{E769}"; pub const PROX: &str = "\u{E893}"; pub const ANT: &str = "\u{E892}"; pub const MISTURAR: &str = "\u{E8B1}"; pub const REPETIR: &str = "\u{E8EE}"; pub const REPETIR1: &str = "\u{E8ED}";
    pub const GOSTEI: &str = "\u{E8E1}"; pub const NAO_GOSTEI: &str = "\u{E8E0}"; pub const SOM: &str = "\u{E767}"; pub const MUDO: &str = "\u{E74F}"; pub const LETRA: &str = "\u{E720}"; pub const CELULAR: &str = "\u{E8EA}"; pub const EQ: &str = "\u{E9E9}"; pub const AJUSTES: &str = "\u{E713}";
    pub const INICIO: &str = "\u{E80F}"; pub const EXPLORAR: &str = "\u{E774}"; pub const BIBLIOTECA: &str = "\u{E8F1}"; pub const BUSCAR: &str = "\u{E721}"; pub const VOLTAR: &str = "\u{E72B}"; pub const AVANCAR: &str = "\u{E72A}"; pub const MAIS: &str = "\u{E712}"; pub const FILA: &str = "\u{E8FD}"; pub const FECHAR: &str = "\u{E711}";
    pub const ESQ: &str = "\u{E76B}"; pub const DIR: &str = "\u{E76C}"; pub const VIDEO: &str = "\u{E714}"; pub const PESSOA: &str = "\u{E77B}"; pub const ATUALIZAR: &str = "\u{E72C}"; }

fn forte(t: f32) -> FontId { FontId::new(t, FontFamily::Name("forte".into())) }
fn normal(t: f32) -> FontId { FontId::proportional(t) }
fn relogio(s: f64) -> String { let s = s.max(0.) as u64; if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) } }

/// Texto em até n linhas, com reticências no fim
fn caber(p: &Painter, t: &str, f: FontId, c: Color32, larg: f32, linhas: usize) -> Arc<Galley> {
    let mut j = text::LayoutJob::single_section(t.into(), TextFormat { font_id: f, color: c, ..Default::default() });
    j.wrap = text::TextWrapping { max_width: larg.max(10.), max_rows: linhas, break_anywhere: linhas == 1, overflow_character: Some('…') };
    p.layout_job(j)
}
fn icone(p: &Painter, c: Pos2, g: &str, t: f32, cor: Color32) { p.text(c, Align2::CENTER_CENTER, g, FontId::new(t, FontFamily::Name("icones".into())), cor); }
fn nomear(r: &Response, t: &str) { r.widget_info(|| WidgetInfo::labeled(Role::Button, true, t)); }
fn degrade(p: &Painter, r: Rect, a: Color32, b: Color32, deitado: bool) {
    let mut m = Mesh::default();
    let (x, y) = if deitado { (a, b) } else { (b, a) };
    for (q, c) in [(r.left_top(), a), (r.right_top(), if deitado { y } else { a }), (r.right_bottom(), b), (r.left_bottom(), if deitado { x } else { b })] { m.colored_vertex(q, c); }
    m.add_triangle(0, 1, 2); m.add_triangle(0, 2, 3);
    p.add(m);
}
/// Luz redonda que some nas bordas, como no tema Neon
fn luz(p: &Painter, c: Pos2, raio: f32, cor: Color32) {
    let mut m = Mesh::default();
    m.colored_vertex(c, cor);
    for i in 0..=48 { m.colored_vertex(c + raio * Vec2::angled(i as f32 / 48. * std::f32::consts::TAU), Color32::TRANSPARENT); }
    for i in 1..=48 { m.add_triangle(0, i, i + 1); }
    p.add(m);
}

pub struct Tela {
    pub app: Arc<App>, fotos: Fotos, bandeja: Option<janela::Bandeja>, cor: Cores, historia: Vec<Onde>, aqui: usize, busca: String, pedida: String, digitou: Option<Instant>, focar: bool,
    arrasta: Option<f64>, seguir: bool, linha: usize, colando: Option<(Musica, String)>, medida: f32, inicio_win: bool, oculto: bool, ag: Agora, abertas: std::collections::HashSet<String>,
    #[cfg(debug_assertions)] pub teste: Option<crate::roteiro::Teste>,
}

pub fn abrir(app: Arc<App>, oculto: bool) -> eframe::Result {
    let c = app.cfg().clone();
    let i = image::load_from_memory(include_bytes!("../icone.png")).unwrap().thumbnail(64, 64).to_rgba8();
    let (w, h) = i.dimensions();
    let mut v = ViewportBuilder::default().with_title("SolarMusic").with_icon(IconData { rgba: i.into_raw(), width: w, height: h }).with_inner_size(c.janela.map_or([1280., 800.], |j| [j[2].max(900.), j[3].max(520.)])).with_min_inner_size([900., 520.]).with_visible(!oculto);
    if let Some(j) = c.janela.filter(|j| j[0] > -50. && j[1] > -10. && j[0] < 6000. && j[1] < 3000.) { v = v.with_position([j[0], j[1]]); }
    // a biblioteca sempre mostra a janela no primeiro quadro: para começar escondido, ela nasce fora da tela e some em seguida
    if oculto { v = v.with_position([-30000., -30000.]); }
    if c.maximizada && !oculto { v = v.with_maximized(true); }
    let op = eframe::NativeOptions { viewport: v, persist_window: false, centered: c.janela.is_none() && !oculto, ..Default::default() };
    eframe::run_native("SolarMusic", op, Box::new(move |cc| Ok(Box::new(Tela::nova(cc, app, oculto)))))
}

impl Tela {
    fn nova(cc: &eframe::CreationContext, app: Arc<App>, oculto: bool) -> Self {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        if let Ok(RawWindowHandle::Win32(h)) = cc.window_handle().map(|h| h.as_raw()) { janela::JANELA.store(h.hwnd.get(), std::sync::atomic::Ordering::SeqCst); }
        let ctx = &cc.egui_ctx;
        let _ = janela::CTX.set(ctx.clone());
        let _ = app.ctx.set(ctx.clone());
        let mut f = FontDefinitions::default();
        let pasta = std::env::var("WINDIR").unwrap_or("C:\\Windows".into()) + "\\Fonts\\";
        for (nome, arqs, fam) in [("segoe", &["segoeui.ttf"][..], FontFamily::Proportional), ("segoe-forte", &["seguisb.ttf", "segoeuib.ttf"], FontFamily::Name("forte".into())), ("icones", &["SegoeIcons.ttf", "segmdl2.ttf"], FontFamily::Name("icones".into()))] {
            let mut lista = if nome == "icones" { vec![] } else { f.families[&FontFamily::Proportional].clone() };
            if let Some(d) = arqs.iter().find_map(|a| std::fs::read(format!("{pasta}{a}")).ok()) { f.font_data.insert(nome.into(), Arc::new(FontData::from_owned(d))); lista.insert(0, nome.into()); }
            if lista.is_empty() { lista = f.families[&FontFamily::Proportional].clone(); }
            f.families.insert(fam, lista);
        }
        ctx.set_fonts(f);
        ctx.set_theme(Theme::Dark);
        let a = app.clone();
        std::thread::spawn(move || loop {
            let liga = a.cfg().opcoes.visualizador && a.tela_visivel.load(Relaxed) && { let n = a.agora(); !n.pausado && !n.musica.video_id.is_empty() };
            if !liga { std::thread::sleep(Duration::from_millis(500)); continue; }
            if let Ok(v) = a.motor.chamar("__extras", "espectro", json!([48]), Duration::from_secs(3)) { *a.espectro.lock().unwrap() = serde_json::from_value(v).unwrap_or_default(); a.redesenhar(); }
            std::thread::sleep(Duration::from_millis(45));
        });
        let b = janela::bandeja(app.clone());
        let t = Self { fotos: Fotos::novo(&app), bandeja: b, cor: cores(true), historia: vec![Onde::Pagina("FEmusic_home".into(), String::new())], aqui: 0, busca: String::new(), pedida: String::new(), digitou: None, focar: false, arrasta: None, seguir: true, linha: usize::MAX, colando: None,
            medida: 0., inicio_win: janela::abre_com_windows(), oculto, ag: Agora::default(), abertas: Default::default(), #[cfg(debug_assertions)] teste: crate::roteiro::Teste::ler(), app };
        t.estilo(ctx);
        t
    }
    fn estilo(&self, ctx: &Context) {
        let c = self.cor;
        ctx.all_styles_mut(|s| {
            s.text_styles = [(TextStyle::Body, normal(14.5)), (TextStyle::Button, normal(14.5)), (TextStyle::Heading, forte(22.)), (TextStyle::Small, normal(12.5)), (TextStyle::Monospace, FontId::monospace(13.))].into();
            s.spacing.item_spacing = vec2(8., 6.);
            s.spacing.scroll = style::ScrollStyle { bar_width: 9., floating_width: 5., ..style::ScrollStyle::floating() };
            s.interaction.selectable_labels = false;
            let v = &mut s.visuals;
            v.override_text_color = Some(c.texto);
            v.window_fill = c.menu; v.panel_fill = Color32::TRANSPARENT; v.extreme_bg_color = Color32::from_black_alpha(90);
            v.window_stroke = Stroke::new(1., c.borda); v.menu_corner_radius = 12.into(); v.window_corner_radius = 16.into();
            v.selection.bg_fill = c.c1.gamma_multiply(0.55); v.hyperlink_color = c.c2;
        });
    }

    // ---- peças

    fn botao_icone(&self, ui: &mut Ui, g: &str, lado: f32, t: f32, dica: &str, cor: Color32) -> Response {
        let (r, x) = ui.allocate_exact_size(Vec2::splat(lado), Sense::click());
        nomear(&x, dica);
        if x.hovered() || x.has_focus() { ui.painter().circle_filled(r.center(), lado / 2., self.cor.vidro); }
        icone(ui.painter(), r.center(), g, t, if x.hovered() && cor == self.cor.fraco { self.cor.texto } else { cor });
        x.on_hover_text(dica).on_hover_cursor(CursorIcon::PointingHand)
    }
    fn botao(&self, ui: &mut Ui, g: &str, t: &str, cheio: bool) -> Response {
        let p = ui.painter().clone();
        let cor = if cheio { self.cor.tinta } else { self.cor.texto };
        let gal = p.layout_no_wrap(t.into(), forte(14.), cor);
        let extra = if g.is_empty() { 0. } else { 24. };
        let (r, x) = ui.allocate_exact_size(vec2(gal.size().x + extra + 32., 36.), Sense::click());
        nomear(&x, t);
        if cheio { p.rect_filled(r, 18., if x.hovered() { self.cor.c2 } else { self.cor.c1.lerp_to_gamma(self.cor.c2, 0.5) }); }
        else { p.rect(r, 18., if x.hovered() { branco(36) } else { self.cor.vidro }, Stroke::new(1., self.cor.borda), StrokeKind::Inside); }
        if !g.is_empty() { icone(&p, pos2(r.left() + 25., r.center().y), g, 13., cor); }
        p.galley(pos2(r.left() + 16. + extra, r.center().y - gal.size().y / 2.), gal, cor);
        x.on_hover_cursor(CursorIcon::PointingHand)
    }
    fn chip(&self, ui: &mut Ui, t: &str, ligado: bool) -> Response {
        let cor = if ligado { self.cor.tinta } else { self.cor.texto };
        let gal = ui.painter().layout_no_wrap(t.into(), if ligado { forte(13.5) } else { normal(13.5) }, cor);
        let (r, x) = ui.allocate_exact_size(vec2(gal.size().x + 26., 31.), Sense::click());
        nomear(&x, t);
        ui.painter().rect(r, 15.5, if ligado { self.cor.c2 } else if x.hovered() { branco(36) } else { self.cor.vidro }, Stroke::new(1., if ligado { Color32::TRANSPARENT } else { self.cor.borda }), StrokeKind::Inside);
        ui.painter().galley(r.center() - gal.size() / 2., gal, cor);
        x.on_hover_cursor(CursorIcon::PointingHand)
    }
    /// Cartão com título, explicação e a chavinha de ligar
    fn chave(&self, ui: &mut Ui, t: &str, d: &str, on: bool) -> bool {
        let larg = ui.available_width();
        let p = ui.painter().clone();
        let (a, b) = (caber(&p, t, forte(14.5), self.cor.texto, larg - 92., 2), caber(&p, d, normal(13.), self.cor.fraco, larg - 92., 4));
        let (r, x) = ui.allocate_exact_size(vec2(larg, a.size().y + b.size().y + 28.), Sense::click());
        x.widget_info(|| WidgetInfo::selected(Role::CheckBox, true, on, t));
        p.rect(r, 14., if x.hovered() { branco(28) } else { self.cor.vidro }, Stroke::new(1., self.cor.borda), StrokeKind::Inside);
        p.galley(r.min + vec2(15., 12.), a.clone(), self.cor.texto);
        p.galley(r.min + vec2(15., 14. + a.size().y), b, self.cor.fraco);
        let k = ui.ctx().animate_bool(x.id, on);
        let s = Rect::from_center_size(pos2(r.right() - 36., r.center().y), vec2(42., 24.));
        p.rect_filled(s, 12., branco(45).lerp_to_gamma(self.cor.c2, k));
        p.circle_filled(pos2(s.left() + 12. + 18. * k, s.center().y), 9., Color32::WHITE.lerp_to_gamma(self.cor.tinta, k));
        ui.add_space(2.);
        x.on_hover_cursor(CursorIcon::PointingHand).clicked()
    }
    /// Barrinha de arrastar. Devolve o valor novo (0 a 1) enquanto arrasta ou clica.
    fn barrinha(&self, ui: &mut Ui, tam: Vec2, v: f32, nome: &str) -> (Response, Option<f32>) {
        let (r, x) = ui.allocate_exact_size(tam, Sense::click_and_drag());
        x.widget_info(|| WidgetInfo::slider(true, v as f64, nome));
        let (l, d) = (r.left() + 7., r.right() - 7.);
        let p = ui.painter();
        let y = r.center().y;
        let t = |a: f32, b: f32, c: Color32| { p.rect_filled(Rect::from_min_max(pos2(a, y - 2.), pos2(b, y + 2.)), 2., c); };
        t(l, d, branco(45));
        let px = l + (d - l) * v.clamp(0., 1.);
        t(l, px, self.cor.c2);
        p.circle_filled(pos2(px, y), if x.hovered() || x.dragged() { 7. } else { 5.5 }, self.cor.texto);
        let novo = if x.dragged() || x.clicked() || x.drag_started() { x.interact_pointer_pos().map(|q| ((q.x - l) / (d - l)).clamp(0., 1.)) } else { None };
        (x.on_hover_cursor(CursorIcon::PointingHand), novo)
    }
    fn titulo(&self, ui: &mut Ui, t: &str) { ui.add_space(14.); ui.label(RichText::new(t).font(forte(13.)).color(self.cor.fraco)); ui.add_space(4.); }

    pub fn ir(&mut self, o: Onde) { if self.historia[self.aqui] == o { return; } self.historia.truncate(self.aqui + 1); self.historia.push(o); self.aqui += 1; }
    fn abrir_item(&mut self, i: &Item) { if !i.id.is_empty() { self.ir(Onde::Pagina(i.id.clone(), i.params.clone())); } else { self.app.tocar(i.lista.clone(), i.video.clone(), false); } }
    fn lista_de(i: &Item) -> Option<String> { if !i.lista.is_empty() { Some(i.lista.clone()) } else { i.id.strip_prefix("VL").map(Into::into) } }

    // ---- barra da esquerda

    fn lateral(&mut self, ui: &mut Ui) {
        ui.add_space(14.);
        ui.horizontal(|ui| { ui.add_space(8.); let (r, _) = ui.allocate_exact_size(vec2(26., 26.), Sense::hover()); let p = ui.painter(); p.circle_filled(r.center(), 7.5, Color32::from_rgb(255, 212, 59)); for k in 0..8 { let d = Vec2::angled(k as f32 * std::f32::consts::TAU / 8.); p.line_segment([r.center() + d * 10., r.center() + d * 12.5], Stroke::new(2., Color32::from_rgb(255, 212, 59))); } ui.label(RichText::new("SolarMusic").font(forte(18.))); });
        ui.add_space(12.);
        let onde = self.historia[self.aqui].clone();
        let linha = |s: &Self, ui: &mut Ui, g: &str, t: &str, on: bool| {
            let (r, x) = ui.allocate_exact_size(vec2(ui.available_width(), 42.), Sense::click());
            nomear(&x, t);
            if on || x.hovered() { ui.painter().rect_filled(r, 12., if on { s.cor.c1.gamma_multiply(0.28) } else { s.cor.vidro }); }
            icone(ui.painter(), pos2(r.left() + 23., r.center().y), g, 17., if on { s.cor.c2 } else { s.cor.texto });
            ui.painter().text(pos2(r.left() + 46., r.center().y), Align2::LEFT_CENTER, t, if on { forte(14.5) } else { normal(14.5) }, s.cor.texto);
            x.on_hover_cursor(CursorIcon::PointingHand).clicked()
        };
        for (g, t, id) in [(ic::INICIO, "Início", "FEmusic_home"), (ic::EXPLORAR, "Explorar", "FEmusic_explore"), (ic::BIBLIOTECA, "Biblioteca", "FEmusic_library_landing")] {
            if linha(self, ui, g, t, matches!(&onde, Onde::Pagina(i, _) if i == id)) { self.ir(Onde::Pagina(id.into(), String::new())); }
        }
        ui.add_space(6.);
        let y = ui.cursor().top();
        ui.painter().hline(ui.max_rect().x_range().shrink(8.), y, Stroke::new(1., self.cor.borda));
        ui.add_space(10.);
        let pronto = self.app.pronto.load(Relaxed);
        if pronto && !self.ag.logado {
            ui.label(RichText::new("Entre na sua conta para ver suas playlists e curtidas.").font(normal(13.5)).color(self.cor.fraco));
            ui.add_space(4.);
            if self.botao(ui, ic::PESSOA, "Entrar na conta", true).clicked() { self.app.entrar_na_conta(); }
            return;
        }
        let l = self.app.playlists.lock().unwrap().clone();
        ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 2.;
            for i in &l {
                let (r, x) = ui.allocate_exact_size(vec2(ui.available_width(), 50.), Sense::click());
                if !ui.is_rect_visible(r) { continue; }
                nomear(&x, &i.titulo);
                let on = matches!(&onde, Onde::Pagina(id, _) if *id == i.id);
                if on || x.hovered() { ui.painter().rect_filled(r, 10., if on { self.cor.c1.gamma_multiply(0.28) } else { self.cor.vidro }); }
                let p = ui.painter().clone();
                self.fotos.desenhar(&p, Rect::from_min_size(r.min + vec2(7., 6.), vec2(38., 38.)), &i.capa, 7., self.cor.vidro);
                let g = caber(&p, &i.titulo, normal(13.5), self.cor.texto, r.width() - 62., 1);
                p.galley(r.min + vec2(54., 7.), g, self.cor.texto);
                let s = caber(&p, &i.sub, normal(12.), self.cor.fraco, r.width() - 62., 1);
                p.galley(r.min + vec2(54., 26.), s, self.cor.fraco);
                let x = x.on_hover_cursor(CursorIcon::PointingHand);
                if x.clicked() { self.abrir_item(i); }
                self.menu(&x, i, true);
            }
        });
    }

    // ---- barra de cima

    fn topo(&mut self, ui: &mut Ui) {
        ui.add_space(10.);
        ui.horizontal(|ui| {
            let pode = (self.aqui > 0, self.aqui + 1 < self.historia.len());
            let c = |b: bool| if b { self.cor.texto } else { self.cor.fraco.gamma_multiply(0.45) };
            if self.botao_icone(ui, ic::VOLTAR, 36., 14., "Voltar", c(pode.0)).clicked() && pode.0 { self.aqui -= 1; }
            if self.botao_icone(ui, ic::AVANCAR, 36., 14., "Avançar", c(pode.1)).clicked() && pode.1 { self.aqui += 1; }
            ui.add_space(6.);
            let larg = (ui.available_width() - 60.).min(560.);
            let (r, _) = ui.allocate_exact_size(vec2(larg, 40.), Sense::hover());
            ui.painter().rect(r, 20., self.cor.vidro, Stroke::new(1., self.cor.borda), StrokeKind::Inside);
            icone(ui.painter(), pos2(r.left() + 22., r.center().y), ic::BUSCAR, 14., self.cor.fraco);
            let id = Id::unique("campo-busca");
            let e = ui.put(Rect::from_min_max(r.min + vec2(40., 4.), r.max - vec2(40., 4.)), TextEdit::singleline(&mut self.busca).id(id).frame(Frame::NONE).font(normal(15.)).align(Align2::LEFT_CENTER).hint_text("Buscar músicas, álbuns, artistas").desired_width(larg));
            if std::mem::take(&mut self.focar) { e.request_focus(); }
            if !self.busca.is_empty() { let mut u = ui.new_child(UiBuilder::new().max_rect(Rect::from_center_size(pos2(r.right() - 22., r.center().y), vec2(30., 30.)))); if self.botao_icone(&mut u, ic::FECHAR, 30., 11., "Limpar a busca", self.cor.fraco).clicked() { self.busca.clear(); self.focar = true; } }
            if e.changed() { self.digitou = Some(Instant::now()); ui.ctx().request_repaint_after(Duration::from_millis(260)); }
            if self.digitou.is_some_and(|t| t.elapsed() > Duration::from_millis(240)) { self.digitou = None; if self.busca.trim().len() > 1 { self.app.sugerir(self.busca.trim().to_string()); } }
            let mut vai = (e.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter))).then(|| self.busca.clone());
            let s = self.app.sugestoes.lock().unwrap().1.clone();
            let aberta = e.has_focus() && self.busca.trim().len() > 1 && !s.is_empty() && self.busca != self.pedida;
            let pop = Popup::from_response(&e).id(Id::unique("sugestoes")).open(aberta || (Popup::is_id_open(ui.ctx(), Id::unique("sugestoes")))).close_behavior(PopupCloseBehavior::IgnoreClicks).width(larg - 20.).gap(8.);
            if aberta { pop.show(|ui| { ui.set_min_width(larg - 30.); for t in &s { let (r, x) = ui.allocate_exact_size(vec2(ui.available_width(), 34.), Sense::click()); nomear(&x, t); if x.hovered() { ui.painter().rect_filled(r, 8., self.cor.vidro); } icone(ui.painter(), pos2(r.left() + 16., r.center().y), ic::BUSCAR, 12., self.cor.fraco); ui.painter().text(pos2(r.left() + 36., r.center().y), Align2::LEFT_CENTER, t, normal(14.5), self.cor.texto); if x.on_hover_cursor(CursorIcon::PointingHand).is_pointer_button_down_on() { vai = Some(t.clone()); } } }); }
            if let Some(t) = vai.map(|t| t.trim().to_string()).filter(|t| !t.is_empty()) { self.busca = t.clone(); self.pedida = t.clone(); e.surrender_focus(); self.ir(Onde::Busca(t, String::new())); }
        });
        ui.add_space(8.);
    }

    // ---- páginas

    fn pagina(&mut self, ui: &mut Ui) {
        let onde = self.historia[self.aqui].clone();
        let (id, params) = onde.chave();
        let p = match self.app.pagina(&id, &params) {
            Carga::Pronta(p) => p,
            Carga::Indo => { ui.add_space(ui.available_height() * 0.36); ui.vertical_centered(|ui| { ui.add(Spinner::new().size(34.).color(self.cor.c2)); ui.add_space(8.); ui.label(RichText::new(if self.app.pronto.load(Relaxed) { "Carregando..." } else { "Abrindo o YouTube Music..." }).color(self.cor.fraco)); if let Some(e) = self.app.motor.erro.lock().unwrap().clone() { ui.label(format!("O navegador do Windows (WebView2) não abriu: {e}")); } }); return; }
            Carga::Erro(e) => { ui.add_space(ui.available_height() * 0.36); ui.vertical_centered(|ui| { ui.label(RichText::new(e).font(normal(16.))); ui.add_space(8.); if self.botao(ui, ic::ATUALIZAR, "Tentar de novo", false).clicked() { self.app.esquecer(&id, &params); } }); return; }
        };
        ScrollArea::vertical().id_salt((&id, &params)).auto_shrink(false).show(ui, |ui| {
            ui.set_width(ui.available_width() - 10.);
            if let Onde::Busca(t, f) = &onde { self.filtros(ui, t, f); }
            if !p.titulo.is_empty() && id != "FEmusic_home" { self.cabecalho(ui, &p); }
            let vazia = p.secoes.iter().all(|s| s.itens.is_empty());
            if vazia && p.mais.is_empty() {
                ui.add_space(40.);
                ui.vertical_centered(|ui| ui.label(RichText::new(if matches!(onde, Onde::Busca(..)) { "Não achei nada com esse nome." } else if !self.ag.logado { "Entre na sua conta para ver esta página." } else { "Aqui ainda não tem nada." }).font(normal(16.)).color(self.cor.fraco)));
            }
            for (n, s) in p.secoes.iter().enumerate() {
                ui.push_id(n, |ui| self.secao(ui, s, &p, &format!("{id}|{n}")));
            }
            ui.add_space(10.);
            if !p.mais.is_empty() {
                let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 46.), Sense::hover());
                if ui.clip_rect().expand(700.).intersects(r) { self.app.mais(&id, &params, &p); }
            }
            ui.add_space(20.);
        });
    }
    fn filtros(&mut self, ui: &mut Ui, termo: &str, atual: &str) {
        // os filtros vêm na busca geral; nas outras, usa a lista que já foi lida
        let Carga::Pronta(g) = self.app.pagina(&format!("busca:{termo}"), "") else { return };
        ui.horizontal_wrapped(|ui| {
            if self.chip(ui, "Tudo", atual.is_empty()).clicked() { self.ir(Onde::Busca(termo.into(), String::new())); }
            for f in &g.filtros { if self.chip(ui, &f.nome, atual == f.params).clicked() { self.ir(Onde::Busca(termo.into(), f.params.clone())); } }
        });
        ui.add_space(4.);
    }
    fn cabecalho(&mut self, ui: &mut Ui, p: &Pagina) {
        if p.capa.is_empty() && p.tocar.is_none() { ui.add_space(6.); ui.label(RichText::new(&p.titulo).font(forte(28.))); return; }
        let lado = if p.artista { 168. } else { 196. };
        ui.add_space(6.);
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(Vec2::splat(lado), Sense::hover());
            let q = ui.painter().clone();
            self.fotos.desenhar(&q, r, &p.capa, if p.artista { lado / 2. } else { 16. }, self.cor.vidro);
            ui.add_space(14.);
            ui.vertical(|ui| {
                ui.set_width(ui.available_width());
                ui.add_space(8.);
                let g = caber(&q, &p.titulo, forte(30.), self.cor.texto, ui.available_width(), 2);
                let (r, _) = ui.allocate_exact_size(g.size(), Sense::hover());
                q.galley(r.min, g, self.cor.texto);
                for t in [&p.sub, &p.sub2] { if !t.is_empty() { let g = caber(&q, t, normal(14.), self.cor.fraco, ui.available_width(), 2); let (r, _) = ui.allocate_exact_size(g.size(), Sense::hover()); q.galley(r.min, g, self.cor.fraco); } }
                if !p.descricao.is_empty() { let g = caber(&q, &p.descricao, normal(13.), self.cor.fraco, ui.available_width().min(760.), 2); let (r, x) = ui.allocate_exact_size(g.size(), Sense::hover()); q.galley(r.min, g, self.cor.fraco); x.on_hover_text(&p.descricao); }
                ui.add_space(6.);
                let primeira = p.secoes.iter().filter(|s| s.faixas).flat_map(|s| &s.itens).find(|i| !i.video.is_empty());
                let lista = p.tocar.as_ref().map(|t| t.lista.clone()).filter(|l| !l.is_empty()).or_else(|| p.id.strip_prefix("VL").map(Into::into)).or_else(|| primeira.map(|i| i.lista.clone())).unwrap_or_default();
                let video = p.tocar.as_ref().map(|t| t.video.clone()).unwrap_or_default();
                if !lista.is_empty() || !video.is_empty() {
                    ui.horizontal(|ui| {
                        if self.botao(ui, ic::TOCAR, "Tocar", true).clicked() { self.app.tocar(lista.clone(), video.clone(), false); }
                        if !p.artista && self.botao(ui, ic::MISTURAR, "Aleatório", false).clicked() { self.app.tocar(lista.clone(), video.clone(), true); }
                    });
                }
            });
        });
        ui.add_space(8.);
    }
    fn secao(&mut self, ui: &mut Ui, s: &Secao, p: &Pagina, chave: &str) {
        let grade = !s.faixas && p.secoes.len() == 1;
        if !s.titulo.is_empty() || s.mais.is_some() {
            ui.add_space(16.);
            ui.horizontal(|ui| {
                ui.label(RichText::new(&s.titulo).font(forte(20.)));
                if let Some(m) = &s.mais { ui.with_layout(Layout::right_to_left(Align::Center), |ui| if self.chip(ui, "Ver tudo", false).clicked() { self.ir(Onde::Pagina(m.id.clone(), m.params.clone())); }); }
            });
            ui.add_space(4.);
        }
        if s.faixas && !(p.id == "FEmusic_home" && s.itens.len() > 4) { for (n, i) in s.itens.iter().enumerate() { let w = ui.available_width(); let (r, x) = ui.allocate_exact_size(vec2(w, 56.), Sense::click()); self.faixa(ui, r, x, i, n); } return; }
        if s.faixas {        // início: as escolhas rápidas em colunas
            let col = (ui.available_width() / 380.).floor().clamp(1., 4.) as usize;
            let w = (ui.available_width() - 10. * (col as f32 - 1.)) / col as f32;
            let lin = 4.min(s.itens.len().div_ceil(col));
            for l in 0..lin { ui.horizontal(|ui| { ui.spacing_mut().item_spacing.x = 10.; for c in 0..col { let n = c * lin + l; if let Some(i) = s.itens.get(n) { let (r, x) = ui.allocate_exact_size(vec2(w, 56.), Sense::click()); self.faixa(ui, r, x, i, n); } } }); }
            return;
        }
        if s.itens.iter().all(|i| i.tipo == "genero") {
            let toda = self.abertas.contains(chave);
            ui.horizontal_wrapped(|ui| for i in s.itens.iter().take(if toda { 999 } else { 18 }) { if self.chip(ui, &i.titulo, false).clicked() { self.abrir_item(i); } });
            if s.itens.len() > 18 && !toda && self.botao(ui, "", "Mostrar todos", false).clicked() { self.abertas.insert(chave.into()); }
            return;
        }
        if grade {
            let n = ((ui.available_width() + 14.) / 184.).floor().max(1.) as usize;
            for l in s.itens.chunks(n) { ui.horizontal(|ui| { ui.spacing_mut().item_spacing.x = 14.; for i in l { self.cartao(ui, i); } }); ui.add_space(8.); }
            return;
        }
        let id = ui.scope_id().with("carrossel");
        let desloca: f32 = ui.data(|d| d.get_temp(id)).unwrap_or(-1.);
        let mut a = ScrollArea::horizontal().id_salt("c").auto_shrink([false, true]).scroll_bar_visibility(scroll_area::ScrollBarVisibility::AlwaysHidden).scroll_source(scroll_area::ScrollSource { mouse_wheel: false, ..scroll_area::ScrollSource::ALL });
        if desloca >= 0. { a = a.horizontal_scroll_offset(desloca); ui.data_mut(|d| d.insert_temp(id, -1f32)); }
        let o = a.show(ui, |ui| ui.horizontal(|ui| { ui.spacing_mut().item_spacing.x = 14.; for i in &s.itens { self.cartao(ui, i); } }));
        // setas nas pontas, só quando tem mais para aquele lado
        let (r, x, max) = (o.inner_rect, o.state.clamped_offset().x, o.content_size.x - o.inner_rect.width());
        if ui.rect_contains_pointer(r) && max > 4. {
            for (cabe, g, px, novo, dica) in [(x > 2., ic::ESQ, r.left() + 22., x - r.width() * 0.8, "Ver anteriores"), (x < max - 2., ic::DIR, r.right() - 22., x + r.width() * 0.8, "Ver mais")] {
                if !cabe { continue; }
                let b = Rect::from_center_size(pos2(px, r.top() + 85.), Vec2::splat(40.));
                let y = ui.interact(b, id.with(g), Sense::click());
                nomear(&y, dica);
                ui.painter().circle(b.center(), 20., if y.hovered() { self.cor.c1 } else { self.cor.menu }, Stroke::new(1., self.cor.borda));
                icone(ui.painter(), b.center(), g, 14., self.cor.texto);
                if y.on_hover_cursor(CursorIcon::PointingHand).clicked() { ui.data_mut(|d| d.insert_temp(id, novo.clamp(0., max))); ui.ctx().request_repaint(); }
            }
        }
    }
    fn cartao(&mut self, ui: &mut Ui, i: &Item) {
        let (r, x) = ui.allocate_exact_size(vec2(170., 232.), Sense::click());
        if !ui.is_rect_visible(r) { return; }
        nomear(&x, &i.titulo);
        let p = ui.painter().clone();
        let c = Rect::from_min_size(r.min, vec2(170., 170.));
        let redonda = i.tipo == "artista";
        self.fotos.desenhar(&p, c, &i.capa, if redonda { 85. } else { 14. }, self.cor.vidro);
        let lista = Self::lista_de(i).filter(|_| !redonda);
        let por_cima = ui.rect_contains_pointer(r);
        if por_cima { p.rect_filled(c, if redonda { 85. } else { 14. }, Color32::from_black_alpha(70)); }
        if por_cima && (lista.is_some() || !i.video.is_empty()) {
            let b = Rect::from_center_size(c.right_bottom() - vec2(28., 28.), Vec2::splat(42.));
            let y = ui.interact(b, x.id.with("tocar"), Sense::click());
            nomear(&y, &format!("Tocar {}", i.titulo));
            p.circle_filled(b.center(), 21., if y.hovered() { self.cor.c2 } else { self.cor.texto });
            icone(&p, b.center() + vec2(1., 0.), ic::TOCAR, 16., self.cor.tinta);
            if y.on_hover_cursor(CursorIcon::PointingHand).clicked() { self.app.tocar(lista.clone().unwrap_or_default(), i.video.clone(), false); }
        }
        let g = caber(&p, &i.titulo, forte(14.), self.cor.texto, 168., 2);
        let alt = g.size().y;
        let ao = |g: &Arc<Galley>| if redonda { (170. - g.size().x) / 2. } else { 0. };
        p.galley(pos2(r.left() + ao(&g), c.bottom() + 7.), g, self.cor.texto);
        let s = caber(&p, &i.sub, normal(12.5), self.cor.fraco, 168., if alt > 24. { 1 } else { 2 });
        p.galley(pos2(r.left() + ao(&s), c.bottom() + 9. + alt), s, self.cor.fraco);
        let x = x.on_hover_cursor(CursorIcon::PointingHand);
        if x.clicked() { self.abrir_item(i); }
        self.menu(&x, i, true);
    }
    fn faixa(&mut self, ui: &mut Ui, r: Rect, x: Response, i: &Item, n: usize) {
        if !ui.is_rect_visible(r) { return; }
        nomear(&x, &format!("{}, {}", i.titulo, i.sub));
        let p = ui.painter().clone();
        let esta = !i.video.is_empty() && i.video == self.ag.musica.video_id;
        let por_cima = ui.rect_contains_pointer(r);
        if por_cima || esta { p.rect_filled(r, 10., if esta { self.cor.c1.gamma_multiply(0.25) } else { self.cor.vidro }); }
        let c = Rect::from_min_size(r.min + vec2(8., 6.), vec2(44., 44.));
        if i.capa.is_empty() { if !por_cima && !esta { p.text(c.center(), Align2::CENTER_CENTER, (if i.numero > 0 { i.numero as usize } else { n + 1 }).to_string(), normal(14.5), self.cor.fraco); } }
        else { self.fotos.desenhar(&p, c, &i.capa, if i.tipo == "artista" { 22. } else { 8. }, self.cor.vidro); if por_cima || esta { p.rect_filled(c, if i.tipo == "artista" { 22. } else { 8. }, Color32::from_black_alpha(130)); } }
        if (por_cima || esta) && !i.video.is_empty() { icone(&p, c.center(), if esta && !self.ag.pausado { ic::SOM } else { ic::TOCAR }, 16., if esta { self.cor.c2 } else { Color32::WHITE }); }
        let fim = r.right() - if i.dur.is_empty() { 52. } else { 100. };
        let larg = fim - c.right() - 14.;
        let cor = if i.cinza { self.cor.fraco.gamma_multiply(0.6) } else if esta { self.cor.c2 } else { self.cor.texto };
        let g = caber(&p, &i.titulo, forte(14.5), cor, larg, 1);
        p.galley(pos2(c.right() + 13., if i.sub.is_empty() { r.center().y - g.size().y / 2. } else { r.top() + 9. }), g, cor);
        let g = caber(&p, &i.sub, normal(13.), self.cor.fraco, larg, 1);
        p.galley(pos2(c.right() + 13., r.top() + 30.), g, self.cor.fraco);
        if !i.dur.is_empty() { p.text(pos2(r.right() - 50., r.center().y), Align2::RIGHT_CENTER, &i.dur, normal(13.), self.cor.fraco); }
        let b = Rect::from_center_size(pos2(r.right() - 24., r.center().y), Vec2::splat(34.));
        if por_cima || Popup::is_id_open(ui.ctx(), Popup::default_response_id(&x)) {
            let y = ui.interact(b, x.id.with("mais"), Sense::click());
            nomear(&y, "Mais opções");
            if y.hovered() { p.circle_filled(b.center(), 17., branco(30)); }
            icone(&p, b.center(), ic::MAIS, 15., self.cor.texto);
            let i2 = i.clone();
            Popup::menu(&y).show(|ui| self.itens_menu(ui, &i2));
            if y.clicked() { return; }
        }
        let x = x.on_hover_cursor(CursorIcon::PointingHand);
        if x.clicked() && !i.cinza { if esta { self.app.comando("toggle-play", json!({})); } else { self.abrir_item(i); } }
        self.menu(&x, i, false);
    }
    fn menu(&mut self, r: &Response, i: &Item, _lista: bool) { let i = i.clone(); Popup::context_menu(r).show(|ui| self.itens_menu(ui, &i)); }
    fn itens_menu(&mut self, ui: &mut Ui, i: &Item) {
        ui.set_min_width(210.);
        ui.spacing_mut().button_padding = vec2(12., 8.);
        let item = |ui: &mut Ui, t: &str| ui.add(Button::new(t).frame_when_inactive(false).min_size(vec2(210., 34.))).clicked();
        if !i.video.is_empty() {
            if item(ui, "Tocar agora") { self.app.tocar(i.lista.clone(), i.video.clone(), false); ui.close(); }
            if item(ui, "Tocar a seguir") { self.app.na_fila(i.video.clone(), true); ui.close(); }
            if item(ui, "Colocar no fim da fila") { self.app.na_fila(i.video.clone(), false); ui.close(); }
            if !i.artista.is_empty() && item(ui, "Ir para o artista") { self.ir(Onde::Pagina(i.artista.clone(), String::new())); ui.close(); }
            if !i.album.is_empty() && item(ui, "Ir para o álbum") { self.ir(Onde::Pagina(i.album.clone(), String::new())); ui.close(); }
            if item(ui, "Copiar o link") { ui.ctx().copy_text(format!("https://music.youtube.com/watch?v={}", i.video)); self.app.avisar("Link copiado"); ui.close(); }
        } else {
            if let Some(l) = Self::lista_de(i).filter(|_| i.tipo != "artista") { if item(ui, "Tocar") { self.app.tocar(l.clone(), String::new(), false); ui.close(); } if item(ui, "Tocar no aleatório") { self.app.tocar(l, String::new(), true); ui.close(); } }
            if !i.id.is_empty() && item(ui, "Abrir") { self.abrir_item(i); ui.close(); }
        }
    }

    // ---- barra do player

    fn player(&mut self, ui: &mut Ui) {
        let r = ui.max_rect();
        let m = self.ag.musica.clone();
        let tem = !m.video_id.is_empty();
        let p = ui.painter().clone();
        p.rect_filled(r, 0., Color32::from_black_alpha(95));
        // linha do tempo, na beirada de cima
        let t = self.arrasta.unwrap_or_else(|| self.app.tempo());
        let total = m.song_duration.max(0.);
        let zona = Rect::from_min_max(pos2(r.left(), r.top() - 6.), pos2(r.right(), r.top() + 9.));
        let x = ui.interact(zona, Id::unique("tempo"), if tem && total > 0. && !self.ag.anuncio { Sense::click_and_drag() } else { Sense::hover() });
        x.widget_info(|| WidgetInfo::slider(true, t, "Tempo da música"));
        let grosso = if x.hovered() || x.dragged() { 5. } else { 3. };
        let k = if total > 0. { (t / total).clamp(0., 1.) as f32 } else { 0. };
        p.rect_filled(Rect::from_min_size(r.min, vec2(r.width(), grosso)), 0., branco(30));
        if k > 0. { let f = Rect::from_min_size(r.min, vec2(r.width() * k, grosso)); if self.ag.anuncio { p.rect_filled(f, 0., Color32::from_rgb(255, 212, 59)); } else { degrade(&p, f, self.cor.c1, self.cor.c2, true); } }
        if x.hovered() || x.dragged() { p.circle_filled(pos2(r.left() + r.width() * k, r.top() + 2.), 7., self.cor.texto); }
        if let Some(q) = x.hover_pos().or(x.interact_pointer_pos()).filter(|_| total > 0.) {
            let s = ((q.x - r.left()) / r.width()).clamp(0., 1.) as f64 * total;
            if x.drag_started() || x.dragged() { self.arrasta = Some(s); }
            else if x.clicked() { self.app.comando("seek-to", json!({ "seconds": s })); }
            x.clone().on_hover_text_at_pointer(relogio(s));
        }
        if x.drag_stopped() { if let Some(s) = self.arrasta.take() { self.app.comando("seek-to", json!({ "seconds": s })); } }

        let meio = r.center().y + 2.;
        let na = |ui: &mut Ui, x: f32, l: f32| ui.new_child(UiBuilder::new().max_rect(Rect::from_center_size(pos2(x, meio), Vec2::splat(l))));
        let cor = if tem { self.cor.texto } else { self.cor.fraco.gamma_multiply(0.5) };
        if self.botao_icone(&mut na(ui, r.left() + 34., 40.), ic::ANT, 40., 17., "Anterior", cor).clicked() && tem { self.app.comando("previous", json!({})); }
        {
            let b = Rect::from_center_size(pos2(r.left() + 84., meio), Vec2::splat(48.));
            let x = ui.interact(b, Id::unique("play"), Sense::click());
            let nome = if self.ag.pausado || !tem { "Tocar" } else { "Pausar" };
            nomear(&x, nome);
            p.circle_filled(b.center(), if x.hovered() { 24.5 } else { 23. }, if tem { self.cor.c1.lerp_to_gamma(self.cor.c2, if x.hovered() { 1. } else { 0.5 }) } else { self.cor.vidro });
            icone(&p, b.center(), if self.ag.pausado || !tem { ic::TOCAR } else { ic::PAUSAR }, 19., if tem { self.cor.tinta } else { self.cor.fraco });
            if x.on_hover_text(nome).on_hover_cursor(CursorIcon::PointingHand).clicked() && tem { self.app.comando("toggle-play", json!({})); }
        }
        if self.botao_icone(&mut na(ui, r.left() + 134., 40.), ic::PROX, 40., 17., "Próxima", cor).clicked() && tem { self.app.comando("next", json!({})); }
        let mut esq = r.left() + 164.;
        if tem && r.width() > 820. { p.text(pos2(esq, meio), Align2::LEFT_CENTER, if self.ag.anuncio { "Anúncio".into() } else { format!("{} / {}", relogio(t), relogio(total)) }, normal(13.), self.cor.fraco); esq += 100.; }

        // direita: fila, letra não (fica na barra do lado), aleatório, repetir e volume
        let mut dir = r.right() - 20.;
        let v = self.ag.volume as f32 / 100.;
        let vol = Rect::from_center_size(pos2(dir - 55., meio), vec2(110., 30.));
        let mut u = ui.new_child(UiBuilder::new().max_rect(vol));
        let (x, novo) = self.barrinha(&mut u, vol.size(), if self.ag.mudo { 0. } else { v }, "Volume");
        if let Some(n) = novo { let n = (n * 100.).round(); if n != self.ag.volume as f32 || self.ag.mudo { self.ag.volume = n as f64; self.app.comando("volume", json!({ "volume": n })); } }
        x.on_hover_text(format!("Volume {}%", self.ag.volume as i32));
        dir -= 134.;
        if self.botao_icone(&mut na(ui, dir, 36.), if self.ag.mudo || self.ag.volume < 1. { ic::MUDO } else { ic::SOM }, 36., 16., if self.ag.mudo { "Ligar o som" } else { "Tirar o som" }, self.cor.texto).clicked() { self.app.comando("toggle-mute", json!({})); }
        if ui.rect_contains_pointer(Rect::from_min_max(pos2(dir - 20., r.top() + 10.), r.max)) {
            let (d, s) = ui.input(|i| (i.smooth_scroll_delta().y, i.modifiers.shift));
            self.medida += d;
            if self.medida.abs() > 24. { let n = (self.ag.volume + if self.medida > 0. { 1. } else { -1. } * if s { 1. } else { 2. }).clamp(0., 100.); self.medida = 0.; self.ag.volume = n; self.app.comando("volume", json!({ "volume": n })); }
        } else { self.medida = 0.; }
        let rep = self.ag.repetir.clone();
        dir -= 42.;
        if self.botao_icone(&mut na(ui, dir, 36.), if rep == "ONE" { ic::REPETIR1 } else { ic::REPETIR }, 36., 16., match rep.as_str() { "ONE" => "Repetindo esta música", "ALL" => "Repetindo a fila", _ => "Repetir" }, if rep == "ONE" || rep == "ALL" { self.cor.c2 } else { self.cor.fraco }).clicked() && tem { self.app.comando("switch-repeat", json!({ "iteration": 1 })); }
        dir -= 40.;
        if self.botao_icone(&mut na(ui, dir, 36.), ic::MISTURAR, 36., 16., "Embaralhar a fila", if self.ag.aleatorio { self.cor.c2 } else { self.cor.fraco }).clicked() && tem { self.app.comando("shuffle", json!({})); }
        dir -= 30.;
        if !tem { p.text(pos2((esq + dir) / 2., meio), Align2::CENTER_CENTER, "Escolha uma música para começar", normal(14.), self.cor.fraco); return; }

        // meio: capa, nomes e gostei
        let larg = (dir - esq - 20.).clamp(120., 560.);
        let x0 = esq + ((dir - esq) - larg) / 2.;
        let c = Rect::from_min_size(pos2(x0, meio - 24.), Vec2::splat(48.));
        self.fotos.desenhar(&p, c, &m.image_src, 8., self.cor.vidro);
        let g = caber(&p, &m.title, forte(14.5), self.cor.texto, larg - 48. - 90., 1);
        p.galley(pos2(c.right() + 12., meio - 20.), g, self.cor.texto);
        let g = caber(&p, &m.artist, normal(13.), self.cor.fraco, larg - 48. - 90., 1);
        p.galley(pos2(c.right() + 12., meio + 1.), g, self.cor.fraco);
        for (g, dx, nome, qual) in [(ic::NAO_GOSTEI, 60., "Não gostei", "DISLIKE"), (ic::GOSTEI, 22., "Gostei", "LIKE")] {
            let on = self.ag.gostei == qual;
            if self.botao_icone(&mut na(ui, x0 + larg - dx, 36.), g, 36., 16., nome, if on { self.cor.c2 } else { self.cor.fraco }).clicked() { self.app.comando(if qual == "LIKE" { "like" } else { "dislike" }, json!({ "alternar": true })); }
        }
    }

    // ---- barra e painel da direita

    fn atalhos(&mut self, ui: &mut Ui) {
        ui.add_space(12.);
        ui.spacing_mut().item_spacing.y = 4.;
        let aberto = self.app.cfg().painel.clone();
        for (g, t, id) in [(ic::LETRA, "Letra", "letra"), (ic::FILA, "Fila", "fila"), (ic::CELULAR, "Celular", "celular"), (ic::EQ, "Som", "som"), (ic::AJUSTES, "Ajustes", "ajustes")] {
            let on = aberto == id;
            let (r, x) = ui.allocate_exact_size(vec2(ui.available_width(), 56.), Sense::click());
            nomear(&x, t);
            let r = r.shrink2(vec2(5., 0.));
            if on || x.hovered() { ui.painter().rect_filled(r, 14., self.cor.vidro); }
            let c = if on { self.cor.c2 } else if x.hovered() { self.cor.texto } else { self.cor.fraco };
            icone(ui.painter(), pos2(r.center().x, r.top() + 21.), g, 19., c);
            ui.painter().text(pos2(r.center().x, r.bottom() - 12.), Align2::CENTER_CENTER, t, normal(11.5), c);
            if x.on_hover_cursor(CursorIcon::PointingHand).clicked() { let n = if on { String::new() } else { id.to_string() }; self.app.mudar(|c| c.painel = n); self.seguir = true; self.linha = usize::MAX; }
        }
    }
    fn painel(&mut self, ui: &mut Ui, qual: &str) {
        match qual {
            "letra" => self.letra(ui),
            "fila" => self.fila(ui),
            _ => {
                ui.add_space(16.);
                ui.label(RichText::new(match qual { "celular" => "Controlar pelo celular", "som" => "Som", _ => "Ajustes" }).font(forte(20.)));
                ui.add_space(8.);
                ScrollArea::vertical().id_salt(qual).auto_shrink(false).show(ui, |ui| { ui.set_width(ui.available_width() - 10.); match qual { "celular" => self.celular(ui), "som" => self.som(ui), _ => self.ajustes(ui) } ui.add_space(16.); });
            }
        }
    }
    fn letra(&mut self, ui: &mut Ui) {
        let m = self.ag.musica.clone();
        ui.add_space(16.);
        if m.video_id.is_empty() { ui.label(RichText::new("Letra").font(forte(20.))); ui.add_space(ui.available_height() * 0.35); ui.vertical_centered(|ui| ui.label(RichText::new("A letra aparece aqui quando você tocar uma música.").color(self.cor.fraco))); return; }
        let p = ui.painter().clone();
        let larg = ui.available_width();
        for (t, f, c) in [(&m.title, forte(19.), self.cor.texto), (&m.artist, normal(13.5), self.cor.fraco)] { let g = caber(&p, t, f, c, larg, 1); let (r, _) = ui.allocate_exact_size(vec2(larg, g.size().y), Sense::hover()); p.galley(r.min, g, c); }
        ui.add_space(6.);
        if let Some((de, texto)) = &mut self.colando {
            let (de, mut t) = (de.clone(), texto.clone());
            ui.label(RichText::new(format!("Letra de “{}”", de.title)).color(self.cor.fraco));
            let alt = ui.available_height() - 60.;
            ScrollArea::vertical().id_salt("colar").max_height(alt).show(ui, |ui| ui.add(TextEdit::multiline(&mut t).hint_text("Cole a letra aqui...").desired_width(f32::INFINITY).desired_rows(((alt - 20.) / 20.) as usize).margin(12.)));
            *texto = t.clone();
            ui.horizontal(|ui| {
                if self.botao(ui, "", "Salvar", true).clicked() { if t.trim().is_empty() { self.app.avisar("Cole a letra antes de salvar"); } else { self.app.letras.salvar(&de.video_id, &de.artist, &de.title, &t); self.app.letra_de_novo(); self.app.avisar("Letra salva"); self.colando = None; } }
                if self.botao(ui, "", "Cancelar", false).clicked() { self.colando = None; }
            });
            return;
        }
        let tam = self.app.cfg().fonte_letra;
        let mut acao = 0;
        match self.app.letra(&m.video_id) {
            Carga::Indo => { ui.add_space(ui.available_height() * 0.35); ui.vertical_centered(|ui| { ui.add(Spinner::new().size(28.).color(self.cor.c2)); ui.label(RichText::new("Procurando a letra...").color(self.cor.fraco)); }); }
            Carga::Erro(e) => { ui.add_space(ui.available_height() * 0.3); ui.vertical_centered(|ui| { ui.label(RichText::new(e).color(self.cor.fraco)); ui.add_space(6.); if self.botao(ui, ic::ATUALIZAR, "Tentar de novo", false).clicked() { acao = 2; } }); }
            Carga::Pronta(l) => {
                let pe = 84.;
                let alt = ui.available_height() - pe;
                if l.texto.is_empty() { ui.allocate_ui(vec2(larg, alt), |ui| { ui.add_space(alt * 0.35); ui.vertical_centered(|ui| ui.label(RichText::new("Não achei a letra desta música.\nVocê pode colar uma, e ela fica salva.").color(self.cor.fraco))); ui.add_space(ui.available_height()); }); }
                else { ui.allocate_ui(vec2(larg, alt), |ui| self.linhas(ui, &l, tam, alt)); }
                ui.horizontal(|ui| {
                    ui.label(RichText::new(if l.fonte.is_empty() { String::new() } else if l.linhas.is_empty() { l.fonte.clone() } else { format!("{} • acompanha a música", l.fonte) }).font(normal(12.5)).color(self.cor.fraco));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| { if self.chip(ui, "A+", false).on_hover_text("Aumentar a letra").clicked() { self.app.mudar(|c| c.fonte_letra = (c.fonte_letra + 2.).min(36.)); } if self.chip(ui, "A−", false).on_hover_text("Diminuir a letra").clicked() { self.app.mudar(|c| c.fonte_letra = (c.fonte_letra - 2.).max(14.)); } });
                });
                ui.horizontal(|ui| {
                    if self.chip(ui, if l.salva { "Editar letra" } else { "Colar letra" }, false).clicked() { acao = 1; }
                    if l.salva && self.chip(ui, "Apagar a salva", false).clicked() { acao = 3; }
                    if !l.link.is_empty() && self.chip(ui, "Letras.com", false).clicked() { ui.ctx().open_url(OpenUrl::new_tab(&l.link)); }
                });
                if acao == 1 { self.colando = Some((m.clone(), if l.salva { l.texto.clone() } else { String::new() })); }
                if acao == 3 { self.app.letras.salvar(&m.video_id, &m.artist, &m.title, ""); self.app.letra_de_novo(); self.app.avisar("Letra apagada"); }
            }
        }
        if acao == 2 { self.app.letra_de_novo(); }
    }
    fn linhas(&mut self, ui: &mut Ui, l: &Letra, tam: f32, alt: f32) {
        let tempos = !l.linhas.is_empty();
        let t = self.app.tempo() + 0.15;
        let atual = if tempos { l.linhas.iter().rposition(|x| x.0 <= t) } else { None };
        let quem = Id::unique(("letra", &self.ag.musica.video_id));
        // rolou com o mouse: para de seguir até pedir de volta
        if tempos && ui.rect_contains_pointer(ui.max_rect()) && ui.input(|i| i.smooth_scroll_delta().y.abs() > 0.5) { self.seguir = false; }
        ScrollArea::vertical().id_salt(quem).auto_shrink(false).max_height(alt).show(ui, |ui| {
            ui.set_width(ui.available_width() - 12.);
            if !tempos { ui.add_space(4.); ui.add(Label::new(RichText::new(&l.texto).font(normal(tam * 0.88)).line_height(Some(tam * 1.5))).wrap().selectable(true)); ui.add_space(30.); return; }
            ui.add_space(alt * 0.3);
            let p = ui.painter().clone();
            for (n, (q, x)) in l.linhas.iter().enumerate() {
                let on = atual == Some(n);
                let c = if on { self.cor.texto } else if atual.is_some_and(|a| n < a) { self.cor.fraco.gamma_multiply(0.55) } else { self.cor.fraco.gamma_multiply(0.85) };
                let g = caber(&p, if x.is_empty() { "♪" } else { x }, forte(tam), c, ui.available_width(), 6);
                let (r, y) = ui.allocate_exact_size(vec2(ui.available_width(), g.size().y + tam * 0.55), Sense::click());
                nomear(&y, x);
                if y.hovered() { p.rect_filled(r.expand2(vec2(6., 0.)), 8., self.cor.vidro); }
                p.galley(pos2(r.left(), r.center().y - g.size().y / 2.), g, c);
                if on && self.seguir && self.linha != n { ui.scroll_to_rect_animation(r, Some(Align::Center), style::ScrollAnimation::duration(0.35)); self.linha = n; }
                if y.on_hover_cursor(CursorIcon::PointingHand).clicked() { self.app.comando("seek-to", json!({ "seconds": q })); self.seguir = true; self.linha = usize::MAX; }
            }
            ui.add_space(alt * 0.5);
        });
        if tempos && !self.seguir {
            let r = ui.min_rect();
            let b = Rect::from_center_size(pos2(r.center().x, r.top() + alt - 24.), vec2(210., 36.));
            let mut u = ui.new_child(UiBuilder::new().max_rect(b).layer_id(ui.layer_id()));
            u.vertical_centered(|ui| { ui.painter().rect_filled(b.expand2(vec2(4., 2.)), 20., self.cor.menu); if self.botao(ui, "", "Voltar para a parte atual", true).clicked() { self.seguir = true; self.linha = usize::MAX; } });
        }
    }
    fn fila(&mut self, ui: &mut Ui) {
        ui.add_space(16.);
        let f = self.app.fila();
        ui.horizontal(|ui| { ui.label(RichText::new("Fila").font(forte(20.))); if !f.is_empty() { ui.label(RichText::new(if f.len() == 1 { "1 música".into() } else { format!("{} músicas", f.len()) }).color(self.cor.fraco)); } });
        ui.add_space(6.);
        if f.is_empty() { ui.add_space(ui.available_height() * 0.35); ui.vertical_centered(|ui| ui.label(RichText::new("A fila está vazia.").color(self.cor.fraco))); return; }
        let chave = Id::unique("fila-atual");
        let sel = f.iter().position(|x| x.selected);
        let muda = ui.data(|d| d.get_temp::<Option<usize>>(chave)) != Some(sel);
        ScrollArea::vertical().id_salt("fila").auto_shrink(false).show(ui, |ui| {
            ui.set_width(ui.available_width() - 10.);
            ui.spacing_mut().item_spacing.y = 2.;
            for (n, i) in f.iter().enumerate() {
                let (r, x) = ui.allocate_exact_size(vec2(ui.available_width(), 54.), Sense::click());
                if i.selected && muda { ui.scroll_to_rect(r, Some(Align::Center)); ui.data_mut(|d| d.insert_temp(chave, sel)); }
                if !ui.is_rect_visible(r) { continue; }
                nomear(&x, &format!("{}, {}", i.title, i.artist));
                let cima = ui.rect_contains_pointer(r);
                let p = ui.painter().clone();
                if i.selected || cima { p.rect_filled(r, 10., if i.selected { self.cor.c1.gamma_multiply(0.28) } else { self.cor.vidro }); }
                let c = Rect::from_min_size(r.min + vec2(6., 6.), vec2(42., 42.));
                self.fotos.desenhar(&p, c, &i.thumbnail, 8., self.cor.vidro);
                if i.selected { p.rect_filled(c, 8., Color32::from_black_alpha(130)); icone(&p, c.center(), if self.ag.pausado { ic::TOCAR } else { ic::SOM }, 15., self.cor.c2); }
                let w = r.width() - 62. - if cima { 36. } else { 0. };
                let cor = if i.selected { self.cor.c2 } else { self.cor.texto };
                let g = caber(&p, &i.title, forte(14.), cor, w, 1);
                p.galley(r.min + vec2(58., 8.), g, cor);
                let g = caber(&p, &i.artist, normal(12.5), self.cor.fraco, w, 1);
                p.galley(r.min + vec2(58., 29.), g, self.cor.fraco);
                if cima && !i.selected {
                    let b = Rect::from_center_size(pos2(r.right() - 22., r.center().y), Vec2::splat(32.));
                    let y = ui.interact(b, x.id.with("tirar"), Sense::click());
                    nomear(&y, "Tirar da fila");
                    if y.hovered() { p.circle_filled(b.center(), 16., branco(30)); }
                    icone(&p, b.center(), ic::FECHAR, 11., self.cor.texto);
                    if y.on_hover_text("Tirar da fila").clicked() { self.app.fila_tirar(i.index); continue; }
                }
                if x.on_hover_cursor(CursorIcon::PointingHand).clicked() { if i.selected { self.app.comando("toggle-play", json!({})); } else { let _ = n; self.app.fila_ir(i.index); } }
            }
        });
    }
    fn celular(&mut self, ui: &mut Ui) {
        let e = self.app.endereco.lock().unwrap().clone();
        if !e.erro.is_empty() { ui.label(RichText::new(&e.erro).color(Color32::from_rgb(255, 180, 150))); return; }
        if e.url.is_empty() { ui.label(RichText::new("Ligando...").color(self.cor.fraco)); return; }
        if let Ok(q) = qrcode::QrCode::new(e.url.as_bytes()) {
            let (n, lado) = (q.width(), ui.available_width().min(270.));
            ui.vertical_centered(|ui| {
                let (r, _) = ui.allocate_exact_size(Vec2::splat(lado), Sense::hover());
                ui.painter().rect_filled(r, 18., Color32::WHITE);
                let px = ui.ctx().pixels_per_point();
                let c = ((lado - 44.) * px / n as f32).floor() / px;        // quadradinhos inteiros, sem risco entre eles
                let o = ((r.center() - Vec2::splat(c * n as f32 / 2.)) * px).round() / px;
                for (k, m) in q.to_colors().iter().enumerate() { if *m == qrcode::Color::Dark { ui.painter().rect_filled(Rect::from_min_size(o + vec2((k % n) as f32 * c, (k / n) as f32 * c), Vec2::splat(c)), 0., Color32::BLACK); } }
            });
        }
        ui.add_space(8.);
        ui.vertical_centered(|ui| {
            ui.label(RichText::new("No app Android, toque em Escanear QR code").font(forte(14.5)));
            ui.label(RichText::new("ou aponte a câmera, ou digite no navegador:").color(self.cor.fraco));
            ui.add_space(4.);
            if self.botao(ui, "", e.url.trim_start_matches("http://"), false).on_hover_text("Copiar o endereço").clicked() { ui.ctx().copy_text(e.url.clone()); self.app.avisar("Endereço copiado"); }
        });
        ui.add_space(10.);
        for t in ["O celular precisa estar no mesmo Wi-Fi deste PC.", if e.url.ends_with(":5000") { "No Nintendo Switch, é só abrir o app: ele acha o PC sozinho." } else { "O SolarMusic antigo está aberto e usa a porta 5000. Para o Switch achar este aqui, feche o antigo e abra este de novo." }, "Se não conectar, permita este app no Firewall do Windows."] { ui.horizontal_top(|ui| { ui.label(RichText::new("•").color(self.cor.c2)); ui.add(Label::new(RichText::new(t).color(self.cor.fraco)).wrap()); }); }
    }
    fn som(&mut self, ui: &mut Ui) {
        const ESTILOS: [(&str, [f32; 10]); 6] = [("Normal", [0.; 10]), ("Graves", [6., 5., 4., 2., 0., 0., 0., 0., 0., 0.]), ("Vozes", [-2., -2., -1., 1., 3., 4., 3., 2., 0., -1.]), ("Agudos", [0., 0., 0., 0., 0., 1., 2., 4., 5., 6.]), ("Rock", [5., 4., 2., 0., -1., 0., 2., 3., 4., 4.]), ("Noite", [-5., -4., -2., 0., 2., 2., 1., 0., -2., -3.])];
        let o = self.app.cfg().opcoes.clone();
        if self.chave(ui, "Equalizador", "Escolha um estilo ou arraste as barras.", o.eq) { self.app.mudar(|c| c.opcoes.eq = !c.opcoes.eq); }
        ui.add_space(4.);
        ui.horizontal_wrapped(|ui| for (n, g) in ESTILOS { if self.chip(ui, n, o.eq && o.ganhos == g).clicked() { self.app.mudar(|c| { c.opcoes.eq = true; c.opcoes.ganhos = g; }); } });
        ui.add_space(6.);
        let w = ui.available_width() / 10.;
        let (r, _) = ui.allocate_exact_size(vec2(w * 10., 190.), Sense::hover());
        for (i, f) in ["32", "64", "125", "250", "500", "1k", "2k", "4k", "8k", "16k"].iter().enumerate() {
            let cx = r.left() + w * (i as f32 + 0.5);
            let (a, b) = (r.top() + 26., r.bottom() - 28.);
            let x = ui.interact(Rect::from_min_max(pos2(cx - w / 2., a - 8.), pos2(cx + w / 2., b + 8.)), ui.scope_id().with(("eq", i)), Sense::click_and_drag());
            x.widget_info(|| WidgetInfo::slider(true, o.ganhos[i] as f64, format!("{f} Hz")));
            let mut g = o.ganhos[i];
            if x.double_clicked() { g = 0.; } else if x.dragged() || x.clicked() { if let Some(q) = x.interact_pointer_pos() { g = (12. - (q.y - a) / (b - a) * 24.).clamp(-12., 12.).round(); } }
            if g != o.ganhos[i] { self.app.mudar(|c| { c.opcoes.eq = true; c.opcoes.ganhos[i] = g; }); }
            let y = a + (12. - g) / 24. * (b - a);
            let k = if o.eq { 1. } else { 0.4 };
            let p = ui.painter();
            p.rect_filled(Rect::from_min_max(pos2(cx - 2., a), pos2(cx + 2., b)), 2., branco(40));
            let zero = (a + b) / 2.;
            p.rect_filled(Rect::from_min_max(pos2(cx - 2., y.min(zero)), pos2(cx + 2., y.max(zero))), 2., self.cor.c2.gamma_multiply(k));
            p.circle_filled(pos2(cx, y), if x.hovered() { 8. } else { 6.5 }, self.cor.texto.gamma_multiply(k.max(0.6)));
            p.text(pos2(cx, r.top() + 8.), Align2::CENTER_CENTER, format!("{g:+}").replace("+0", "0"), normal(11.5), self.cor.texto.gamma_multiply(k.max(0.6)));
            p.text(pos2(cx, r.bottom() - 9.), Align2::CENTER_CENTER, f, normal(11.5), self.cor.fraco);
        }
        ui.add_space(8.);
        if self.chave(ui, "Volume nivelado", "Deixa músicas baixas e altas num volume parecido.", o.nivelar) { self.app.mudar(|c| c.opcoes.nivelar = !c.opcoes.nivelar); }
        if self.chave(ui, "Pular silêncios", "Passa rápido pelas partes sem som nenhum.", o.silencio) { self.app.mudar(|c| c.opcoes.silencio = !c.opcoes.silencio); }
        if self.chave(ui, "Visualizador", "Barras que dançam em cima do player. Gasta um pouco mais.", o.visualizador) { self.app.mudar(|c| c.opcoes.visualizador = !c.opcoes.visualizador); }
        self.titulo(ui, &format!("Velocidade: {}x", format!("{:.2}", o.velocidade).trim_end_matches('0').trim_end_matches('.').replace('.', ",")));
        ui.horizontal(|ui| {
            let larg = ui.available_width() - 90.;
            if let (_, Some(v)) = self.barrinha(ui, vec2(larg, 30.), (o.velocidade - 0.5) / 1.5, "Velocidade") { let v = ((0.5 + v * 1.5) * 20.).round() / 20.; if v != o.velocidade { self.app.mudar(|c| c.opcoes.velocidade = v); } }
            if self.chip(ui, "Normal", o.velocidade == 1.).clicked() { self.app.mudar(|c| c.opcoes.velocidade = 1.); }
        });
    }
    fn ajustes(&mut self, ui: &mut Ui) {
        let c = self.app.cfg().clone();
        self.titulo(ui, "Dormir");
        let sono = *self.app.sono.lock().unwrap();
        ui.horizontal_wrapped(|ui| {
            for (t, m) in [("15 min", 15), ("30 min", 30), ("1 hora", 60)] { if self.chip(ui, t, false).clicked() { *self.app.sono.lock().unwrap() = Sono::Ate(Instant::now() + Duration::from_secs(m * 60)); } }
            if self.chip(ui, "Fim da música", sono == Sono::FimDaMusica).clicked() { *self.app.sono.lock().unwrap() = Sono::FimDaMusica; }
            if sono != Sono::Nao && self.chip(ui, "Desligar", false).clicked() { *self.app.sono.lock().unwrap() = Sono::Nao; }
        });
        match sono { Sono::Ate(t) => { ui.label(RichText::new(format!("A música para em {} min.", t.saturating_duration_since(Instant::now()).as_secs().div_ceil(60))).color(self.cor.fraco)); } Sono::FimDaMusica => { ui.label(RichText::new("A música para quando esta acabar.").color(self.cor.fraco)); } _ => {} }
        self.titulo(ui, "Player");
        if self.chave(ui, "Preferir a versão só de música", "Quando o clipe tiver uma versão de áudio, toca ela. Gasta menos internet, e a letra acompanha melhor.", c.opcoes.so_musica) { self.app.mudar(|c| c.opcoes.so_musica = !c.opcoes.so_musica); }
        if self.chave(ui, "Pular as que não gostei", "Passa direto pelas músicas marcadas com Não gostei.", c.opcoes.pular_nao_gostei) { self.app.mudar(|c| c.opcoes.pular_nao_gostei = !c.opcoes.pular_nao_gostei); }
        if self.chave(ui, "Parar no fim da fila", "Desliga a reprodução automática do YouTube Music.", c.opcoes.parar_no_fim) { self.app.mudar(|c| c.opcoes.parar_no_fim = !c.opcoes.parar_no_fim); }
        if self.botao(ui, ic::VIDEO, "Abrir o site e o vídeo", false).on_hover_text("Mostra a janela do YouTube Music. Feche no X para esconder de novo.").clicked() { self.app.motor.mostrar(true); }
        self.titulo(ui, "Visual");
        if self.chave(ui, "Neon", "Azul com brilho. Desligado, fica preto e cinza.", c.neon) { self.app.mudar(|c| c.neon = !c.neon); }
        if self.chave(ui, "Cor do álbum", "Os destaques mudam conforme a capa da música.", c.cor_album) { self.app.mudar(|c| c.cor_album = !c.cor_album); }
        self.titulo(ui, "Windows");
        if self.chave(ui, "Mostrar no Discord", "Seu perfil mostra a música que está tocando. O Discord precisa estar aberto neste PC.", c.discord) { self.app.mudar(|c| c.discord = !c.discord); }
        if self.chave(ui, "Continuar tocando ao fechar", "O X esconde a janela, e o app fica no ícone perto do relógio. Para sair, clique nele com o botão direito.", c.bandeja) { self.app.mudar(|c| c.bandeja = !c.bandeja); }
        if self.chave(ui, "Abrir junto com o Windows", "Começa escondido, só com o ícone. O celular e o Switch já conseguem controlar.", self.inicio_win) { self.inicio_win = janela::abrir_com_windows(!self.inicio_win); }
        self.titulo(ui, "Conta");
        if self.ag.logado { ui.label(RichText::new("Você está na sua conta do YouTube Music. Para trocar ou sair, abra o site e clique na sua foto.").color(self.cor.fraco)); }
        else if self.botao(ui, ic::PESSOA, "Entrar na conta", true).clicked() { self.app.entrar_na_conta(); }
        ui.add_space(10.);
        ui.label(RichText::new(format!("SolarMusic {} em Rust. Projeto independente, sem ligação com o YouTube ou o Google.", env!("CARGO_PKG_VERSION"))).font(normal(12.)).color(self.cor.fraco));
    }

    fn teclas(&mut self, ctx: &Context) {
        let escrevendo = ctx.egui_wants_keyboard_input() || ctx.text_edit_focused();
        ctx.input_mut(|i| { if i.consume_key(Modifiers::COMMAND, Key::F) || i.consume_key(Modifiers::COMMAND, Key::K) { self.focar = true; } });
        if escrevendo { return; }
        let (esp, d, e, v) = ctx.input(|i| (i.key_pressed(Key::Space), i.modifiers.ctrl && i.key_pressed(Key::ArrowRight), i.modifiers.ctrl && i.key_pressed(Key::ArrowLeft), i.modifiers.alt && i.key_pressed(Key::ArrowLeft)));
        if !self.ag.musica.video_id.is_empty() { if esp { self.app.comando("toggle-play", json!({})); } if d { self.app.comando("next", json!({})); } if e { self.app.comando("previous", json!({})); } }
        if v && self.aqui > 0 { self.aqui -= 1; }
    }
}

impl eframe::App for Tela {
    fn clear_color(&self, _: &Visuals) -> [f32; 4] { self.cor.f2.to_normalized_gamma_f32() }
    #[cfg(debug_assertions)]
    fn raw_input_hook(&mut self, ctx: &Context, i: &mut RawInput) { if let Some(t) = &mut self.teste { t.entrada(ctx, i); } }
    /// Roda mesmo com a janela escondida
    fn logic(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        if janela::SAIR.load(std::sync::atomic::Ordering::SeqCst) { self.bandeja = None; janela::pedir(Pedido::Esconder); self.app.encerrar(); std::process::exit(0); }
        if self.oculto {
            if !janela::visivel() { ctx.request_repaint_after(Duration::from_millis(30)); return; }
            self.oculto = false;
            janela::pedir(Pedido::Esconder);
            let (lugar, max) = { let c = self.app.cfg(); (c.janela, c.maximizada) };
            janela::ABRIR_MAXIMIZADA.store(max, std::sync::atomic::Ordering::SeqCst);
            let e = ctx.pixels_per_point();
            janela::colocar(lugar.map(|l| ((l[0] * e) as i32, (l[1] * e) as i32)));
        }
        let v = janela::visivel();
        #[cfg(debug_assertions)]
        let v = if let Some(mut t) = self.teste.take() { t.passo(ctx, self); self.teste = Some(t); true } else { v };
        if self.app.tela_visivel.swap(v, Relaxed) && !v { self.fotos.soltar(); std::thread::spawn(|| { std::thread::sleep(Duration::from_secs(4)); if !janela::visivel() { janela::aliviar(); } }); }
        self.ag = self.app.agora();
        let m = &self.ag.musica;
        if let Some(b) = &mut self.bandeja { b.atualizar(&m.title, &m.artist, self.ag.pausado); }
        if v { let (j, max) = ctx.input(|i| (i.viewport().outer_rect.zip(i.viewport().inner_rect), i.viewport().maximized.unwrap_or(false))); let mut c = self.app.cfg(); c.maximizada = max; if let (Some((o, d)), false) = (j.filter(|j| j.0.left() > -5000.), max) { c.janela = Some([o.left(), o.top(), d.width(), d.height()]); } }
        if ctx.input(|i| i.viewport().close_requested()) {
            if self.app.cfg().bandeja && self.bandeja.is_some() && !janela::SAIR.load(std::sync::atomic::Ordering::SeqCst) { ctx.send_viewport_cmd(ViewportCommand::CancelClose); janela::pedir(Pedido::Esconder); }
            else { self.bandeja = None; janela::pedir(Pedido::Esconder); self.app.encerrar(); std::process::exit(0); }
        }
    }
    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.fotos.comecar(&ctx);
        let (neon, painel, cor_album, vis) = { let c = self.app.cfg(); (c.neon, c.painel.clone(), c.cor_album, c.opcoes.visualizador) };
        let mut c = cores(neon);
        if cor_album && !self.ag.musica.image_src.is_empty() { if let Some(x) = self.fotos.cor(&self.ag.musica.image_src) { c.c2 = x; c.c1 = x.lerp_to_gamma(Color32::BLACK, 0.25); } }
        if (c.c2, c.f1) != (self.cor.c2, self.cor.f1) { self.cor = c; self.estilo(&ctx); } else { self.cor = c; }
        self.teclas(&ctx);
        let tudo = ui.max_rect();
        let p = ui.painter().clone();
        degrade(&p, tudo, self.cor.f1, self.cor.f2, false);
        if neon { luz(&p, tudo.left_top() + vec2(80., 40.), 620., self.cor.c1.gamma_multiply(0.22)); luz(&p, tudo.right_bottom() - vec2(120., 60.), 680., Color32::from_rgb(122, 60, 240).gamma_multiply(0.17)); }
        let f = |x: i8, y: i8| Frame::NONE.inner_margin(Margin::symmetric(x, y));
        Panel::bottom("player").exact_size(76.).resizable(false).show_separator_line(false).frame(Frame::NONE).show(ui, |ui| self.player(ui));
        Panel::left("lateral").exact_size(226.).resizable(false).show_separator_line(false).frame(f(10, 0).fill(Color32::from_black_alpha(55))).show(ui, |ui| self.lateral(ui));
        Panel::right("atalhos").exact_size(66.).resizable(false).show_separator_line(false).frame(f(0, 0).fill(Color32::from_black_alpha(55))).show(ui, |ui| self.atalhos(ui));
        if !painel.is_empty() { Panel::right("painel").exact_size(if tudo.width() > 1150. { 370. } else { 310. }).resizable(false).show_separator_line(false).frame(f(18, 0).fill(Color32::from_black_alpha(38))).show(ui, |ui| self.painel(ui, &painel)); }
        CentralPanel::no_frame().frame(f(18, 0)).show(ui, |ui| { self.topo(ui); self.pagina(ui); });
        let tocando = !self.ag.pausado && !self.ag.musica.video_id.is_empty();
        if vis && tocando {
            let e = self.app.espectro.lock().unwrap().clone();
            let base = tudo.bottom() - 76.;
            let w = tudo.width() / e.len().max(1) as f32;
            for (i, a) in e.iter().enumerate() { let h = a * 84.; if h > 1. { degrade(&p, Rect::from_min_max(pos2(tudo.left() + w * i as f32 + 2., base - h), pos2(tudo.left() + w * (i as f32 + 1.) - 2., base)), self.cor.c2.gamma_multiply(0.45), self.cor.c1.gamma_multiply(0.45), false); } }
        }
        if let Some((t, q)) = self.app.aviso() {
            let a = ((4. - q) / 0.4).clamp(0., 1.) * (q / 0.15).clamp(0., 1.);
            let p = ctx.layer_painter(LayerId::new(Order::Foreground, Id::unique("aviso")));
            let g = caber(&p, &t, forte(14.5), self.cor.texto, 560., 3);
            let r = Rect::from_center_size(pos2(tudo.center().x, tudo.bottom() - 112.), g.size() + vec2(44., 24.));
            p.rect(r, 22., self.cor.menu.gamma_multiply(a), Stroke::new(1., self.cor.c2.gamma_multiply(0.6 * a)), StrokeKind::Inside);
            p.galley_with_override_text_color(r.center() - g.size() / 2., g, self.cor.texto.gamma_multiply(a));
            ctx.request_repaint_after(Duration::from_millis(if q > 3.5 || q < 0.3 { 16 } else { 200 }));
        }
        if tocando { ctx.request_repaint_after(Duration::from_millis(if painel == "letra" { 120 } else { 250 })); }
    }
}
