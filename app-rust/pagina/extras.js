// Também roda dentro da página: som (equalizador, volume nivelado, silêncios, visualizador) e opções do player.
// Nada aqui mexe nos anúncios: durante eles, velocidade e silêncios ficam parados.
(() => {
  if (window.__extras) return;
  const FREQ = [32, 64, 125, 250, 500, 1000, 2000, 4000, 8000, 16000];
  let op = {};
  const el = (s) => document.querySelector(s);
  const mp = () => document.getElementById('movie_player');
  const video = () => el('#movie_player video');
  const estado = () => { try { return el('#queue').getState(); } catch { return null; } };
  const anuncio = () => !!estado()?.player?.adPlaying;

  // ---- som: o áudio só passa por aqui se alguma opção precisar
  let ctx = null, no = null;
  const fontes = new WeakMap();
  const precisaSom = () => !!(op.eq || op.nivelar || op.silencio || op.visualizador);

  function montarSom() {
    const v = video();
    if (!v || (!ctx && !precisaSom())) return;
    if (!ctx) ctx = new AudioContext({ latencyHint: 'playback' });
    if (!no || no.v !== v) {
      no?.saida.disconnect();
      let fonte = fontes.get(v);
      if (!fonte) { fonte = ctx.createMediaElementSource(v); fontes.set(v, fonte); }
      const filtros = FREQ.map((f, i) => {
        const b = ctx.createBiquadFilter();
        b.type = i === 0 ? 'lowshelf' : i === FREQ.length - 1 ? 'highshelf' : 'peaking';
        b.frequency.value = f;
        b.Q.value = 1.1;
        return b;
      });
      const c = ctx.createDynamicsCompressor();
      c.threshold.value = -30; c.knee.value = 24; c.ratio.value = 5; c.attack.value = 0.006; c.release.value = 0.28;
      no = { v, fonte, filtros, antes: ctx.createGain(), pre: ctx.createGain(), comp: c, analise: ctx.createAnalyser(), saida: ctx.createGain() };
      no.analise.fftSize = 2048;
      no.analise.smoothingTimeConstant = 0.78;
      v.addEventListener('play', () => ctx.resume());
      v.addEventListener('volumechange', acertarVolume);
    }
    ligar();
    if (!v.paused) ctx.resume();
  }

  // Liga as peças na ordem, pulando as desligadas
  function ligar() {
    if (!no) return;
    const { fonte, filtros, antes, pre, comp, analise, saida } = no;
    for (const n of [fonte, antes, pre, ...filtros, comp, analise, saida]) n.disconnect();
    const maior = op.eq ? Math.max(0, ...op.ganhos) : 0;
    filtros.forEach((f, i) => { f.gain.value = op.eq ? op.ganhos[i] || 0 : 0; });
    pre.gain.value = 10 ** (-maior / 20);          // abre espaço para o reforço não distorcer
    const corrente = [fonte, antes, ...(op.eq ? [pre, ...filtros] : []), ...(op.nivelar ? [comp] : []), analise, saida, ctx.destination];
    corrente.reduce((a, b) => (a.connect(b), b));
    acertarVolume();
  }

  // O volume do site é aplicado antes de chegar aqui. Desfaz na entrada e refaz na saída,
  // senão o nivelador e o detector de silêncio mudariam conforme o volume.
  function acertarVolume() {
    if (!no) return;
    const v = no.v.muted ? 0 : no.v.volume, util = v > 0.004;
    no.antes.gain.value = util ? 1 / v : 1;
    no.saida.gain.value = util ? v : 1;
  }

  const onda = new Float32Array(2048);
  let quieto = 0, correndo = false;
  function vigiarSilencio() {
    const v = no?.v;
    const vale = op.silencio && v && !v.paused && !v.seeking && !v.muted && v.volume > 0.02 && ctx.state === 'running' && !anuncio();
    if (!vale) { quieto = 0; if (correndo) { correndo = false; velocidade(); } return; }
    no.analise.getFloatTimeDomainData(onda);
    let s = 0;
    for (const x of onda) s += x * x;
    const mudo = Math.sqrt(s / onda.length) < 0.0025;          // uns -52 dB
    quieto = mudo ? quieto + 1 : 0;
    if (mudo && quieto > 16 && !correndo) { correndo = true; v.playbackRate = 4; }
    else if (!mudo && correndo) { correndo = false; velocidade(); }
  }
  setInterval(vigiarSilencio, 50);

  function velocidade() {
    const v = video();
    if (!v || correndo) return;
    const r = anuncio() ? 1 : op.velocidade || 1;
    if (Math.abs(v.playbackRate - r) > 0.001) v.playbackRate = r;
  }

  // ---- visualizador: o app desenha, aqui só saem os números (0 a 1)
  function espectro(n = 48) {
    if (!no || no.v.paused || ctx.state !== 'running') return [];
    const d = new Uint8Array(no.analise.frequencyBinCount);
    no.analise.getByteFrequencyData(d);
    return Array.from({ length: n }, (_, i) => {
      const a = Math.floor(2 * (380 / 2) ** (i / n)), b = Math.max(a + 1, Math.floor(2 * (380 / 2) ** ((i + 1) / n)));
      let m = 0;
      for (let k = a; k < b; k++) m = Math.max(m, d[k]);
      return +((m / 255) ** 1.6).toFixed(3);
    });
  }

  // ---- a cada música nova
  let musica = '', desde = 0, trocou = false, avaliou = false, puladas = 0;
  function vigiarMusica() {
    const p = mp();
    if (!p?.getVideoData) return;
    if (video() && no && no.v !== video()) montarSom();
    velocidade();
    if (anuncio()) return;
    const id = p.getVideoData()?.video_id || '';
    if (id !== musica) { musica = id; desde = Date.now(); trocou = avaliou = false; if (id) qualidade(); }
    if (!id) return;
    const passou = Date.now() - desde;
    if (op.soMusica && !trocou && passou > 600) {
      const a = el('ytmusic-av-toggle');
      const b = a?.querySelector('button.song-button');
      if (b && a.hasAttribute('selected-queue-item-has-counterpart') && b.getAttribute('aria-pressed') === 'false') b.click();
      if (passou > 5000 || b?.getAttribute('aria-pressed') === 'true') trocou = true;
    }
    if (op.pularNaoGostei && !avaliou && passou > 1800) {
      avaliou = true;
      const ruim = el('ytmusic-player-bar ytmusic-like-button-renderer')?.getAttribute('like-status') === 'DISLIKE';
      puladas = ruim ? puladas + 1 : 0;
      if (ruim && puladas <= 10 && p.getPlayerState() === 1) p.nextVideo();
    }
  }
  setInterval(vigiarMusica, 400);

  function qualidade() {
    const p = mp();
    if (!p?.setPlaybackQualityRange) return;
    const q = op.qualidade || 'auto';
    if (q === 'auto') { if (qualidade.mudou) { p.setPlaybackQualityRange('auto', 'auto'); qualidade.mudou = false; } return; }
    const tem = p.getAvailableQualityLevels?.() || [];
    const ordem = ['highres', 'hd2160', 'hd1440', 'hd1080', 'hd720', 'large', 'medium', 'small', 'tiny'];
    const usa = ordem.slice(ordem.indexOf(q)).find((x) => tem.includes(x));      // a pedida ou a melhor abaixo dela
    if (usa) { p.setPlaybackQualityRange(usa, usa); qualidade.mudou = true; }
  }

  // "Reprodução automática" do site: com a opção ligada, a música para quando a fila acaba
  function autoplay(antes) {
    if (!!antes.pararNoFim === !!op.pararNoFim && !op.pararNoFim) return;
    const b = el('#automix'), ligado = estado()?.queue?.autoplay;
    if (b && ligado !== undefined && ligado === !!op.pararNoFim) b.click();
  }

  function aplicar(novas) {
    const antes = op;
    op = { ...novas, ganhos: FREQ.map((_, i) => Math.max(-12, Math.min(12, Number(novas.ganhos?.[i]) || 0))) };
    montarSom();
    velocidade();
    qualidade();
    autoplay(antes);
    return true;
  }

  async function janelinha() {
    const v = video();
    if (document.pictureInPictureElement) { await document.exitPictureInPicture(); return true; }
    if (!v || !v.videoWidth) return false;
    await v.requestPictureInPicture();
    return true;
  }

  // Cores tiradas da capa (null volta para as do tema)
  function cores(c) {
    const s = document.documentElement.style;
    for (const [n, v] of [['--pn-destaque-1', c?.forte], ['--pn-destaque-2', c?.clara], ['--pn-amarelo', c?.clara]]) v ? s.setProperty(n, v, 'important') : s.removeProperty(n);
    return true;
  }

  const diagnostico = () => ({ op, ctx: ctx?.state, ligado: !!no, velocidade: video()?.playbackRate, correndo  });
  Object.defineProperty(window, '__extras', { value: Object.freeze({ aplicar, janelinha, cores, diagnostico, espectro }) });
})();
