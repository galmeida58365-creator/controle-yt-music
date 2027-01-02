// Os formatos que vêm do paginas.js e os ajustes gravados no PC.
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{fs, path::Path};

#[derive(Deserialize, Clone, Default, PartialEq, Debug)]
#[serde(default)]
pub struct Item {
    pub titulo: String, pub sub: String, pub capa: String, pub larga: bool, pub dur: String, pub numero: u32, pub cinza: bool,
    pub video: String, pub lista: String,                       // uma música (e a lista de onde ela vem)
    pub id: String, pub params: String, pub tipo: String,       // ou uma página: álbum, playlist, artista
    pub artista: String, pub album: String,
}
#[derive(Deserialize, Clone, Default, Debug)]
#[serde(default)]
pub struct Destino { pub id: String, pub params: String, pub tipo: String, pub video: String, pub lista: String }
#[derive(Deserialize, Clone, Default, Debug)]
#[serde(default)]
pub struct Secao { pub titulo: String, pub faixas: bool, pub mais: Option<Destino>, pub itens: Vec<Item> }
#[derive(Deserialize, Clone, Default, Debug)]
#[serde(default)]
pub struct Filtro { pub nome: String, pub params: String }
#[derive(Deserialize, Clone, Default, Debug)]
#[serde(default)]
pub struct Pagina {
    pub id: String, pub titulo: String, pub sub: String, pub sub2: String, pub descricao: String, pub capa: String, pub artista: bool,
    pub tocar: Option<Destino>, pub secoes: Vec<Secao>, pub mais: String, pub filtros: Vec<Filtro>,
}

#[derive(Deserialize, Clone, Default, PartialEq, Debug)]
#[serde(default, rename_all = "camelCase")]
pub struct Musica { pub title: String, pub artist: String, pub image_src: String, pub is_paused: bool, pub song_duration: f64, pub video_id: String }
#[derive(Deserialize, Clone, Default, Debug)]
#[serde(default)]
pub struct Agora {
    pub musica: Musica, pub tempo: f64, pub vel: f64, pub pausado: bool, pub volume: f64, #[serde(rename = "isMuted")] pub mudo: bool,
    pub repetir: String, pub aleatorio: bool, pub gostei: String, pub anuncio: bool, pub logado: bool, pub marca: f64, pub pronto: bool,
}
#[derive(Deserialize, Clone, Default, PartialEq, Debug)]
#[serde(default, rename_all = "camelCase")]
pub struct NaFila { pub title: String, pub artist: String, pub thumbnail: String, pub selected: bool, pub index: usize, pub video_id: String }

#[derive(Serialize, Deserialize, Clone, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Opcoes {        // vão direto para o extras.js, com os mesmos nomes do SolarMusic antigo
    pub eq: bool, pub ganhos: [f32; 10], pub nivelar: bool, pub silencio: bool, pub visualizador: bool, pub velocidade: f32,
    pub volume_preciso: bool, pub so_musica: bool, pub pular_nao_gostei: bool, pub parar_no_fim: bool, pub qualidade: String,
}
impl Default for Opcoes {
    fn default() -> Self { Self { eq: false, ganhos: [0.; 10], nivelar: false, silencio: false, visualizador: false, velocidade: 1., volume_preciso: true, so_musica: true, pular_nao_gostei: false, parar_no_fim: false, qualidade: "auto".into() } }
}
#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct Config {
    pub opcoes: Opcoes, pub painel: String, pub neon: bool, pub cor_album: bool, pub fonte_letra: f32, pub discord: bool, pub bandeja: bool, pub janela: Option<[f32; 4]>, pub maximizada: bool,
}
impl Default for Config {
    fn default() -> Self { Self { opcoes: Default::default(), painel: "letra".into(), neon: true, cor_album: false, fonte_letra: 20., discord: false, bandeja: true, janela: None, maximizada: false } }
}

pub fn ler_json<T: DeserializeOwned>(c: &Path) -> Option<T> {
    let t = fs::read(c).ok()?;
    match serde_json::from_slice(&t) { Ok(x) => Some(x), Err(_) => { let _ = fs::copy(c, c.with_extension("json.estragado")); None } }
}
/// Grava num arquivo ao lado e troca no fim: se faltar luz, o antigo continua inteiro
pub fn gravar_json(c: &Path, x: &impl Serialize) {
    let t = c.with_extension("json.tmp");
    if let Err(e) = serde_json::to_vec_pretty(x).map_err(std::io::Error::other).and_then(|d| fs::write(&t, d)).and_then(|_| fs::rename(&t, c)) { eprintln!("[GRAVAR] {}: {e}", c.display()); }
}
