// Tira da capa a cor mais forte (mesma ideia do app do Switch) e devolve duas versões que dão leitura em fundo escuro
const { nativeImage } = require('electron');

function corDaCapa(dados) {
  const img = nativeImage.createFromBuffer(dados);
  if (img.isEmpty()) return null;
  const p = img.resize({ width: 48, height: 48, quality: 'good' }).toBitmap();        // BGRA
  const soma = Array.from({ length: 12 }, () => [0, 0, 0, 0]);
  for (let i = 0; i + 3 < p.length; i += 4) {
    const b = p[i], g = p[i + 1], r = p[i + 2], mx = Math.max(r, g, b), d = mx - Math.min(r, g, b);
    if (mx < 45 || d < 28) continue;
    const h = mx === r ? ((g - b) / d + 6) % 6 : mx === g ? (b - r) / d + 2 : (r - g) / d + 4;
    const s = soma[Math.min(11, Math.floor(h * 2))], peso = (d * d) / mx;
    s[0] += r * peso; s[1] += g * peso; s[2] += b * peso; s[3] += peso;
  }
  let melhor = -1, maior = 0;
  soma.forEach((s, k) => {
    const v = s[3] + 0.5 * (soma[(k + 1) % 12][3] + soma[(k + 11) % 12][3]);
    if (s[3] > 0 && v > maior) { maior = v; melhor = k; }
  });
  if (melhor < 0) return null;       // capa em preto e branco: fica a cor do tema
  const base = soma[melhor].slice(0, 3).map((x) => x / soma[melhor][3]);
  const mx = Math.max(...base), viva = base.map((x) => (Math.max(0, mx - (mx - x) * 1.25) * 245) / mx);
  const clarear = (c, alvo) => {
    const luz = 0.3 * c[0] + 0.59 * c[1] + 0.11 * c[2], k = luz < alvo ? (alvo - luz) / (255 - luz) : 0;
    return 'rgb(' + c.map((x) => Math.round(Math.min(255, x + (255 - x) * k))).join(', ') + ')';
  };
  return { forte: clarear(viva, 105), clara: clarear(viva, 170) };
}
module.exports = { corDaCapa };
