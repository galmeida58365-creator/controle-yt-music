// A letra: salva por você > YouTube Music > LRCLIB. Junto, quando existe, o tempo de cada linha (LRCLIB).
use crate::{dados::{Musica, gravar_json, ler_json}, motor::Motor};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{collections::HashMap, path::{Path, PathBuf}, sync::{Arc, Mutex}, time::Duration};

#[derive(Clone, Default, Debug)]
pub struct Letra { pub texto: String, pub linhas: Vec<(f64, String)>, pub fonte: String, pub link: String, pub salva: bool }

// mesmo formato do letras_salvas.json do SolarMusic antigo
#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
struct Salva { #[serde(rename = "videoIds")] ids: Vec<String>, title: String, artist: String, lyrics: String }

pub struct Letras { arquivo: PathBuf, salvas: Mutex<HashMap<String, Salva>>, cache: Mutex<HashMap<String, Arc<Letra>>>, rede: ureq::Agent }

/// Ligações https pelo próprio Windows, só para ler letras e capas
pub fn rede() -> ureq::Agent {
    let tls = ureq::tls::TlsConfig::builder().provider(ureq::tls::TlsProvider::NativeTls).root_certs(ureq::tls::RootCerts::PlatformVerifier).build();
    ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(8))).tls_config(tls).max_redirects(0).user_agent("controle-yt-music (app de PC)").build().into()
}

pub fn simples(t: &str) -> String {
    t.chars().flat_map(char::to_lowercase).filter(|c| !('\u{300}'..='\u{36f}').contains(c)).map(|c| match c {
        'á' | 'à' | 'â' | 'ã' | 'ä' | 'å' => 'a', 'é' | 'è' | 'ê' | 'ë' => 'e', 'í' | 'ì' | 'î' | 'ï' => 'i',
        'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o', 'ú' | 'ù' | 'û' | 'ü' => 'u', 'ç' => 'c', 'ñ' => 'n', c => c,
    }).collect()
}
pub fn artista_principal(a: &str) -> String {
    let b = a.to_lowercase();
    let mut fim = a.len();
    if b.len() == a.len() { for s in [",", " feat", " ft.", " ft ", " part.", " part "] { if let Some(i) = b.find(s) { fim = fim.min(i); } } }
    let r = a.get(..fim).unwrap_or(a).trim();
    r.strip_suffix("- Topic").unwrap_or(r).trim().into()
}
/// Tira o "lixo" do título: (Official Video), [Ao Vivo], feat. X, "Artista - "...
pub fn limpar_titulo(t: &str, artista: &str) -> String {
    let (mut s, mut dentro) = (String::new(), 0);
    for c in t.chars() { match c { '(' | '[' => dentro += 1, ')' | ']' if dentro > 0 => { dentro -= 1; s.push(' '); } c if dentro == 0 => s.push(c), _ => {} } }
    if let Some((a, r)) = s.split_once(" - ") { if !artista.is_empty() && a.to_lowercase().contains(&artista.to_lowercase()) { s = r.into(); } }
    let b = s.to_lowercase();
    if b.len() == s.len() { if let Some(i) = [" feat. ", " feat ", " ft. ", " ft ", " part. ", " | "].iter().filter_map(|x| b.find(x)).min() { s.truncate(i); } }
    let r = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if r.is_empty() { t.trim().into() } else { r }
}
pub fn chave(artista: &str, titulo: &str) -> String {
    let a = artista_principal(artista);
    let t = limpar_titulo(titulo, &a);
    simples(&format!("{a}|{t}")).chars().filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == '|').collect()
}
/// "[01:23.45] texto" -> (83.45, texto)
pub fn ler_lrc(t: &str) -> Vec<(f64, String)> {
    let mut r = vec![];
    for l in t.lines() {
        let (mut resto, mut tempos) = (l.trim(), vec![]);
        while let Some((marca, depois)) = resto.strip_prefix('[').and_then(|x| x.split_once(']')) {
            if let Some((m, s)) = marca.split_once(':') { if let (Ok(m), Ok(s)) = (m.trim().parse::<f64>(), s.trim().parse::<f64>()) { tempos.push(m * 60. + s); } }
            resto = depois.trim_start();
        }
        for t in tempos { r.push((t, resto.trim().to_string())); }
    }
    r.sort_by(|a, b| a.0.total_cmp(&b.0));
    r
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Lrclib { duration: Option<f64>, plain_lyrics: Option<String>, synced_lyrics: Option<String> }

fn url(t: &str) -> String { t.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect() }

impl Letras {
    /// Na primeira vez, traz as letras que você salvou no SolarMusic antigo
    pub fn novo(arquivo: PathBuf, antigo: Option<&Path>) -> Self {
        let salvas = ler_json(&arquivo).or_else(|| { let s: HashMap<String, Salva> = antigo.filter(|a| a.exists()).and_then(|a| serde_json::from_slice(&std::fs::read(a).ok()?).ok())?; gravar_json(&arquivo, &s); Some(s) }).unwrap_or_default();
        Self { arquivo, salvas: Mutex::new(salvas), cache: Default::default(), rede: rede() }
    }
    /// Pode demorar (internet): nunca chamar da tela
    pub fn buscar(&self, m: &Musica, motor: &Motor) -> Result<Arc<Letra>, String> {
        if let Some(l) = self.cache.lock().unwrap().get(&m.video_id) { return Ok(l.clone()); }
        let a = artista_principal(&m.artist);
        let t = limpar_titulo(&m.title, &a);
        let mut l = Letra::default();
        { let s = self.salvas.lock().unwrap(); if let Some(x) = s.get(&chave(&m.artist, &m.title)).or_else(|| s.values().find(|x| x.ids.contains(&m.video_id))) { l = Letra { texto: x.lyrics.clone(), fonte: "Salva por você".into(), salva: true, ..Default::default() }; } }
        let falhou = std::thread::scope(|s| {
            let link = s.spawn(|| self.link(&a, &t));
            let mut falhou = None;
            if !l.salva {
                let site = s.spawn(|| motor.player("letra", json!([m.video_id])));
                match self.lrclib(&a, &t, m.song_duration) { Ok((tempos, texto)) => { l.linhas = tempos; if let Some(x) = texto { (l.texto, l.fonte) = (x, "LRCLIB".into()); } } Err(e) => falhou = Some(e) }
                if let Ok(Ok(v)) = site.join() { if let Some(x) = v["lyrics"].as_str().filter(|x| !x.trim().is_empty()) { falhou = None; if l.linhas.is_empty() { (l.texto, l.fonte) = (x.replace("\r\n", "\n"), v["source"].as_str().unwrap_or("YouTube Music").into()); } } }
            }
            l.link = link.join().unwrap_or_default();
            falhou
        });
        if let (true, Some(e)) = (l.texto.is_empty() && l.linhas.is_empty(), falhou) { return Err(e); }
        if l.texto.is_empty() { l.texto = l.linhas.iter().map(|x| x.1.as_str()).collect::<Vec<_>>().join("\n"); }
        let l = Arc::new(l);
        if !l.texto.is_empty() { let mut c = self.cache.lock().unwrap(); if c.len() > 100 { c.clear(); } c.insert(m.video_id.clone(), l.clone()); }
        Ok(l)
    }
    fn lrclib(&self, a: &str, t: &str, dur: f64) -> Result<(Vec<(f64, String)>, Option<String>), String> {
        let pede = |q: String| -> Result<Vec<Lrclib>, String> { self.rede.get(format!("https://lrclib.net/api/search?{q}")).call().map_err(|e| e.to_string())?.body_mut().read_json().map_err(|e| e.to_string()) };
        let dif = |x: &&Lrclib| if dur > 0. { (x.duration.unwrap_or(0.) - dur).abs() } else { 0. };
        for (i, q) in [format!("artist_name={}&track_name={}", url(a), url(t)), format!("q={}", url(&format!("{a} {t}")))].into_iter().enumerate() {
            let r = pede(q)?;
            // com tempo só serve se for da mesma gravação (duração quase igual)
            let tempos = if i == 0 && dur > 0. { r.iter().filter(|x| x.synced_lyrics.is_some() && dif(x) <= 3.).min_by(|x, y| dif(x).total_cmp(&dif(y))).map(|x| ler_lrc(x.synced_lyrics.as_ref().unwrap())).filter(|l| l.len() > 3).unwrap_or_default() } else { vec![] };
            let texto = r.iter().filter(|x| x.plain_lyrics.as_ref().is_some_and(|s| !s.trim().is_empty())).min_by(|x, y| dif(x).total_cmp(&dif(y))).and_then(|x| x.plain_lyrics.clone());
            if !tempos.is_empty() || texto.is_some() { return Ok((tempos, texto)); }
        }
        Ok((vec![], None))
    }
    fn link(&self, a: &str, t: &str) -> String {
        let termo = format!("{t} {a}").replace(['&', '+', '/'], " ").split_whitespace().collect::<Vec<_>>().join(" ");
        let acha = || -> Option<String> {
            let r = self.rede.get(format!("https://solr.sscdn.co/letras/m1/?q={}&wt=json&rows=5", url(&termo))).call().ok()?.body_mut().read_to_string().ok()?;
            let d: Value = serde_json::from_str(r.get(r.find('(')? + 1..r.rfind(')')?)?).ok()?;
            let m = d["response"]["docs"].as_array()?.iter().find(|x| x["t"] == "2" && x["dns"].is_string() && x["url"].is_string())?;
            Some(format!("https://www.letras.mus.br/{}/{}/", url(m["dns"].as_str()?), url(m["url"].as_str()?)))
        };
        acha().unwrap_or_else(|| format!("https://www.google.com/search?q={}", url(&format!("site:letras.mus.br {termo}"))))
    }
    /// Texto vazio apaga a que estava salva
    pub fn salvar(&self, id: &str, artista: &str, titulo: &str, texto: &str) -> bool {
        let k = chave(artista, titulo);
        if k.replace('|', "").is_empty() { return false; }
        let t: String = texto.replace("\r\n", "\n").trim().chars().take(50_000).collect();
        let mut s = self.salvas.lock().unwrap();
        if t.is_empty() { s.remove(&k); }
        else {
            let x = s.entry(k).or_default();
            if !id.is_empty() && !x.ids.iter().any(|i| i == id) { x.ids.push(id.into()); }
            (x.title, x.artist, x.lyrics) = (titulo.into(), artista.into(), t);
        }
        gravar_json(&self.arquivo, &*s);
        self.cache.lock().unwrap().clear();
        true
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test]
    fn lrc() {
        let l = ler_lrc("[ar:Fulano]\n[00:12.50] um\n[00:10.00][01:00.5]dois\r\nsem tempo");
        assert_eq!(l, [(10., "dois".into()), (12.5, "um".into()), (60.5, "dois".into())]);
    }
    #[test]
    fn chaves_iguais_as_do_solarmusic() {
        assert_eq!(chave("Guyomi", "Rosa do Tempo (Official Video)"), "guyomi|rosadotempo");
        assert_eq!(chave("Anitta, Outro", "Anitta - Canção feat. X"), "anitta|cancao");
        assert_eq!(chave("A feat. B", "Não [Ao Vivo]"), "a|nao");
        assert_eq!(chave("Fulano - Topic", "X"), "fulano|x");
    }
}
