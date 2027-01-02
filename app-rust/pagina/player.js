// Este arquivo roda DENTRO da página do YouTube Music (o main.js injeta).
// Usa as funções do próprio site: player, fila e a sessão já logada.
(() => {
  const el = (s) => document.querySelector(s);
  const mp = () => { const p = document.getElementById('movie_player'); if (!p || !p.getVideoData) throw new Error('o player ainda não carregou'); return p; };
  const barra = () => { const b = el('ytmusic-player-bar'); if (!b) throw new Error('a barra do player ainda não carregou'); return b; };
  const filaEl = () => { const q = el('#queue'); if (!q || !q.queue) throw new Error('a fila ainda não carregou'); return q; };
  const estadoFila = () => filaEl().getState().queue;
  const buscarNoSite = (caminho, corpo) => el('ytmusic-app').networkManager.fetch(caminho, corpo);
  const espera = (ms) => new Promise((r) => setTimeout(r, ms));

  // Junta todos os objetos com esse nome, em qualquer profundidade
  const acha = (x, nome, r = []) => {
    if (x && typeof x === 'object') {
      if (!Array.isArray(x) && nome in x) r.push(x[nome]);
      for (const v of Object.values(x)) acha(v, nome, r);
    }
    return r;
  };
  const texto = (t) => (t && (t.runs ? t.runs.map((r) => r.text).join('') : t.simpleText)) || '';
  const menorCapa = (x) => { const t = acha(x, 'thumbnails')[0]; return (t && t[0] && t[0].url) || ''; };
  const maiorCapa = (x) => { const t = acha(x, 'thumbnails')[0]; return (t && t.length && t[t.length - 1].url) || ''; };

  // ---- fila
  const principal = (item) => item && (item.playlistPanelVideoRenderer
    || item.playlistPanelVideoWrapperRenderer?.primaryRenderer?.playlistPanelVideoRenderer);
  // A mesma música pode ter dois ids (clipe e áudio)
  const idsDe = (item) => [principal(item)?.videoId,
    ...(item.playlistPanelVideoWrapperRenderer?.counterpart || []).map((c) => c.counterpartRenderer?.playlistPanelVideoRenderer?.videoId)].filter(Boolean);
  const indiceAtual = () => { const q = filaEl().queue; return q.getCurrentItemIndex ? q.getCurrentItemIndex() : estadoFila().selectedItemIndex; };

  // Logo que abre, o site carrega a música mas fica esperando um play. Aqui o app confere e dá o play.
  let olho = 0;
  function garantir() {
    clearInterval(olho);
    let antes = '', n = 0;
    try { antes = mp().getVideoData()?.video_id || ''; } catch { /* ainda sem player */ }
    olho = setInterval(() => {
      if (++n > 50) return clearInterval(olho);
      try {
        const p = mp(), v = el('#movie_player video'), e = p.getPlayerState();
        if (el('.ad-showing') && v && !v.paused) return clearInterval(olho);
        const nova = (p.getVideoData()?.video_id || '') !== antes;
        if (e === 1 && (nova || n > 8) && v.currentTime > 0) return clearInterval(olho);
        if ((nova ? n > 2 : n > 8) && e !== 1 && e !== 3 && v && v.readyState >= 2) p.playVideo();
      } catch { /* carregando */ }
    }, 300);
    return true;
  }

  function fila() {
    const atual = indiceAtual();
    return estadoFila().items.map((item, i) => {
      const r = principal(item);
      return r && { title: texto(r.title) || 'Sem titulo', artist: texto(r.shortBylineText) || 'Artista', thumbnail: menorCapa(r.thumbnail),
        selected: i === atual, index: i, videoId: r.videoId || '', videoIds: idsDe(item) };
    }).filter(Boolean);
  }

  function pular(i) {
    const itens = estadoFila().items;
    if (!Number.isInteger(i) || i < 0 || i >= itens.length) return false;
    garantir();
    filaEl().dispatch({ type: 'SET_INDEX', payload: i });
    if (mp().getPlayerState() === 2) mp().playVideo();
    return true;
  }

  function tirar(i) {
    if (!Number.isInteger(i) || i < 0 || i >= estadoFila().items.length) return false;
    filaEl().dispatch({ type: 'REMOVE_ITEM', payload: i });
    return true;
  }

  async function adicionar(videoId, depoisDaAtual) {
    const antes = estadoFila();
    if (!antes.items.length) { abrir(videoId); return 0; }
    // Pede sempre "depois da atual": com "no fim" o site não devolve a música. A posição é decidida aqui embaixo.
    const r = await buscarNoSite('/music/get_queue', { queueContextParams: antes.queueContextParams,
      queueInsertPosition: 'INSERT_AFTER_CURRENT_VIDEO', videoIds: [videoId] });
    const novos = (r.queueDatas || []).map((d) => d.content).filter(Boolean);
    if (!novos.length) return -1;
    const e = estadoFila();
    const onde = depoisDaAtual ? indiceAtual() + 1 : e.items.length;
    filaEl().dispatch({ type: 'ADD_ITEMS', payload: { nextQueueItemId: e.nextQueueItemId, index: onde, items: novos, shuffleEnabled: false, shouldAssignIds: true } });
    return onde;
  }

  // Sem fila nenhuma: abre a música direto, como clicar nela no site
  // (com um tempinho, para a resposta sair antes de a página recarregar)
  function abrir(videoId) { setTimeout(() => location.assign('/watch?v=' + encodeURIComponent(videoId)), 150); }

  async function tocar(videoId) {
    const itens = estadoFila().items;
    const i = itens.findIndex((x) => idsDe(x).includes(videoId));
    if (i >= 0) {
      if (i === indiceAtual()) { if (mp().getPlayerState() !== 1) mp().playVideo(); return true; }
      return pular(i);
    }
    const onde = await adicionar(videoId, true);
    if (onde < 0) return false;
    if (!itens.length) return true;       // foi aberta direto
    await espera(60);
    return pular(onde);
  }

  // ---- estado
  function musica() {
    const p = mp(), d = p.getVideoData() || {};
    if (!d.video_id) return {};
    let item = null;
    try { item = principal(estadoFila().items[indiceAtual()]); } catch { /* fila carregando */ }
    const daFila = item && idsDe(estadoFila().items[indiceAtual()]).includes(d.video_id) ? item : null;
    return { title: (daFila && texto(daFila.title)) || d.title || '', artist: (daFila && texto(daFila.shortBylineText)) || d.author || '',
      imageSrc: (daFila && maiorCapa(daFila.thumbnail)) || 'https://i.ytimg.com/vi/' + d.video_id + '/hqdefault.jpg',
      isPaused: ![1, 3].includes(p.getPlayerState()), songDuration: Math.round(p.getDuration() || 0),
      elapsedSeconds: Math.floor(p.getCurrentTime() || 0), videoId: d.video_id };
  }
  // Leve e exato, para a letra acompanhar a música
  const posicao = () => { const p = mp(); return { videoId: (p.getVideoData() || {}).video_id || '', tempo: p.getCurrentTime() || 0, pausado: p.getPlayerState() !== 1, vel: el('#movie_player video')?.playbackRate || 1 }; };
  // O site aplica uma curva: 33 na barrinha vira uns 10 no player. Vale sempre o número da barrinha.
  const volume = () => ({ volume: Math.round(barra().getState().player.volume), isMuted: !!mp().isMuted() });
  const repetir = () => ({ mode: estadoFila().repeatMode || 'NONE' });
  const aleatorio = () => ({ state: !!estadoFila().shuffleEnabled });

  // Gostei / Não gostei. Se já está marcado, deixa como está (clicar de novo desmarcaria)
  // O botão Gostei do site demora a trocar de música. Só vale se for da música de agora.
  const marca = { video: '', alvo: '', velho: '' };
  function gostei() {
    const b = el('ytmusic-player-bar ytmusic-like-button-renderer'), alvo = b?.data?.target?.videoId || '', video = mp().getVideoData()?.video_id || '';
    if (video !== marca.video) { marca.velho = marca.video ? marca.alvo : ''; marca.video = video; }
    marca.alvo = alvo;
    if (!alvo) return '';
    let ids = [video];
    try { ids = ids.concat(idsDe(estadoFila().items[indiceAtual()])); } catch { /* fila carregando */ }
    return ids.includes(alvo) || alvo !== marca.velho ? b.getAttribute('like-status') || '' : '';
  }
  function avaliar(qual, alternar) {
    const b = el('ytmusic-player-bar ytmusic-like-button-renderer');
    if (!b || !logado()) return false;
    if (!gostei()) throw new Error('Espere a música começar para marcar.');
    if (!alternar && b.getAttribute('like-status') === qual) return true;
    const botoes = b.querySelectorAll('button');
    if (botoes.length !== 2) return false;
    botoes[qual === 'LIKE' ? 0 : 1].click();
    return true;
  }

  function comando(nome, d) {
    const p = mp();
    if (nome === 'pause' || nome === 'toggle-play') clearInterval(olho);       // quem pausou foi a pessoa
    switch (nome) {
      case 'toggle-play': p.getPlayerState() === 1 ? p.pauseVideo() : p.playVideo(); return true;
      case 'play': p.playVideo(); return true;
      case 'pause': p.pauseVideo(); return true;
      case 'next': p.nextVideo(); return true;
      case 'previous': p.previousVideo(); return true;
      case 'volume': {
        const v = Math.max(0, Math.min(100, Math.round(Number(d.volume))));
        if (!Number.isFinite(v)) return false;
        barra().updateVolume(v);
        return true;
      }
      case 'toggle-mute': barra().onVolumeClick(); return true;
      case 'seek-to': { const s = Number(d.seconds); if (!(s >= 0)) return false; p.seekTo(s, true); return true; }
      case 'shuffle': barra().onShuffleButtonClick(); return true;
      case 'switch-repeat': for (let i = 0; i < Math.min(3, Math.max(1, Number(d.iteration) || 1)); i++) barra().onRepeatButtonClick(); return true;
      case 'like': return avaliar('LIKE', d.alternar);
      case 'dislike': return avaliar('DISLIKE', d.alternar);
      default: return false;
    }
  }

  // ---- busca, playlists e letra
  const ehDuracao = (t) => /^\d+(:\d\d)+$/.test(t);
  function linha(x) {
    const colunas = (x.flexColumns || []).map((c) => c.musicResponsiveListItemFlexColumnRenderer?.text);
    const id = x.playlistItemData?.videoId || acha(x.overlay, 'watchEndpoint')[0]?.videoId;
    const partes = texto(colunas[1]).split(' • ');
    const fixa = texto(x.fixedColumns?.[0]?.musicResponsiveListItemFixedColumnRenderer?.text);
    const d = [fixa, ...partes].find((t) => ehDuracao(t || '')) || '';
    return id && { videoId: id, title: texto(colunas[0]) || 'Sem titulo', artist: partes[0] && !ehDuracao(partes[0]) ? partes[0] : 'Artista', duration: d, thumbnail: menorCapa(x.thumbnail) };
  }

  async function buscar(termo) {
    const r = await buscarNoSite('/search', { query: termo, params: 'EgWKAQIIAWoMEA4QChADEAQQCRAF' });   // só músicas
    return acha(r, 'musicResponsiveListItemRenderer').map(linha).filter(Boolean).slice(0, 20);
  }

  // Lê a lista inteira, pedindo as próximas páginas
  async function paginas(corpo, nome, limite) {
    let r = await buscarNoSite('/browse', corpo);
    const tudo = acha(r, nome);
    for (let i = 0; i < limite; i++) {
      const ficha = acha(r, 'continuationItemRenderer').map((c) => acha(c, 'token')[0]).find(Boolean)
        || acha(r, 'nextContinuationData')[0]?.continuation;
      if (!ficha) break;
      r = await buscarNoSite('/browse', { continuation: ficha });
      const mais = acha(r, nome);
      if (!mais.length) break;
      tudo.push(...mais);
    }
    return tudo;
  }

  async function playlists() {
    if (!logado()) return { auth: false, playlists: [], erro: 'Entre na sua conta do YouTube Music na janela do PC para ver suas playlists.' };
    const itens = await paginas({ browseId: 'FEmusic_liked_playlists' }, 'musicTwoRowItemRenderer', 6);
    return { auth: true, playlists: itens.map((x) => {
      const id = x.navigationEndpoint?.browseEndpoint?.browseId || '';
      const n = /([\d.,]+)\s+(?:itens|item|músicas?|songs?|tracks?|videos?|vídeos?)\b/i.exec(texto(x.subtitle));
      return /^VL/.test(id) && { playlistId: id.slice(2), title: texto(x.title) || 'Playlist', count: n ? Number(n[1].replace(/\D/g, '')) : '', thumbnail: menorCapa(x.thumbnailRenderer) };
    }).filter(Boolean) };
  }

  async function faixas(id) {
    let r = await buscarNoSite('/browse', { browseId: 'VL' + id });
    // só a lista da playlist (a página também traz sugestões)
    const juntar = (y) => acha(y, 'musicResponsiveListItemRenderer');
    const prateleira = acha(r, 'musicPlaylistShelfRenderer')[0];
    const tudo = juntar(prateleira || r);
    let parte = prateleira || r;
    for (let i = 0; i < 10; i++) {
      const ficha = acha(parte, 'continuationItemRenderer').map((c) => acha(c, 'token')[0]).find(Boolean);
      if (!ficha) break;
      parte = await buscarNoSite('/browse', { continuation: ficha });
      const mais = juntar(parte);
      if (!mais.length) break;
      tudo.push(...mais);
    }
    return tudo.map(linha).filter(Boolean);
  }

  async function letra(videoId) {
    const r = await buscarNoSite('/next', { videoId });
    const id = acha(r, 'tabRenderer').map((t) => t.endpoint?.browseEndpoint?.browseId).find((x) => /^MPLY/.test(x || ''));
    if (!id) return null;
    const d = acha(await buscarNoSite('/browse', { browseId: id }), 'musicDescriptionShelfRenderer')[0];
    const t = d && texto(d.description);
    return t ? { lyrics: t, source: texto(d.footer).replace(/^(Fonte|Source):\s*/i, '') || 'YouTube Music' } : null;
  }

  const logado = () => !!window.ytcfg?.get?.('LOGGED_IN');

  Object.defineProperty(window, '__controle', { configurable: true, value: Object.freeze({
    musica, posicao, volume, repetir, aleatorio, fila, pular, tirar, adicionar: async (id) => (await adicionar(id, false)) >= 0, aSeguir: async (id) => (await adicionar(id, true)) >= 0, tocar, comando, garantir, gostei, buscar, playlists, faixas, letra, logado }) });
})();
