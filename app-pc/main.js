// SolarMusic: abre o site oficial do YouTube Music numa janela própria, com barra lateral e painel de letra,
// e já traz dentro dele o servidor que o celular e o Nintendo Switch usam para controlar a música.
const { app, BrowserWindow, Menu, Notification, Tray, WebContentsView, dialog, ipcMain, nativeImage, screen, session, shell } = require('electron');
const fs = require('fs');
const path = require('path');
const { criarServidor, capa, Letras, letraSincronizada, ipDaRede } = require('./servidor');
const { corDaCapa } = require('./cor');
const { Discord } = require('./discord');
const QRCode = require('./qrcode');
const NIVEL_QR = require('./qrcode/QRErrorCorrectLevel');

const INICIO = 'https://music.youtube.com/';
const PORTA = Number(process.env.CONTROLE_PORTA) || 5000;
const NOME = 'SolarMusic';
const DISCORD_ID = '1586816140766748785';        // aplicativo SolarMusic no portal do Discord (é público, não é senha)
const ler = (f) => fs.readFileSync(path.join(__dirname, f), 'utf8');
const PLAYER = ler('player.js') + ';\n' + ler('extras.js'), PAGINA = ler('pagina.html'), TEMA = ler('tema.css') + ler('neon-extra.css'), AJUSTES = ler('ajustes.css');
const ICONE = path.join(__dirname, 'icone.ico');
const BARRA = 60, PAINEL = 370;       // larguras da barra de ícones e do painel lateral
const ESCONDIDO = process.argv.includes('--oculto');      // aberto junto com o Windows: só o ícone perto do relógio

// Sites que podem abrir dentro da janela: o player e o login do Google. O resto vai para o navegador.
const DENTRO = [/^music\.youtube\.com$/, /^(www\.|accounts\.|consent\.)?youtube\.com$/, /^accounts\.google\.[a-z.]+$/, /^consent\.google\.[a-z.]+$/, /^myaccount\.google\.com$/];

// "SolarMusic.exe --sair" fecha o app que já está aberto (o instalador usa isso para atualizar)
const SAIR = process.argv.includes('--sair');

// O app se chamava "controle-musica-pc": leva o login, as letras e os ajustes para a pasta nova
function pastaDeDados() {
  const nova = path.join(app.getPath('appData'), 'SolarMusic'), antiga = path.join(app.getPath('appData'), 'controle-musica-pc');
  if (fs.existsSync(path.join(nova, 'config.json')) || !fs.existsSync(antiga)) return nova;
  if (SAIR) return antiga;          // só veio fechar: não mexe em nada
  try {
    if (fs.existsSync(nova)) fs.renameSync(nova, nova + '-' + Date.now());
    fs.renameSync(antiga, nova);
    return nova;
  } catch { return antiga; }        // ainda em uso: tenta de novo na próxima vez
}
app.setPath('userData', process.env.CONTROLE_DADOS || pastaDeDados());
app.commandLine.appendSwitch('autoplay-policy', 'no-user-gesture-required');         // o celular pode dar play

let janela = null;      // a "casca": barra lateral e painel
let site = null;        // o YouTube Music, encaixado na esquerda
let letras = null;
let endereco = '';
let erroServidor = '';
let telaCheia = false;
let bandeja = null;
let saindo = false;
let chaveTema = null;
let chaveDescanso = null;

// ---------------------------------------------------------------- configuração

const ARQ_CONFIG = () => path.join(app.getPath('userData'), 'config.json');
// painel: '' (fechado), 'letra', 'celular', 'som' ou 'ajustes'
const config = { painel: 'letra', tema: true, fonte: 20, bandeja: true, avisouBandeja: false, janela: null, maximizada: false, opcoes: {} };

// Opções das abas Som e Ajustes: valor padrão e o que é aceito
const OPCOES = {
  eq: [false], ganhos: [[0, 0, 0, 0, 0, 0, 0, 0, 0, 0], (g) => Array.isArray(g) && g.length === 10 && g.every((x) => Math.abs(x) <= 12)],
  nivelar: [false], silencio: [false], visualizador: [false], velocidade: [1, (v) => v >= 0.5 && v <= 2],
  volumePreciso: [true], soMusica: [false], pularNaoGostei: [false], pararNoFim: [false],
  qualidade: ['auto', (q) => ['auto', 'hd1080', 'hd720', 'large', 'medium', 'tiny'].includes(q)],
  corAlbum: [false], relogio: [false], notificar: [false], discord: [false],
};
function valida(k, v) {
  const o = Object.hasOwn(OPCOES, k) && OPCOES[k];
  return !!o && typeof v === typeof o[0] && (!o[1] || o[1](v));
}
const opcoes = Object.fromEntries(Object.entries(OPCOES).map(([k, [v]]) => [k, v]));
function lerConfig() {
  try {
    const c = JSON.parse(fs.readFileSync(ARQ_CONFIG(), 'utf8'));
    for (const k of Object.keys(config)) if (typeof c[k] === typeof config[k] || k === 'janela') config[k] = c[k];
  } catch { /* primeira vez */ }
  if (config.painel) config.painel = 'letra';
  for (const [k, v] of Object.entries(config.opcoes || {})) if (valida(k, v)) opcoes[k] = v;
}
let relogioConfig;
function salvarConfig() {
  clearTimeout(relogioConfig);
  relogioConfig = setTimeout(gravarConfig, 400);
}
function gravarConfig() {
  clearTimeout(relogioConfig);
  try { fs.writeFileSync(ARQ_CONFIG(), JSON.stringify(config, null, 1)); } catch (e) { console.log('[CONFIG]', e.message); }
}

// ---------------------------------------------------------------- janela

function podeAbrir(url) {
  try {
    const u = new URL(url);
    return u.protocol === 'https:' && DENTRO.some((r) => r.test(u.hostname));
  } catch { return false; }
}
function abrirFora(url) { if (/^https:\/\//.test(url)) shell.openExternal(url); }

// Só reaproveita a posição se ela ainda cai dentro de algum monitor
function posicaoSalva() {
  const j = config.janela;
  if (!j || ![j.x, j.y, j.width, j.height].every(Number.isFinite)) return {};
  const a = screen.getDisplayMatching(j).workArea;
  const visivel = Math.min(j.x + j.width, a.x + a.width) - Math.max(j.x, a.x) > 200 && j.y >= a.y - 10 && j.y < a.y + a.height - 80;
  return visivel ? j : { width: Math.min(j.width, a.width), height: Math.min(j.height, a.height) };
}

function criarJanela() {
  janela = new BrowserWindow({
    width: 1440, height: 860, ...posicaoSalva(), minWidth: 900, minHeight: 480,
    backgroundColor: '#0a0f24', autoHideMenuBar: true, title: NOME, icon: ICONE, show: !ESCONDIDO && process.env.CONTROLE_OCULTO !== '1',
    webPreferences: { preload: path.join(__dirname, 'casca', 'ponte.js'), contextIsolation: true, sandbox: true, nodeIntegration: false },
  });
  if (config.maximizada && janela.isVisible()) janela.maximize();
  janela.webContents.setWindowOpenHandler(() => ({ action: 'deny' }));
  janela.webContents.on('will-navigate', (e) => e.preventDefault());
  janela.loadFile(path.join(__dirname, 'casca', 'casca.html'));

  site = new WebContentsView({ webPreferences: { contextIsolation: true, sandbox: true, nodeIntegration: false, backgroundThrottling: false } });
  site.setBackgroundColor('#0a0f24');
  janela.contentView.addChildView(site);
  const w = site.webContents;
  w.setWindowOpenHandler(({ url }) => {
    if (podeAbrir(url)) return { action: 'allow' };
    abrirFora(url);
    return { action: 'deny' };
  });
  w.on('will-navigate', (e, url) => { if (!podeAbrir(url)) { e.preventDefault(); abrirFora(url); } });
  w.on('did-fail-load', (_e, cod, desc, _u, principal) => { if (principal && cod !== -3) console.log('[FALHOU]', cod, desc); });
  w.on('dom-ready', () => {
    chaveTema = chaveDescanso = null;
    if (w.getURL().startsWith(INICIO)) w.insertCSS(AJUSTES).catch(() => {});
    aplicarTema();
    ultimaMusica = null;
    aplicarOpcoes();
  });
  w.on('enter-html-full-screen', () => { telaCheia = true; encaixar(); });
  w.on('leave-html-full-screen', () => { telaCheia = false; encaixar(); });

  janela.on('resize', encaixar);
  for (const ev of ['resized', 'moved', 'maximize', 'unmaximize']) janela.on(ev, () => {
    config.maximizada = janela.isMaximized();
    if (!config.maximizada && !janela.isMinimized() && !janela.isFullScreen()) config.janela = janela.getBounds();
    salvarConfig();
  });
  janela.on('minimize', () => descansar(true));
  janela.on('restore', () => descansar(false));
  janela.on('page-title-updated', (e) => e.preventDefault());
  janela.on('close', (e) => {
    gravarConfig();
    if (saindo || !config.bandeja || !bandeja) return;
    e.preventDefault();          // a música continua; para sair de vez, é pelo ícone perto do relógio
    if (telaCheia) site.webContents.executeJavaScript('document.exitFullscreen()').catch(() => {});
    janela.hide();
    descansar(true);
    if (!config.avisouBandeja) {
      config.avisouBandeja = true;
      salvarConfig();
      bandeja.displayBalloon({ title: 'Continua tocando aqui', content: 'Clique neste ícone para abrir a janela de novo. Para fechar de vez, clique com o botão direito e escolha Sair.', iconType: 'info' });
    }
  });
  janela.on('session-end', () => { saindo = true; });       // Windows desligando
  janela.on('show', () => { descansar(false); botoesBarra(true); });
  janela.on('closed', () => { gravarConfig(); if (site && !site.webContents.isDestroyed()) site.webContents.close(); janela = site = null; });
  mostrarTitulo();
  encaixar();
  w.loadURL(INICIO);
}

function encaixar() {
  if (!janela || !site) return;
  const [largura, altura] = janela.getContentSize();
  const lado = telaCheia ? 0 : BARRA + (config.painel ? PAINEL : 0);
  site.setBounds({ x: 0, y: 0, width: Math.max(1, largura - lado), height: altura });
}

function mostrarJanela() {
  if (!janela) return;
  if (janela.isMinimized()) janela.restore();
  const primeira = !janela.isVisible();
  janela.show();
  if (primeira && config.maximizada) janela.maximize();
  janela.focus();
}

function mostrarTitulo() { if (janela) janela.setTitle(endereco ? `${NOME}  •  celular e Switch: ${endereco}` : NOME); }

async function aplicarTema() {
  if (!site) return;
  const w = site.webContents;
  if (chaveTema) { const k = chaveTema; chaveTema = null; await w.removeInsertedCSS(k).catch(() => {}); }
  if (config.tema && w.getURL().startsWith(INICIO)) chaveTema = await w.insertCSS(TEMA).catch(() => null);
}

// Minimizado: para as luzes do fundo (a música continua)
async function descansar(sim) {
  if (!site) return;
  const w = site.webContents;
  if (sim && !chaveDescanso) chaveDescanso = await w.insertCSS('body::before, body::after { animation-play-state: paused !important; }').catch(() => null);
  else if (!sim && chaveDescanso) { const k = chaveDescanso; chaveDescanso = null; await w.removeInsertedCSS(k).catch(() => {}); }
}

// ---------------------------------------------------------------- player

// Chama uma função do player.js dentro da página do YouTube Music
const player = (nome, ...args) => naPagina('__controle', nome, args);      // player.js
const extras = (nome, ...args) => naPagina('__extras', nome, args);        // extras.js
async function naPagina(objeto, nome, args) {
  if (!site || !site.webContents.getURL().startsWith(INICIO)) throw new Error('o YouTube Music não está aberto');
  const w = site.webContents;
  // devolve o erro como dado, porque o Electron perde a mensagem dos erros da página
  const codigo = `(async () => { try { return { ok: await window.${objeto}.${nome}(...${JSON.stringify(args)}) }; } catch (e) { return { erro: String((e && e.message) || e).slice(0, 300) }; } })()`;
  if (!(await w.executeJavaScript('!!(window.__controle && window.__extras)'))) await w.executeJavaScript(PLAYER + ';0');
  let relogio;
  const limite = new Promise((_, nao) => { relogio = setTimeout(() => nao(new Error('demorou demais')), 25000); });
  try {
    const r = await Promise.race([w.executeJavaScript(codigo, true), limite]);
    if (r.erro) throw new Error(r.erro);
    return r.ok;
  } finally { clearTimeout(relogio); }
}

// ---------------------------------------------------------------- painel de letra

let naTela = null;       // videoId da letra mostrada
let pedido = 0;
const mandar = (canal, x) => { if (janela && !janela.webContents.isDestroyed()) janela.webContents.send(canal, x); };

async function carregarLetra(forcar) {
  const m = await player('musica').catch(() => ({}));
  if (!m.videoId) { naTela = null; mandar('letra', { vazio: true }); return; }
  if (!m.title || !m.songDuration) { naTela = null; return; }      // ainda carregando: tenta na próxima volta
  if (!forcar && naTela === m.videoId) return;
  naTela = m.videoId;
  const n = ++pedido;
  mandar('letra', { carregando: true, title: m.title, artist: m.artist });
  const [r, tempos] = await Promise.all([letras.buscar(m, player), letraSincronizada(m)]).catch((e) => { console.log('[PAINEL]', e.message); return [null, null]; });
  if (n !== pedido) return;
  if (!r) { mandar('letra', { erro: true, title: m.title, artist: m.artist }); return; }
  const salva = r.source === 'Salva por você';
  mandar('letra', { ...r, linhas: salva ? null : tempos, source: !salva && tempos ? 'LRCLIB' : r.source, salva });
}

let ocupado = false;
async function acompanhar() {
  if (ocupado || !janela || config.painel !== 'letra' || janela.isMinimized() || !janela.isVisible()) return;
  ocupado = true;
  try {
    const antes = Date.now();
    const p = await player('posicao').catch(() => null);
    if (!p || !p.videoId) { if (naTela !== null || p) { naTela = null; mandar('letra', { vazio: true }); } return; }
    if (p.videoId !== naTela) carregarLetra();
    mandar('posicao', { ...p, em: (antes + Date.now()) / 2 });
  } finally { ocupado = false; }
}

// ---------------------------------------------------------------- opções de som, player e visual

const discord = new Discord(DISCORD_ID);
let tentativa;
async function aplicarOpcoes() {
  discord.ligar(opcoes.discord);
  clearTimeout(tentativa);
  try { await extras('aplicar', opcoes); }
  catch { tentativa = setTimeout(aplicarOpcoes, 1500); }      // página ainda carregando
}

function mudarOpcao(k, v) {
  if (!valida(k, v)) return opcoes;
  opcoes[k] = v;
  config.opcoes = opcoes;
  salvarConfig();
  aplicarOpcoes();
  if (k === 'corAlbum') { corDe = null; pintarCapa(musicaAgora); }
  return opcoes;
}

// Cor do álbum: pinta os destaques do site e da barra lateral
let corDe = null;
async function pintarCapa(m) {
  const url = opcoes.corAlbum && m ? m.imageSrc || '' : '';
  if (url === corDe) return;
  corDe = url;
  const c = url ? await capa(url, 160).then((x) => x && corDaCapa(x.dados)).catch(() => null) : null;
  if (corDe !== url) return;
  await extras('cores', c).catch(() => { corDe = null; });
  mandar('cores', c);
}

let aviso = null;
async function notificar(m) {
  if (!opcoes.notificar || !janela || (janela.isFocused() && janela.isVisible())) return;
  const c = await capa(m.imageSrc, 160).catch(() => null);
  aviso?.close();
  aviso = new Notification({ title: m.title, body: m.artist, silent: true, ...(c ? { icon: nativeImage.createFromBuffer(c.dados) } : {}) });
  aviso.on('click', mostrarJanela);
  aviso.show();
}

// Botões na miniatura da barra de tarefas
const figuras = Object.fromEntries(['ant', 'play', 'pausa', 'prox'].map((n) => [n, path.join(__dirname, 'barra', n + '.png')]));
let botoesDe = '';
function botoesBarra(forcar) {
  if (!janela || !janela.isVisible()) return;
  const chave = musicaAgora?.title ? String(musicaAgora.isPaused) : '';
  if (!forcar && chave === botoesDe) return;
  botoesDe = chave;
  const b = (tooltip, fig, c) => ({ tooltip, icon: nativeImage.createFromPath(figuras[fig]), click: () => { player('comando', c, {}).catch(() => {}); setTimeout(vigiar, 300); } });
  janela.setThumbarButtons(chave ? [b('Anterior', 'ant', 'previous'), chave === 'true' ? b('Tocar', 'play', 'toggle-play') : b('Pausar', 'pausa', 'toggle-play'), b('Próxima', 'prox', 'next')] : []);
}

// Timer para dormir: por minutos ou quando a música atual acabar
let dormir = null;
function programarSono(x) {
  dormir = null;
  const min = Number(x);
  if (x === 'fim') dormir = musicaAgora?.videoId ? { fim: musicaAgora.videoId } : null;
  else if (min > 0 && min <= 600) dormir = { ate: Date.now() + min * 60000 };
  return estadoSono();
}
const estadoSono = () => (!dormir ? {} : dormir.fim ? { fim: true } : { resta: Math.max(1, Math.ceil((dormir.ate - Date.now()) / 60000)) });

let musicaAgora = null, ultimaMusica = null;
async function vigiar() {
  const m = await player('musica').catch(() => ({}));
  musicaAgora = m.videoId ? m : null;
  const mudou = !!m.title && ultimaMusica !== m.videoId;
  if (mudou) {
    const primeira = ultimaMusica === null;       // acabou de abrir: não avisa
    ultimaMusica = m.videoId;
    if (!primeira && !m.isPaused) notificar(m);
  }
  if (m.title) pintarCapa(m);
  if (opcoes.discord) discord.mostrar(musicaAgora, opcoes.velocidade);
  botoesBarra();
  atualizarBandeja(m);
  if (dormir && (dormir.ate ? Date.now() >= dormir.ate : mudou && m.videoId !== dormir.fim)) {
    dormir = null;
    await player('comando', 'pause', {}).catch(() => {});
    mandar('sono', {});
  } else if (dormir) mandar('sono', estadoSono());
}

// ---------------------------------------------------------------- ícone perto do relógio

let ultimoMenu = '';
function criarBandeja() {
  bandeja = new Tray(nativeImage.createFromPath(ICONE));
  bandeja.on('click', () => { if (janela && janela.isVisible() && !janela.isMinimized() && janela.isFocused()) janela.close(); else mostrarJanela(); });
  bandeja.on('balloon-click', mostrarJanela);
  atualizarBandeja({});
  setInterval(vigiar, 1000);
}

const curto = (t, n) => (t.length > n ? t.slice(0, n - 1).trimEnd() + '…' : t);
function atualizarBandeja(m) {
  if (!bandeja || bandeja.isDestroyed()) return;
  const nome = m.title ? curto(m.title, 60) + (m.artist ? '\n' + curto(m.artist, 40) : '') : '';
  const chave = nome + '|' + m.isPaused;
  if (chave === ultimoMenu) return;       // refazer o menu à toa fecharia ele na cara da pessoa
  ultimoMenu = chave;
  bandeja.setToolTip(curto(nome || NOME, 120));
  const cmd = (c) => () => player('comando', c, {}).catch((e) => console.log('[BANDEJA]', e.message)).finally(() => setTimeout(vigiar, 300));
  bandeja.setContextMenu(Menu.buildFromTemplate([
    // "&" sozinho vira atalho de teclado no menu
    { label: m.title ? curto(m.title, 45).replace(/&/g, '&&') : 'Nada tocando', enabled: false },
    { type: 'separator' },
    { label: m.isPaused === false ? 'Pausar' : 'Tocar', enabled: !!m.title, click: cmd('toggle-play') },
    { label: 'Próxima', enabled: !!m.title, click: cmd('next') },
    { label: 'Anterior', enabled: !!m.title, click: cmd('previous') },
    { type: 'separator' },
    { label: 'Abrir a janela', click: mostrarJanela },
    { label: 'Sair', click: () => { saindo = true; app.quit(); } },
  ]));
}

// ---------------------------------------------------------------- abrir junto com o Windows

const ENTRADA = () => ({ path: process.execPath, name: 'SolarMusic', args: app.isPackaged ? ['--oculto'] : [app.getAppPath(), '--oculto'] });
// Procura pelo nome. "enabled" também fica falso se a pessoa desligar no Gerenciador de Tarefas.
const abreComWindows = () => (app.getLoginItemSettings().launchItems || []).some((x) => x.name === ENTRADA().name && x.enabled);
function mudarInicio(sim) {
  app.setLoginItemSettings({ ...ENTRADA(), openAtLogin: sim, enabled: sim });
  return abreComWindows();
}

// ---------------------------------------------------------------- aba Celular

function dadosCelular() {
  if (!endereco) return { erro: erroServidor || 'Ligando...' };
  const url = 'http://' + endereco;
  const q = new QRCode(-1, NIVEL_QR.M);
  q.addData(url);
  q.make();
  return { url, qr: q.modules.map((l) => l.map((x) => (x ? 1 : 0))) };
}

// O IP pode mudar com o app aberto (outra rede, roteador reiniciado)
function conferirEndereco() {
  if (!endereco) return;
  const novo = ipDaRede() + ':' + PORTA;
  if (novo === endereco) return;
  endereco = novo;
  console.log('[SERVIDOR] agora em http://' + endereco);
  mostrarTitulo();
  mandar('celular', dadosCelular());
}

// Só a casca pode mandar estes pedidos
function atender(canal, f) {
  ipcMain.handle(canal, (e, ...args) => {
    if (!janela || e.sender !== janela.webContents) throw new Error('proibido');
    return f(...args);
  });
}

function ligarCasca() {
  atender('config', () => ({ painel: config.painel, tema: config.tema, fonte: config.fonte, bandeja: config.bandeja, inicio: abreComWindows(), opcoes, sono: estadoSono() }));
  atender('opcao', mudarOpcao);
  atender('sono', programarSono);
  atender('janelinha', () => extras('janelinha').catch(() => false));
  atender('painel', (qual) => {
    config.painel = ['letra', 'celular', 'som', 'ajustes'].includes(qual) ? qual : '';
    if (config.painel === 'letra') naTela = null;
    encaixar();
    salvarConfig();
    acompanhar();
  });
  atender('celular', dadosCelular);
  atender('bandeja', (sim) => { config.bandeja = !!sim; salvarConfig(); });
  atender('inicio', (sim) => mudarInicio(!!sim));
  atender('tema', (sim) => { config.tema = !!sim; salvarConfig(); return aplicarTema(); });
  atender('fonte', (n) => { config.fonte = Math.max(14, Math.min(36, Math.round(Number(n)) || 20)); salvarConfig(); return config.fonte; });
  atender('tentar', () => carregarLetra(true));
  atender('ir-para', (s) => player('comando', 'seek-to', { seconds: Number(s) }));
  atender('abrir-letras', (url) => { if (/^https:\/\/(www\.letras\.mus\.br|www\.google\.com)\//.test(url)) abrirFora(url); });
  atender('salvar-letra', async (x) => {
    const ok = letras.salvar({ videoId: x.videoId, artist: x.artist, title: x.title, lyrics: x.lyrics });
    if (ok) await carregarLetra(true);
    return ok;
  });
  setInterval(acompanhar, 700);
  setInterval(conferirEndereco, 10000);
}

// ---------------------------------------------------------------- servidor do celular e do Switch

function ligarServidor() {
  letras = new Letras(path.join(app.getPath('userData'), 'letras_salvas.json'), path.join(__dirname, '..', 'letras_salvas.json'));
  const servidor = criarServidor({ player, pagina: PAGINA, letras });
  servidor.on('error', (e) => {
    console.log('[SERVIDOR]', e.message);
    erroServidor = e.code === 'EADDRINUSE' ? 'Outro programa já está usando a porta ' + PORTA + '. Deve ser o iniciar_servidor.bat antigo: feche a janela preta dele e abra este app de novo.' : e.message;
    mandar('celular', dadosCelular());
    if (janela && janela.isVisible()) dialog.showMessageBox(janela, { type: 'warning', title: NOME, message: 'O controle pelo celular não ligou', detail: erroServidor });
  });
  servidor.listen(PORTA, '0.0.0.0', () => {
    endereco = ipDaRede() + ':' + PORTA;
    console.log('[SERVIDOR] http://' + endereco);
    mostrarTitulo();
    mandar('celular', dadosCelular());
  });
}

if (!app.requestSingleInstanceLock() || SAIR) app.quit();
else {
  app.on('second-instance', (_e, argv) => {
    if (argv.includes('--sair')) { saindo = true; app.quit(); }
    else if (!argv.includes('--oculto')) mostrarJanela();
  });
  app.on('before-quit', () => { saindo = true; });
  app.on('will-quit', () => discord.ligar(false));
  app.setAppUserModelId(app.isPackaged ? 'projetinhos.solarmusic' : process.execPath);      // dono das notificações
  app.whenReady().then(() => {
    session.defaultSession.setPermissionRequestHandler((_w, p, ok) => ok(p === 'fullscreen'));   // câmera, microfone, localização: não
    lerConfig();
    ligarServidor();
    ligarCasca();
    criarJanela();
    criarBandeja();
    // testes automáticos, só rodando pelo código-fonte
    if (process.env.CONTROLE_TESTE && !app.isPackaged) require(process.env.CONTROLE_TESTE)({ app, janela, site, player, extras, opcoes, mudarOpcao, programarSono, vigiar, discord, config, mandar, carregarLetra, mostrarJanela, dadosCelular, ENTRADA, bandeja: () => bandeja });
  });
  app.on('window-all-closed', () => app.quit());
}
