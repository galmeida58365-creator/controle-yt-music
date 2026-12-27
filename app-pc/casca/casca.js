// Barra lateral e painel de letra
const $ = (id) => document.getElementById(id);
const api = window.app;
let atual = {};                 // o que o app mandou por último
let linhas = [];                // [{ t, el }] quando a letra tem tempo
let marcada = -1;
let pos = null;                 // { tempo, pausado, em }
let soltoAte = 0;               // a pessoa rolou a letra: não puxa de volta por um tempo
let puxando = 0;
let config = { painel: 'letra', tema: true, fonte: 20, bandeja: true, inicio: false, opcoes: {} };
const ABAS = ['letra', 'celular', 'som', 'ajustes'];
let opcoes = {};

function ajustar() {
  document.body.classList.toggle('aberto', !!config.painel);
  for (const a of ABAS) {
    if (config.painel) $('v-' + a).hidden = a !== config.painel;
    $('b-' + a).setAttribute('aria-pressed', a === config.painel);
  }
  $('o-bandeja').setAttribute('aria-checked', config.bandeja);
  $('o-inicio').setAttribute('aria-checked', config.inicio);
  document.body.classList.toggle('neon', config.tema);
  $('b-tema').setAttribute('aria-pressed', config.tema);
  document.documentElement.style.setProperty('--letra', config.fonte + 'px');
}

function aviso(forte, texto) {
  const d = document.createElement('div');
  d.className = 'aviso';
  if (forte) { const s = document.createElement('strong'); s.textContent = forte; d.append(s); }
  d.append(texto || '');
  $('letra').replaceChildren(d);
}

function mostrar(x) {
  // editando: não troca a tela no meio, mesmo que a música mude
  if (!$('editor').hidden) { atual.proxima = x; return; }
  atual = x;
  linhas = []; marcada = -1; soltoAte = 0;
  $('letra').classList.remove('tempo');
  $('letra').scrollTop = 0;
  $('voltar').hidden = true;
  $('titulo').textContent = x.title || 'Letra';
  $('artista').textContent = x.artist || '';
  $('fonte').textContent = x.source ? 'Fonte: ' + x.source + (x.linhas ? ' (acompanha a música)' : '') : '';
  $('letras').hidden = !x.letrasUrl;
  $('colar').hidden = !x.videoId;
  $('colar').textContent = x.salva ? 'Editar letra' : 'Colar letra';
  if (x.vazio) return aviso('Nada tocando', 'Coloque uma música e a letra aparece aqui.');
  if (x.carregando) return aviso('', 'Procurando a letra...');
  if (x.erro) return aviso('Não consegui buscar a letra', 'Confira a internet. Ela é buscada de novo na próxima música.');
  if (x.linhas) {
    linhas = x.linhas.map((l) => {
      const el = document.createElement('p');
      el.textContent = l.texto || '♪';
      el.addEventListener('click', () => { soltoAte = 0; api.irPara(l.t); });
      return { t: l.t, el };
    });
    $('letra').classList.add('tempo');
    $('letra').replaceChildren(...linhas.map((l) => l.el));
    acompanhar(true);
  } else if (x.lyrics) {
    $('letra').replaceChildren(...x.lyrics.split('\n').map((t) => { const p = document.createElement('p'); p.textContent = t; return p; }));
  } else aviso('Não achei a letra desta música', 'Abra no Letras.com, copie e toque em Colar letra. Ela fica salva e aparece também no celular e no Switch.');
}

function acompanhar(jaja) {
  if (!linhas.length || !pos || pos.videoId !== atual.videoId) return;
  const t = pos.tempo + (pos.pausado ? 0 : ((Date.now() - pos.em) / 1000) * (pos.vel || 1)) + 0.15;
  let i = -1;
  while (i + 1 < linhas.length && linhas[i + 1].t <= t) i++;
  if (config.painel !== 'letra') return;
  const solto = Date.now() < soltoAte;
  $('voltar').hidden = !solto;
  if (i !== marcada) {
    linhas.forEach((l, k) => { l.el.className = k === i ? 'agora' : k < i ? 'passou' : ''; });
    marcada = i;
  } else if (!jaja) return;
  if (!solto) {
    const area = $('letra'), el = linhas[Math.max(0, i)].el;
    puxando = Date.now() + 700;
    area.scrollTo({ top: el.offsetTop - area.offsetTop - area.clientHeight * 0.4 + el.offsetHeight / 2, behavior: jaja ? 'auto' : 'smooth' });
  }
}

function soltar() { if (linhas.length) { soltoAte = Date.now() + 6000; $('voltar').hidden = false; } }
$('letra').addEventListener('wheel', soltar, { passive: true });
$('letra').addEventListener('pointerdown', (e) => { if (e.offsetX > $('letra').clientWidth) soltar(); });      // arrastou a barra de rolagem
$('letra').addEventListener('keydown', (e) => { if (/Arrow|Page|Home|End/.test(e.key)) soltar(); });
$('voltar').addEventListener('click', () => { soltoAte = 0; acompanhar(true); });
setInterval(() => { const estava = !$('voltar').hidden; acompanhar(estava && Date.now() >= soltoAte); }, 120);

for (const a of ABAS) $('b-' + a).addEventListener('click', () => {
  config.painel = config.painel === a ? '' : a;
  ajustar();
  api.painel(config.painel);
  if (config.painel === 'celular') api.celular().then(mostrarCelular);
});
$('o-bandeja').addEventListener('click', () => { config.bandeja = !config.bandeja; ajustar(); api.bandeja(config.bandeja); });
$('o-inicio').addEventListener('click', async () => { config.inicio = await api.inicio(!config.inicio); ajustar(); });

// ---- opções de som, player e visual
const FREQ = ['32', '64', '125', '250', '500', '1k', '2k', '4k', '8k', '16k'];
const ESTILOS = { Normal: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0], Graves: [6, 5, 4, 2, 0, 0, 0, 0, 0, 0], Vozes: [-2, -2, -1, 1, 3, 4, 3, 2, 0, -1],
  Rock: [4, 3, 2, 0, -1, 0, 1, 3, 4, 4], 'Eletrônica': [5, 4, 1, 0, -2, 1, 1, 2, 4, 5], Rap: [5, 4, 2, 1, -1, 0, 1, 2, 2, 3], Agudos: [0, 0, 0, 0, 0, 1, 2, 4, 5, 6], Noite: [-4, -3, -1, 0, 1, 2, 1, 0, -2, -3] };
const igual = (a, b) => a.every((x, i) => x === b[i]);

$('bandas').append(...FREQ.map((f, i) => {
  const l = document.createElement('label'), o = document.createElement('output'), r = document.createElement('input');
  Object.assign(r, { type: 'range', min: -12, max: 12, step: 1 });
  r.setAttribute('aria-label', `${f} hertz`);
  r.addEventListener('input', () => { const g = [...opcoes.ganhos]; g[i] = Number(r.value); mudar('ganhos', g); if (!opcoes.eq) mudar('eq', true); });
  r.addEventListener('dblclick', () => { r.value = 0; r.dispatchEvent(new Event('input')); });
  l.append(o, r, f);
  return l;
}));
$('estilos').append(...Object.entries(ESTILOS).map(([nome, g]) => {
  const b = document.createElement('button');
  b.textContent = nome;
  b.addEventListener('click', () => { mudar('ganhos', [...g]); mudar('eq', true); });
  return b;
}));

function mudar(k, v) { opcoes[k] = v; mostrarOpcoes(); api.opcao(k, v); }
function mostrarOpcoes() {
  for (const b of document.querySelectorAll('[data-op]')) b.setAttribute('aria-checked', !!opcoes[b.dataset.op]);
  $('eq').classList.toggle('desligado', !opcoes.eq);
  [...$('bandas').children].forEach((l, i) => { l.children[0].value = (opcoes.ganhos[i] > 0 ? '+' : '') + opcoes.ganhos[i]; l.children[1].value = opcoes.ganhos[i]; });
  for (const b of $('estilos').children) b.setAttribute('aria-pressed', !!opcoes.eq && igual(ESTILOS[b.textContent], opcoes.ganhos));
  $('velocidade').value = opcoes.velocidade;
  $('vel-valor').value = opcoes.velocidade.toFixed(2).replace(/0$/, '').replace('.', ',') + 'x';
  $('vel-normal').hidden = opcoes.velocidade === 1;
  $('qualidade').value = opcoes.qualidade;
  $('relogio').hidden = !opcoes.relogio;
}
for (const b of document.querySelectorAll('[data-op]')) b.addEventListener('click', () => mudar(b.dataset.op, !opcoes[b.dataset.op]));
$('velocidade').addEventListener('input', (e) => mudar('velocidade', Number(e.target.value)));
$('vel-normal').addEventListener('click', () => mudar('velocidade', 1));
$('qualidade').addEventListener('change', (e) => mudar('qualidade', e.target.value));
$('janelinha').addEventListener('click', async () => {
  const b = $('janelinha'), ok = await api.janelinha();
  if (ok) return;
  b.textContent = 'Esta música não está com vídeo agora';
  setTimeout(() => { b.textContent = 'Abrir o vídeo numa janelinha'; }, 2500);
});

function mostrarSono(x) {
  $('sono-nao').hidden = !x.resta && !x.fim;
  $('sono-texto').textContent = x.fim ? 'A música para quando esta acabar.' : x.resta ? `A música para em ${x.resta} min.` : '';
}
for (const b of document.querySelectorAll('[data-sono]')) b.addEventListener('click', async () => mostrarSono(await api.sono(b.dataset.sono)));
api.aoMudarSono(mostrarSono);

const hora = () => { $('relogio').textContent = new Date().toLocaleTimeString('pt-BR', { hour: '2-digit', minute: '2-digit' }); };
hora();
setInterval(hora, 5000);

api.aoMudarCores((c) => {
  const s = document.body.style;
  for (const [n, v] of [['--cor1', c?.forte], ['--cor2', c?.clara], ['--tinta', c && '#0a0d1c']]) v ? s.setProperty(n, v) : s.removeProperty(n);
});

// ---- aba Celular
let urlCelular = '';
function mostrarCelular(x) {
  urlCelular = x.url || '';
  $('com-endereco').hidden = !x.url;
  $('erro-celular').hidden = !x.erro;
  $('erro-celular').textContent = x.erro || '';
  $('endereco').textContent = urlCelular.replace('http://', '');
  if (!x.qr) return $('qr').replaceChildren();
  const ns = 'http://www.w3.org/2000/svg', n = x.qr.length, svg = document.createElementNS(ns, 'svg'), p = document.createElementNS(ns, 'path');
  svg.setAttribute('viewBox', `0 0 ${n} ${n}`);
  svg.setAttribute('shape-rendering', 'crispEdges');
  svg.setAttribute('role', 'img');
  svg.setAttribute('aria-label', 'QR code para ' + urlCelular);
  p.setAttribute('fill', '#0a0f24');
  p.setAttribute('d', x.qr.flatMap((l, y) => l.map((c, i) => (c ? `M${i} ${y}h1v1h-1z` : ''))).join(''));
  svg.append(p);
  $('qr').replaceChildren(svg);
}
$('endereco').addEventListener('click', async () => {
  const nome = urlCelular.replace('http://', '');
  try { await navigator.clipboard.writeText(urlCelular); $('endereco').textContent = 'Copiado!'; } catch { return; }
  setTimeout(() => { $('endereco').textContent = nome; }, 1200);
});
api.aoMudarCelular(mostrarCelular);
$('b-tema').addEventListener('click', () => { config.tema = !config.tema; ajustar(); api.tema(config.tema); });
async function fonte(d) { config.fonte = await api.fonte(config.fonte + d); ajustar(); acompanhar(true); }
$('menor').addEventListener('click', () => fonte(-2));
$('maior').addEventListener('click', () => fonte(2));

$('letras').addEventListener('click', () => api.abrirLetras(atual.letrasUrl));
function editar(sim) {
  $('editor').hidden = !sim;
  $('letra').hidden = $('rodape').hidden = sim;
  if (sim) { $('voltar').hidden = true; $('campo').value = atual.salva ? atual.lyrics : ''; $('apagar').hidden = !atual.salva; $('campo').focus(); }
  else if (atual.proxima) mostrar(atual.proxima);
}
async function salvar(texto) {
  const x = { videoId: atual.videoId, title: atual.title, artist: atual.artist, lyrics: texto };
  editar(false);
  await api.salvarLetra(x);
}
$('colar').addEventListener('click', () => editar(true));
$('cancelar').addEventListener('click', () => editar(false));
$('apagar').addEventListener('click', () => salvar(''));
$('editor').addEventListener('submit', (e) => { e.preventDefault(); const t = $('campo').value.trim(); if (t) salvar(t); else $('campo').focus(); });

api.aoMudarLetra(mostrar);
api.aoMudarPosicao((p) => { pos = p; acompanhar(); });
aviso('', 'Abrindo o YouTube Music...');
api.config().then((c) => { config = c; opcoes = c.opcoes; ajustar(); mostrarOpcoes(); mostrarSono(c.sono); });
