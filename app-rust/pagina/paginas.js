// Lê as páginas do YouTube Music (início, biblioteca, álbuns, artistas, busca) e devolve só o que as telas do app mostram.
(() => {
  const el = (s) => document.querySelector(s);
  const pedir = (caminho, corpo) => el('ytmusic-app').networkManager.fetch(caminho, corpo);
  const acha = (x, nome, r = []) => {
    if (x && typeof x === 'object') {
      if (!Array.isArray(x) && nome in x) r.push(x[nome]);
      for (const v of Object.values(x)) acha(v, nome, r);
    }
    return r;
  };
  const texto = (t) => (t && (t.runs ? t.runs.map((r) => r.text).join('') : t.simpleText)) || '';
  const capa = (x) => { const t = acha(x, 'thumbnails')[0]; return (t && t.length && t[t.length - 1].url) || ''; };
  const ehDuracao = (t) => /^\d+(:\d\d)+$/.test(t || '');

  // Para onde um item leva: uma música, ou uma página (álbum, playlist, artista)
  function destino(ep) {
    const b = ep?.browseEndpoint, w = ep?.watchEndpoint, l = ep?.watchPlaylistEndpoint;
    if (b?.browseId) {
      const tipo = b.browseEndpointContextSupportedConfigs?.browseEndpointContextMusicConfig?.pageType || '';
      return { id: b.browseId, params: b.params || '', tipo: /ARTIST|USER_CHANNEL/.test(tipo) ? 'artista' : /ALBUM|AUDIOBOOK/.test(tipo) ? 'album' : /PLAYLIST/.test(tipo) || /^VL/.test(b.browseId) ? 'playlist' : 'pagina' };
    }
    if (w?.videoId) return { video: w.videoId, lista: w.playlistId || '' };
    if (l?.playlistId) return { lista: l.playlistId };
    return null;
  }

  function item(x) {
    const g = x.musicNavigationButtonRenderer;       // momentos e gêneros
    if (g) { const d = destino(g.clickCommand); return d && { titulo: texto(g.buttonText), sub: '', capa: '', ...d, tipo: 'genero' }; }
    const q = x.musicTwoRowItemRenderer, r = x.musicResponsiveListItemRenderer;
    if (q) {
      const d = destino(q.navigationEndpoint);
      return d && { titulo: texto(q.title), sub: texto(q.subtitle), capa: capa(q.thumbnailRenderer), larga: /16_9|RECTANGLE/.test(q.aspectRatio || ''), ...d, lista: d.lista || acha(q.thumbnailOverlay, 'watchPlaylistEndpoint')[0]?.playlistId || acha(q.thumbnailOverlay, 'watchEndpoint')[0]?.playlistId || '' };
    }
    if (r) {
      const col = (r.flexColumns || []).map((c) => c.musicResponsiveListItemFlexColumnRenderer?.text);
      const toca = acha(r.overlay, 'watchEndpoint')[0];
      const video = r.playlistItemData?.videoId || toca?.videoId;
      const fixa = texto(r.fixedColumns?.[0]?.musicResponsiveListItemFixedColumnRenderer?.text);
      const partes = texto(col[1]).split(' • ');
      const base = { titulo: texto(col[0]), capa: capa(r.thumbnail) };
      if (video) {
        const dur = [fixa, ...partes].find(ehDuracao) || '';
        const links = (col[1]?.runs || []).concat(col[2]?.runs || []).map((t) => destino(t.navigationEndpoint)).filter(Boolean);
        return { ...base, video, lista: toca?.playlistId || '', sub: partes.filter((p) => p && !ehDuracao(p)).join(' • '), dur, numero: Number(texto(r.index)) || 0,
          cinza: r.musicItemRendererDisplayPolicy === 'MUSIC_ITEM_RENDERER_DISPLAY_POLICY_GREY_OUT',
          artista: links.find((l) => l.tipo === 'artista')?.id || '', album: links.find((l) => l.tipo === 'album')?.id || '' };
      }
      const d = destino(r.navigationEndpoint);
      return d && { ...base, sub: texto(col[1]), ...d };
    }
    return null;
  }

  // As partes da página, na ordem em que aparecem
  function secoes(x, s = []) {
    if (!x || typeof x !== 'object') return s;
    if (Array.isArray(x)) { for (const v of x) secoes(v, s); return s; }
    for (const [k, v] of Object.entries(x)) {
      let itens = null, titulo = '', mais = null, faixas = false;
      if (k === 'musicCarouselShelfRenderer') {
        const h = v.header?.musicCarouselShelfBasicHeaderRenderer;
        titulo = texto(h?.title); itens = v.contents; mais = destino(h?.moreContentButton?.buttonRenderer?.navigationEndpoint || h?.title?.runs?.[0]?.navigationEndpoint);
        faixas = !!itens?.[0]?.musicResponsiveListItemRenderer;
      } else if (k === 'musicShelfRenderer' || k === 'musicPlaylistShelfRenderer') {
        titulo = texto(v.title); itens = v.contents; mais = destino(v.bottomEndpoint || v.title?.runs?.[0]?.navigationEndpoint); faixas = true;
      } else if (k === 'gridRenderer') { titulo = texto(v.header?.gridHeaderRenderer?.title); itens = v.items; }
      else if (k === 'musicCardShelfRenderer') {
        const d = destino(v.title?.runs?.[0]?.navigationEndpoint) || destino(v.onTap);
        const principal = d && { titulo: texto(v.title), sub: texto(v.subtitle).replace(/^.*?(?=\S)/, ''), capa: capa(v.thumbnail), ...d };
        s.push({ titulo: texto(v.header?.musicCardShelfHeaderBasicRenderer?.title) || 'Melhor resultado', faixas: true, mais: null, itens: [principal, ...(v.contents || []).map(item)].filter(Boolean) });
        continue;
      }
      if (itens) {
        const l = itens.map(item).filter((i) => i && i.titulo);
        if (l.length) s.push({ titulo, faixas, mais: mais?.id ? mais : null, itens: l });
      } else if (k !== 'header' && k !== 'background') secoes(v, s);
    }
    return s;
  }

  const ficha = (r) => acha(r, 'continuationItemRenderer').map((c) => acha(c, 'token')[0]).find(Boolean) || acha(r, 'nextContinuationData')[0]?.continuation || '';

  function cabecalho(r) {
    const nomes = ['musicResponsiveHeaderRenderer', 'musicDetailHeaderRenderer', 'musicImmersiveHeaderRenderer', 'musicVisualHeaderRenderer', 'musicHeaderRenderer'];
    const qual = nomes.find((n) => acha(r, n).length);
    if (!qual) return {};
    const h = acha(r, qual)[0];
    const botao = (nome) => destino(acha(h, nome).map((b) => acha(b, 'watchPlaylistEndpoint')[0] ? { watchPlaylistEndpoint: acha(b, 'watchPlaylistEndpoint')[0] } : { watchEndpoint: acha(b, 'watchEndpoint')[0] }).find((e) => destino(e)));
    return { titulo: texto(h.title), sub: [texto(h.straplineTextOne), texto(h.subtitle)].filter(Boolean).join(' • '), sub2: texto(h.secondSubtitle) || texto(h.monthlyListenerCount),
      descricao: texto(acha(h, 'description').find((d) => d?.runs)).slice(0, 600), capa: capa(h.thumbnail || h.foregroundThumbnail),
      artista: qual === 'musicImmersiveHeaderRenderer' || qual === 'musicVisualHeaderRenderer', tocar: botao('musicPlayButtonRenderer') || botao('playButton') || botao('startRadioButton') };
  }

  const montar = (r) => {
    const s = secoes(r.contents || r.continuationContents || r.onResponseReceivedActions || {});
    // itens soltos: continuação de uma lista
    if (!s.length) { const l = acha(r, 'continuationItems').flat().concat(acha(r.continuationContents, 'contents').flat()).map(item).filter((i) => i && i.titulo); if (l.length) s.push({ titulo: '', faixas: l.some((i) => i.video), itens: l }); }
    return { secoes: s, mais: ficha(r) };
  };

  async function pagina(id, params) {
    const r = await pedir('/browse', { browseId: id, ...(params ? { params } : {}) });
    return { id, ...cabecalho(r), ...montar(r) };
  }
  async function continuar(token) { return montar(await pedir('/browse', { continuation: token })); }

  async function buscar(termo, filtro) {
    const r = await pedir('/search', { query: termo, ...(filtro ? { params: filtro } : {}) });
    const filtros = acha(r, 'chipCloudChipRenderer').map((c) => ({ nome: texto(c.text), params: acha(c.navigationEndpoint, 'params')[0] || '' })).filter((c) => c.nome && c.params);
    return { ...montar(r), filtros: filtro ? [] : filtros };
  }
  async function sugestoes(termo) {
    const r = await pedir('/music/get_search_suggestions', { input: termo });
    return acha(r, 'searchSuggestionRenderer').map((s) => texto(s.suggestion)).filter(Boolean).slice(0, 8);
  }

  // Abre uma lista a partir de uma música, como clicar nela no site (sem recarregar a página).
  // Logo que o site abre, ele pode ignorar o pedido: confere e pede de novo.
  let pedido = 0;
  const assinatura = () => { try { const c = window.__controle; return c.musica().videoId + '|' + c.fila().map((i) => i.videoId).join(); } catch { return ''; } };
  async function tocarLista(lista, video, params) {
    const ep = video ? { watchEndpoint: { videoId: video, ...(lista ? { playlistId: lista } : {}), ...(params ? { params } : {}) } } : { watchPlaylistEndpoint: { playlistId: lista, ...(params ? { params } : {}) } };
    const n = ++pedido, antes = assinatura();
    if (video && !lista && antes.startsWith(video + '|')) { window.__controle.comando('play', {}); return window.__controle.garantir(); }       // já é a música da vez
    for (let vez = 0; vez < 3; vez++) {
      window.__controle?.garantir();
      el('ytmusic-app').dispatchEvent(new CustomEvent('yt-navigate', { bubbles: true, composed: true, detail: { endpoint: ep } }));
      for (let i = 0; i < 12; i++) {
        await new Promise((r) => setTimeout(r, 250));
        if (n !== pedido || assinatura() !== antes) return true;       // mudou, ou a pessoa já pediu outra
      }
      if (video && antes.startsWith(video + '|')) return true;         // já era ela, na mesma lista
    }
    return false;
  }

  function conta() {
    const c = window.ytcfg;
    return { logado: !!c?.get?.('LOGGED_IN'), foto: el('ytmusic-settings-button img')?.src || '' };
  }
  // Vai para a página de login do Google, a mesma do botão Fazer login
  function entrar() { const u = window.ytcfg?.get?.('SIGNIN_URL') || 'https://accounts.google.com/ServiceLogin?service=youtube&continue=https%3A%2F%2Fmusic.youtube.com%2F'; setTimeout(() => location.assign(u), 100); return true; }

  // Tudo o que a barra de baixo precisa, numa chamada só
  function agora() {
    const c = window.__controle, r = {};
    try { r.musica = c.musica(); } catch { r.musica = {}; }
    try { const p = c.posicao(); r.tempo = p.tempo; r.vel = p.vel; r.pausado = p.pausado; } catch { /* ainda sem player */ }
    try { Object.assign(r, c.volume()); } catch { /* idem */ }
    try { r.repetir = c.repetir().mode; r.aleatorio = c.aleatorio().state; } catch { /* idem */ }
    try { r.gostei = c.gostei(); } catch { r.gostei = ''; }
    r.anuncio = !!el('.ad-showing');
    if (r.anuncio) { const v = el('#movie_player video'); r.pausado = !v || v.paused; }        // no anúncio, vale o vídeo que está passando
    r.pronto = !!el('ytmusic-app')?.networkManager && !!el('#queue')?.queue && !!window.ytcfg?.get?.('INNERTUBE_CONTEXT');
    r.logado = conta().logado;
    r.marca = performance.timeOrigin;          // muda quando a página recarrega
    return r;
  }

  const estado = () => { const v = el('#movie_player video'); return { visivel: document.visibilityState, barra: !!el('ytmusic-player-bar'), anuncio: !!el('.ad-showing'), video: v && { t: +v.currentTime.toFixed(1), pausado: v.paused, pronto: v.readyState, rede: v.networkState, src: !!v.src, erro: v.error?.message || '' }, player: document.getElementById('movie_player')?.getPlayerState?.(), dialogo: [...document.querySelectorAll('ytmusic-popup-container tp-yt-paper-dialog, ytmusic-you-there-renderer')].filter((d) => d.offsetParent).map((d) => d.textContent.trim().slice(0, 90)), url: location.pathname + location.search }; };
  const cru = async (caminho, corpo) => { const r = await pedir(caminho, corpo); const f = (x, n) => (n > 9 ? '…' : Array.isArray(x) ? [f(x[0], n + 1), x.length] : x && typeof x === 'object' ? Object.fromEntries(Object.entries(x).filter(([k]) => !/track|logging|click|accessib|menu|responseContext/i.test(k)).map(([k, v]) => [k, f(v, n + 1)])) : typeof x === 'string' ? x.slice(0, 30) : x); return f(r, 0); };
  Object.defineProperty(window, '__paginas', { value: Object.freeze({ estado, pagina, continuar, buscar, sugestoes, tocarLista, conta, entrar, agora, cru }) });
})();
