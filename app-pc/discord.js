// Mostra no Discord o que está tocando ("Ouvindo SolarMusic").
// Conversa com o Discord aberto neste PC, por um canal local do Windows. Não usa senha nem token.
const net = require('net');

const APERTO = 0, QUADRO = 1, FECHAR = 2, PING = 3, PONG = 4;
const curto = (t, n) => { t = String(t || '').trim(); return [...t].length > n ? [...t].slice(0, n - 1).join('') + '…' : t; };
const texto = (t) => { const x = curto(t, 128); return x.length < 2 ? x + '\u200b\u200b'.slice(x.length ? 1 : 0) : x; };    // o Discord exige 2 letras

class Discord {
  constructor(id, canal = (n) => `\\\\?\\pipe\\discord-ipc-${n}`) {
    this.id = id;
    this.canal = canal;
    this.ligado = false;
    this.pronto = false;
    this.atividade = null;      // o que deve estar aparecendo
    this.enviada = undefined;   // o que já foi mandado
    this.ultimo = 0;
  }

  ligar(sim) {
    if (sim === this.ligado) return;
    this.ligado = sim;
    if (sim) return this.conectar(0);
    clearTimeout(this.relogio);
    clearTimeout(this.espera);
    if (this.pronto) this.mandar(QUADRO, this.pedido(null));       // tira do perfil antes de sair
    this.soquete?.end();
    this.soltar();
  }

  soltar() { this.soquete = null; this.pronto = false; this.enviada = undefined; this.sobra = Buffer.alloc(0); }

  // O Discord pode estar em um de 10 canais. Se não achar, ele está fechado: tenta de novo depois.
  conectar(n) {
    if (!this.ligado) return;
    if (n > 9) { this.relogio = setTimeout(() => this.conectar(0), 20000); return; }
    const s = net.createConnection(this.canal(n));
    let abriu = false;
    s.on('connect', () => { abriu = true; this.soltar(); this.soquete = s; this.mandar(APERTO, { v: 1, client_id: this.id }); });
    s.on('data', (d) => this.receber(d));
    s.on('error', () => {});
    s.on('close', () => {
      if (!abriu) return this.conectar(n + 1);
      if (this.soquete !== s) return;
      this.soltar();
      if (this.ligado) this.relogio = setTimeout(() => this.conectar(0), 15000);
    });
  }

  mandar(tipo, dados) {
    if (!this.soquete?.writable) return;
    const corpo = Buffer.from(JSON.stringify(dados)), cab = Buffer.alloc(8);
    cab.writeInt32LE(tipo, 0);
    cab.writeInt32LE(corpo.length, 4);
    this.soquete.write(Buffer.concat([cab, corpo]));
  }

  receber(d) {
    this.sobra = Buffer.concat([this.sobra, d]);
    while (this.sobra.length >= 8) {
      const tipo = this.sobra.readInt32LE(0), tam = this.sobra.readInt32LE(4);
      if (tam < 0 || tam > 1000000) { this.soquete?.destroy(); return; }
      if (this.sobra.length < 8 + tam) return;
      let x = {};
      try { x = JSON.parse(this.sobra.subarray(8, 8 + tam).toString('utf8')); } catch { /* ignora */ }
      this.sobra = this.sobra.subarray(8 + tam);
      if (tipo === PING) this.mandar(PONG, x);
      else if (tipo === FECHAR) { console.log('[DISCORD]', x.message || 'fechou'); this.soquete?.end(); return; }
      else if (x.evt === 'READY') { this.pronto = true; this.atualizar(); }
      else if (x.evt === 'ERROR') console.log('[DISCORD]', x.data?.message);
    }
  }

  pedido(atividade) { return { cmd: 'SET_ACTIVITY', args: { pid: process.pid, activity: atividade }, nonce: String(Date.now()) + Math.random().toString(36).slice(2) }; }

  // Só manda quando muda, e com intervalo: o Discord aceita umas 5 mudanças a cada 20 s
  atualizar() {
    if (!this.pronto) return;
    const chave = JSON.stringify(this.atividade);
    if (chave === this.enviada) return;
    clearTimeout(this.espera);
    const falta = this.ultimo + 4000 - Date.now();
    if (falta > 0) { this.espera = setTimeout(() => this.atualizar(), falta); return; }
    this.ultimo = Date.now();
    this.enviada = chave;
    this.mandar(QUADRO, this.pedido(this.atividade));
  }

  /** m = música de agora (ou null). Pausado some do perfil. */
  mostrar(m, vel = 1) {
    if (!this.ligado) return;
    if (!m || !m.title || m.isPaused) { this.atividade = null; this.inicio = null; return this.atualizar(); }
    // o começo é calculado pelo tempo da música; diferença pequena é só atraso de leitura
    const comeco = Date.now() - (m.elapsedSeconds * 1000) / vel;
    if (!this.inicio || this.inicio.id !== m.videoId || this.inicio.vel !== vel || Math.abs(this.inicio.ms - comeco) > 3000) this.inicio = { id: m.videoId, vel, ms: comeco };
    const ini = Math.round(this.inicio.ms);
    const link = 'https://music.youtube.com/watch?v=' + encodeURIComponent(m.videoId);
    this.atividade = {
      type: 2,                          // "Ouvindo"
      details: texto(m.title),
      state: texto(m.artist || 'YouTube Music'),
      timestamps: m.songDuration ? { start: ini, end: Math.round(ini + (m.songDuration * 1000) / vel) } : { start: ini },
      assets: /^https:\/\//.test(m.imageSrc || '') && m.imageSrc.length <= 256 ? { large_image: m.imageSrc, large_text: texto(m.title) } : undefined,
      buttons: [{ label: 'Ouvir no YouTube Music', url: link }],
    };
    this.atualizar();
  }
}

module.exports = { Discord };
