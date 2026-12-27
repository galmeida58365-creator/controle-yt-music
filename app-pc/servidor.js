// A API que o celular e o Nintendo Switch usam. Faz o papel do antigo servidor.py,
// com as mesmas rotas, mas falando direto com o player desta janela.
const http = require('http');
const fs = require('fs');
const os = require('os');
const path = require('path');

const AGENTE = { 'User-Agent': 'controle-yt-music (app de PC)' };

// ---------------------------------------------------------------- letras

function artistaPrincipal(a) {
  return String(a || '').split(/\s*,\s*|\s+(?:feat\.?|ft\.?|part\.?)\s+/i)[0].replace(/\s*-\s*Topic$/, '').trim();
}

// Tira o "lixo" do título: (Official Video), [Ao Vivo], feat. X, "Artista - "...
function limparTitulo(titulo, artista) {
  let t = String(titulo || '').replace(/[([][^)\]]*[)\]]/g, ' ');
  const m = /^(.*?)\s[-–—]\s(.*)$/s.exec(t);
  if (m && artista && m[1].toLowerCase().includes(artista.toLowerCase())) t = m[2];
  return t.split(/\s(?:feat\.?|ft\.?|part\.?)\s|\s\|\s/i)[0].replace(/\s+/g, ' ').trim();
}

// Mesma chave do servidor.py: o letras_salvas.json serve nos dois
function chaveMusica(artista, titulo) {
  const a = artistaPrincipal(artista), t = limparTitulo(titulo, a) || titulo || '';
  return (a + '|' + t).normalize('NFKD').replace(/\p{M}/gu, '').toLowerCase().replace(/[^a-z0-9|]+/g, '');
}

async function pedirJson(url, ms) {
  const r = await fetch(url, { headers: AGENTE, signal: AbortSignal.timeout(ms) });
  return r.ok ? r.json() : null;
}

async function letraLrclib(artista, titulo, duracao) {
  const u = 'https://lrclib.net/api/search?';
  try {
    for (const q of [{ artist_name: artista, track_name: titulo }, { q: artista + ' ' + titulo }]) {
      const res = ((await pedirJson(u + new URLSearchParams(q), 6000)) || []).filter((x) => x.plainLyrics);
      if (!res.length) continue;
      if (duracao) res.sort((a, b) => Math.abs((a.duration || 0) - duracao) - Math.abs((b.duration || 0) - duracao));
      return res[0].plainLyrics;
    }
  } catch (e) { console.log('[LRCLIB]', e.message); }
  return null;
}

// "[01:23.45] texto" -> [{ t: 83.45, texto }]
function lerSincronizada(lrc) {
  const linhas = [];
  for (const l of String(lrc || '').split('\n')) {
    const texto = l.replace(/\[[^\]]*\]/g, '').trim();
    for (const m of l.matchAll(/\[(\d+):(\d+(?:\.\d+)?)\]/g)) linhas.push({ t: Number(m[1]) * 60 + Number(m[2]), texto });
  }
  return linhas.sort((a, b) => a.t - b.t);
}

// Letra com o tempo de cada linha. Só serve se for da mesma gravação (duração quase igual).
async function letraSincronizada(m) {
  if (!m.songDuration) return null;
  const a = artistaPrincipal(m.artist), t = limparTitulo(m.title, a) || m.title;
  try {
    const res = (await pedirJson('https://lrclib.net/api/search?' + new URLSearchParams({ artist_name: a, track_name: t }), 6000)) || [];
    const dif = (x) => Math.abs((x.duration || 0) - m.songDuration);
    const melhor = res.filter((x) => x.syncedLyrics && dif(x) <= 3).sort((x, y) => dif(x) - dif(y))[0];
    const linhas = melhor ? lerSincronizada(melhor.syncedLyrics) : [];
    return linhas.length > 3 ? linhas : null;
  } catch (e) { console.log('[LRCLIB]', e.message); return null; }
}

async function linkLetras(artista, titulo) {
  const termo = (titulo + ' ' + artista).replace(/[&+/]/g, ' ').replace(/\s+/g, ' ').trim();
  try {
    const r = await fetch('https://solr.sscdn.co/letras/m1/?' + new URLSearchParams({ q: termo, wt: 'json', rows: 5 }), { headers: AGENTE, signal: AbortSignal.timeout(8000) });
    const t = await r.text();
    const d = JSON.parse(t.slice(t.indexOf('(') + 1, t.lastIndexOf(')')));
    const m = (d.response?.docs || []).find((x) => x.t === '2' && x.dns && x.url);
    if (m) return `https://www.letras.mus.br/${m.dns}/${m.url}/`;
  } catch (e) { console.log('[LETRAS.COM]', e.message); }
  return 'https://www.google.com/search?q=' + encodeURIComponent('site:letras.mus.br ' + termo);
}

class Letras {
  constructor(arquivo, importarDe) {
    this.arquivo = arquivo;
    this.cache = new Map();
    try { this.salvas = JSON.parse(fs.readFileSync(arquivo, 'utf8')); }
    catch {
      this.salvas = {};
      try {        // primeira vez: aproveita as letras salvas no servidor antigo
        this.salvas = JSON.parse(fs.readFileSync(importarDe, 'utf8'));
        this.gravar();
        console.log('[LETRAS] importadas:', Object.keys(this.salvas).length);
      } catch { /* não tinha */ }
    }
  }

  gravar() {
    fs.writeFileSync(this.arquivo + '.tmp', JSON.stringify(this.salvas, null, 1), 'utf8');
    fs.renameSync(this.arquivo + '.tmp', this.arquivo);
  }

  achar(m) {
    const k = chaveMusica(m.artist, m.title);
    if (Object.hasOwn(this.salvas, k)) return this.salvas[k].lyrics;
    return Object.values(this.salvas).find((x) => (x.videoIds || []).includes(m.videoId))?.lyrics || null;
  }

  salvar({ videoId, artist, title, lyrics }) {
    const k = chaveMusica(artist, title);
    if (!k.replace(/\|/g, '')) return false;
    const texto = String(lyrics || '').replace(/\r\n/g, '\n').trim().slice(0, 50000);
    if (texto) {
      const ids = new Set(Object.hasOwn(this.salvas, k) ? this.salvas[k].videoIds : []);
      if (videoId) ids.add(String(videoId));
      this.salvas[k] = { videoIds: [...ids], title: String(title), artist: String(artist || ''), lyrics: texto };
    } else delete this.salvas[k];
    this.gravar();
    this.cache.clear();
    return true;
  }

  async buscar(m, player) {
    if (!m.title) return { title: '', lyrics: null, videoId: null };
    if (this.cache.has(m.videoId)) return this.cache.get(m.videoId);
    const a = artistaPrincipal(m.artist), t = limparTitulo(m.title, a) || m.title;
    const link = linkLetras(a, t);
    let letra = this.achar(m), fonte = letra ? 'Salva por você' : null;
    if (!letra) {
      const doSite = await player('letra', m.videoId).catch((e) => { console.log('[LETRA]', e.message); return null; });
      if (doSite) { letra = doSite.lyrics; fonte = doSite.source; }
    }
    if (!letra) { letra = await letraLrclib(a, t, m.songDuration); fonte = letra ? 'LRCLIB' : null; }
    const r = { title: m.title, artist: m.artist, videoId: m.videoId, lyrics: letra, source: fonte, letrasUrl: await link };
    if (letra) { if (this.cache.size > 100) this.cache.clear(); this.cache.set(m.videoId, r); }
    return r;
  }
}

// ---------------------------------------------------------------- capas

const HOSTS_CAPA = ['.googleusercontent.com', '.ytimg.com', '.ggpht.com', '.gstatic.com'];
const capas = new Map();

// Repassa a capa por http simples: o app do Switch não abre https. Só aceita imagens do Google/YouTube.
async function capa(url, tamanho) {
  let u;
  try { u = new URL(url); } catch { return null; }
  if (u.protocol !== 'https:' || u.port || u.username || u.password || !HOSTS_CAPA.some((h) => u.hostname.endsWith(h))) return null;
  const t = Math.max(60, Math.min(720, parseInt(tamanho, 10) || 160));
  const final = u.href.replace(/=w\d+-h\d+[^/]*$/, `=w${t}-h${t}-l90-rj`);
  if (capas.has(final)) return capas.get(final);
  const r = await fetch(final, { redirect: 'error', signal: AbortSignal.timeout(8000) });
  const tipo = r.headers.get('content-type') || '';
  if (!r.ok || !tipo.startsWith('image/') || tipo.includes('svg')) return null;
  const dados = Buffer.from(await r.arrayBuffer());
  if (dados.length > 6000000) return null;
  const pronta = { dados, tipo };
  if (capas.size >= 200) capas.delete(capas.keys().next().value);
  capas.set(final, pronta);
  return pronta;
}

// ---------------------------------------------------------------- servidor

function ipDaRede() {
  const ips = Object.entries(os.networkInterfaces()).flatMap(([nome, l]) => (l || []).filter((x) => x.family === 'IPv4' && !x.internal).map((x) => ({ nome, ip: x.address })));
  const nota = (x) => (/^192\.168\./.test(x.ip) ? 2 : /^10\.|^172\./.test(x.ip) ? 1 : 0) - (/virtual|vethernet|vmware|wsl|vpn|hyper/i.test(x.nome) ? 3 : 0);
  return ips.sort((a, b) => nota(b) - nota(a))[0]?.ip || '127.0.0.1';
}

// Aceita só quem chama pelo IP ou nome deste PC. Um site aberto em outro navegador não consegue mandar comandos.
function permitido(req) {
  const host = String(req.headers.host || '').toLowerCase();
  const nome = host.replace(/:\d+$/, '');
  if (!/^\d{1,3}(\.\d{1,3}){3}$/.test(nome) && nome !== 'localhost' && nome !== os.hostname().toLowerCase()) return false;
  return !req.headers.origin || req.headers.origin.toLowerCase() === 'http://' + host;
}

function lerCorpo(req) {
  return new Promise((ok, erro) => {
    const p = [];
    let n = 0;
    req.on('data', (c) => { n += c.length; if (n > 200000) { erro(new Error('grande demais')); req.destroy(); } else p.push(c); });
    req.on('end', () => { try { const t = Buffer.concat(p).toString('utf8'); const j = t ? JSON.parse(t) : {}; ok(j && typeof j === 'object' ? j : {}); } catch (e) { erro(e); } });
    req.on('error', erro);
  });
}

/** player(nome, ...args) chama uma função do player.js dentro da página. */
function criarServidor({ player, pagina, letras }) {
  const COMANDOS = new Set(['toggle-play', 'play', 'pause', 'next', 'previous', 'volume', 'toggle-mute', 'seek-to', 'shuffle', 'switch-repeat', 'like', 'dislike']);
  const seguro = (f, padrao) => async () => { try { return await f(); } catch { return padrao; } };     // página ainda carregando
  const GET = {
    '/api/ping': () => ({ app: 'controle-yt-music', versao: 1 }),
    '/api/state': seguro(() => player('musica'), {}),
    '/api/queue': seguro(() => player('fila'), []),
    '/api/volume': seguro(() => player('volume'), { volume: 50, isMuted: false }),
    '/api/repeat': seguro(() => player('repetir'), { mode: null }),
    '/api/shuffle': seguro(() => player('aleatorio'), { state: null }),
    '/api/lyrics': async () => letras.buscar(await player('musica'), player),
    '/api/playlists': async () => {
      try { return await player('playlists'); }
      catch (e) { console.log('[PLAYLISTS]', e.message); return { auth: false, playlists: [], erro: 'Não consegui carregar as playlists. Confira se o YouTube Music abriu na janela do PC.' }; }
    },
    '/api/playlist-tracks': (q) => (q.get('id') ? player('faixas', q.get('id').slice(0, 100)) : []),
    '/api/search': (q) => (q.get('q')?.trim() ? player('buscar', q.get('q').trim().slice(0, 200)) : []),
  };
  const id = (x) => (/^[\w-]{6,20}$/.test(x || '') ? x : null);
  const POST = {
    '/api/command': (d) => COMANDOS.has(d.endpoint) && player('comando', d.endpoint, d.data || {}),
    '/api/play': (d) => id(d.videoId) && player('tocar', d.videoId),
    '/api/add-queue': (d) => id(d.videoId) && player('adicionar', d.videoId),
    '/api/queue-jump': (d) => player('pular', Number(d.index)),
    '/api/queue-remove': (d) => player('tirar', Number(d.index)),
    '/api/lyrics-save': (d) => !!d.title && letras.salvar(d),
  };

  return http.createServer(async (req, res) => {
    const manda = (status, tipo, corpo) => {
      res.writeHead(status, { 'Content-Type': tipo, 'Content-Length': Buffer.byteLength(corpo), 'Cache-Control': 'no-store', 'X-Content-Type-Options': 'nosniff' });
      res.end(req.method === 'HEAD' ? '' : corpo);
    };
    const json = (status, x) => manda(status, 'application/json; charset=utf-8', JSON.stringify(x));
    try {
      if (!permitido(req)) return json(403, { status: 'error' });
      const u = new URL(req.url, 'http://pc');
      if (req.method === 'GET' || req.method === 'HEAD') {
        if (u.pathname === '/') return manda(200, 'text/html; charset=utf-8', pagina);
        if (u.pathname === '/api/capa') {
          const c = await capa(u.searchParams.get('u') || '', u.searchParams.get('t'));
          return c ? manda(200, c.tipo, c.dados) : json(404, { status: 'error' });
        }
        if (Object.hasOwn(GET, u.pathname)) return json(200, await GET[u.pathname](u.searchParams));
      } else if (req.method === 'POST' && Object.hasOwn(POST, u.pathname)) {
        const ok = await POST[u.pathname](await lerCorpo(req));
        return ok ? json(200, { status: 'success' }) : json(500, { status: 'error' });
      }
      json(404, { status: 'error' });
    } catch (e) {
      console.log('[API]', req.method, req.url.split('?')[0], e.message);
      if (!res.headersSent) json(500, { status: 'error', message: 'O player não respondeu.' });
    }
  });
}

module.exports = { criarServidor, capa, Letras, letraSincronizada, lerSincronizada, ipDaRede, chaveMusica, limparTitulo, artistaPrincipal };
