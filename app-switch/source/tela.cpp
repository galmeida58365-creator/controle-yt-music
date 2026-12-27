#include "tela.hpp"
#include "rede.hpp"
#include <SDL_ttf.h>
#include <algorithm>
#include <atomic>
#include <cmath>
#include <condition_variable>
#include <deque>
#include <map>
#include <memory>
#include <mutex>
#include <switch.h>
#include <thread>
#include <unordered_map>

#define STB_IMAGE_IMPLEMENTATION
#define STBI_NO_STDIO
#define STBI_ONLY_JPEG
#define STBI_ONLY_PNG
#pragma GCC diagnostic push
#pragma GCC diagnostic ignored "-Wunused-function"
#include "stb_image.h"
#pragma GCC diagnostic pop

namespace tela {
static SDL_Window* jan;
static SDL_Renderer* ren;
static Uint32 quadro = 1;

SDL_Renderer* sdl() { return ren; }

static SDL_Texture* textura(const std::vector<Uint8>& px, int w, int h) {
    SDL_Texture* t = SDL_CreateTexture(ren, SDL_PIXELFORMAT_RGBA32, SDL_TEXTUREACCESS_STATIC, w, h);
    if (!t) return nullptr;
    SDL_UpdateTexture(t, nullptr, px.data(), w * 4);
    SDL_SetTextureBlendMode(t, SDL_BLENDMODE_BLEND);
    return t;
}

static void pintar(SDL_Texture* t, Cor c) {
    SDL_SetTextureColorMod(t, c.r, c.g, c.b);
    SDL_SetTextureAlphaMod(t, c.a);
}

// ---------------------------------------------------------------- formas

void caixa(Ret r, Cor c) {
    if (r.w <= 0 || r.h <= 0) return;
    SDL_SetRenderDrawColor(ren, c.r, c.g, c.b, c.a);
    SDL_FRect f{r.x, r.y, r.w, r.h};
    SDL_RenderFillRectF(ren, &f);
}

static SDL_Texture* circulo(int raio) {
    static std::map<int, SDL_Texture*> feitos;
    auto it = feitos.find(raio);
    if (it != feitos.end()) return it->second;
    int d = raio * 2;
    std::vector<Uint8> px(d * d * 4, 255);
    for (int y = 0; y < d; y++) for (int x = 0; x < d; x++) {
        float dx = x + .5f - raio, dy = y + .5f - raio;
        float a = std::clamp(raio - sqrtf(dx * dx + dy * dy) + .5f, 0.f, 1.f);
        px[(y * d + x) * 4 + 3] = (Uint8)(a * 255);
    }
    return feitos[raio] = textura(px, d, d);
}

void redondo(Ret r, float raio, Cor c) {
    if (r.w <= 0 || r.h <= 0) return;
    r = {roundf(r.x), roundf(r.y), roundf(r.w), roundf(r.h)};
    int R = (int)std::min({raio, floorf(r.w / 2), floorf(r.h / 2)});
    if (R < 1) { caixa(r, c); return; }
    SDL_Texture* t = circulo(R);
    if (!t) { caixa(r, c); return; }
    pintar(t, c);
    float fx[2] = {r.x, r.x + r.w - R}, fy[2] = {r.y, r.y + r.h - R};
    for (int i = 0; i < 2; i++) for (int j = 0; j < 2; j++) {
        SDL_Rect o{i * R, j * R, R, R};
        SDL_FRect d{fx[i], fy[j], (float)R, (float)R};
        SDL_RenderCopyF(ren, t, &o, &d);
    }
    caixa({r.x + R, r.y, r.w - 2 * R, (float)R}, c);
    caixa({r.x, r.y + R, r.w, r.h - 2 * R}, c);
    caixa({r.x + R, r.y + r.h - R, r.w - 2 * R, (float)R}, c);
}

// ---------------------------------------------------------------- ícones
// Cada ícone é feito de traços e triângulos numa grade de 24x24.

struct Forma { int tipo; float v[6]; };   // 0 traço x1,y1,x2,y2,grossura | 1 triângulo | 2 anel cx,cy,raio,grossura,ang1,ang2 | 3 disco

static float distTraco(float x, float y, const float* v) {
    float dx = v[2] - v[0], dy = v[3] - v[1], l = dx * dx + dy * dy;
    float t = l > 0 ? std::clamp(((x - v[0]) * dx + (y - v[1]) * dy) / l, 0.f, 1.f) : 0;
    return hypotf(x - v[0] - t * dx, y - v[1] - t * dy);
}

static bool dentro(const Forma& f, float x, float y) {
    const float* v = f.v;
    if (f.tipo == 0) return distTraco(x, y, v) <= v[4] / 2;
    if (f.tipo == 1) {
        auto s = [&](int a, int b) { return (x - v[b]) * (v[a + 1] - v[b + 1]) - (v[a] - v[b]) * (y - v[b + 1]); };
        float a = s(0, 2), b = s(2, 4), c = s(4, 0);
        return !((a < 0 || b < 0 || c < 0) && (a > 0 || b > 0 || c > 0));
    }
    float d = hypotf(x - v[0], y - v[1]);
    if (f.tipo == 3) return d <= v[2];
    if (fabsf(d - v[2]) > v[3] / 2) return false;
    float ang = atan2f(y - v[1], x - v[0]) * 180 / (float)M_PI;
    float ini = v[4], fim = v[5];
    while (ang < ini) ang += 360;
    return ang <= fim;
}

static std::vector<Forma> desenho(Ic i) {
    const float g = 2;
    switch (i) {
        case Ic::Play:  return {{1, {7, 4, 7, 20, 20, 12}}};
        case Ic::Pause: return {{0, {8, 6, 8, 18, 4}}, {0, {16, 6, 16, 18, 4}}};
        case Ic::Prox:  return {{1, {5, 5, 5, 19, 16, 12}}, {0, {18.5, 6, 18.5, 18, 2.4f}}};
        case Ic::Ant:   return {{1, {19, 5, 19, 19, 8, 12}}, {0, {5.5, 6, 5.5, 18, 2.4f}}};
        case Ic::Aleatorio: return {{0, {4, 20, 20, 4, g}}, {0, {15, 4, 20, 4, g}}, {0, {20, 4, 20, 9, g}}, {0, {4, 4, 9, 9, g}},
                                    {0, {15, 15, 20, 20, g}}, {0, {20, 15, 20, 20, g}}, {0, {15, 20, 20, 20, g}}};
        case Ic::Repetir: return {{0, {7, 6, 20, 6, g}}, {0, {17, 2.5, 20.5, 6, g}}, {0, {17, 9.5, 20.5, 6, g}}, {0, {4, 11, 4, 9, g}},
                                  {2, {7, 9, 3, g, 180, 270}}, {0, {17, 18, 4, 18, g}}, {0, {7, 14.5, 3.5, 18, g}}, {0, {7, 21.5, 3.5, 18, g}},
                                  {0, {20, 13, 20, 15, g}}, {2, {17, 15, 3, g, 0, 90}}};
        case Ic::Som:   return {{1, {3, 12, 11, 5, 11, 19}}, {0, {4, 12, 8, 12, 5}}, {2, {11, 12, 4.5, g, -50, 50}}, {2, {11, 12, 9, g, -50, 50}}};
        case Ic::Mudo:  return {{1, {3, 12, 11, 5, 11, 19}}, {0, {4, 12, 8, 12, 5}}, {0, {15.5, 9, 21, 15, g}}, {0, {21, 9, 15.5, 15, g}}};
        case Ic::Fila:  return {{0, {9, 6, 20, 6, g}}, {0, {9, 12, 20, 12, g}}, {0, {9, 18, 20, 18, g}}, {3, {4.5, 6, 1.5}}, {3, {4.5, 12, 1.5}}, {3, {4.5, 18, 1.5}}};
        case Ic::Listas: return {{0, {6, 3.5, 19, 3.5, g}}, {0, {5, 20.5, 19, 20.5, g}}, {0, {5, 5, 5, 20, g}}, {0, {19, 3.5, 19, 20.5, g}}, {0, {5, 16, 19, 16, g}}};
        case Ic::Buscar: return {{2, {10.5, 10.5, 6.5, g, 0, 360}}, {0, {15.5, 15.5, 20.5, 20.5, 2.4f}}};
        case Ic::Letra: return {{0, {12, 5.5, 12, 11, 6}}, {2, {12, 11, 7, g, 0, 180}}, {0, {12, 18, 12, 21.5, g}}, {0, {8.5, 21.5, 15.5, 21.5, g}}};
        case Ic::Ajustes: return {{0, {4, 7, 20, 7, g}}, {0, {4, 17, 20, 17, g}}, {3, {15, 7, 3}}, {3, {9, 17, 3}}};
        case Ic::Mais:  return {{0, {12, 5, 12, 19, 2.4f}}, {0, {5, 12, 19, 12, 2.4f}}};
        case Ic::Fechar: return {{0, {6, 6, 18, 18, 2.4f}}, {0, {18, 6, 6, 18, 2.4f}}};
        case Ic::Voltar: return {{0, {15, 5, 8, 12, 2.4f}}, {0, {8, 12, 15, 19, 2.4f}}};
        case Ic::Nota:  return {{3, {7, 18, 3}}, {3, {17, 16, 3}}, {0, {9.2f, 18, 9.2f, 6, 1.8f}}, {0, {19.2f, 16, 19.2f, 4, 1.8f}}, {0, {9.2f, 6, 19.2f, 4, 2.6f}}};
        default: return {};
    }
}

void icone(Ic i, float cx, float cy, float tam, Cor c) {
    static std::map<int, SDL_Texture*> feitos;
    int t = std::max(8, (int)roundf(tam)), chave = (int)i * 1000 + t;
    auto it = feitos.find(chave);
    if (it == feitos.end()) {
        auto fs = desenho(i);
        std::vector<Uint8> px(t * t * 4, 255);
        const int A = 5;       // 25 amostras por ponto = borda lisa
        for (int y = 0; y < t; y++) for (int x = 0; x < t; x++) {
            int n = 0;
            for (int s = 0; s < A * A; s++) {
                float gx = (x + (s % A + .5f) / A) * 24 / t, gy = (y + (s / A + .5f) / A) * 24 / t;
                for (auto& f : fs) if (dentro(f, gx, gy)) { n++; break; }
            }
            px[(y * t + x) * 4 + 3] = (Uint8)(n * 255 / (A * A));
        }
        it = feitos.emplace(chave, textura(px, t, t)).first;
    }
    if (!it->second) return;
    pintar(it->second, c);
    SDL_FRect d{roundf(cx - t / 2.f), roundf(cy - t / 2.f), (float)t, (float)t};
    SDL_RenderCopyF(ren, it->second, nullptr, &d);
}

// ---------------------------------------------------------------- texto
// Usa as fontes do próprio console. Se faltar uma letra (chinês, coreano), tenta a fonte seguinte.

static const PlSharedFontType TIPOS[] = {PlSharedFontType_Standard, PlSharedFontType_ChineseSimplified,
                                         PlSharedFontType_ExtChineseSimplified, PlSharedFontType_ChineseTraditional, PlSharedFontType_KO};
static const int NF = 5;
static PlFontData dadosFonte[NF];
static bool temFonte[NF];

static TTF_Font* fonte(int tipo, int tam, bool negrito) {
    static std::map<int, TTF_Font*> abertas;
    if (!temFonte[tipo]) return nullptr;
    int ch = tipo * 1000 + tam * 2 + negrito;
    auto it = abertas.find(ch);
    if (it != abertas.end()) return it->second;
    TTF_Font* f = TTF_OpenFontRW(SDL_RWFromConstMem(dadosFonte[tipo].address, dadosFonte[tipo].size), 1, tam);
    if (f) {
        TTF_SetFontHinting(f, TTF_HINTING_LIGHT);
        if (negrito) TTF_SetFontStyle(f, TTF_STYLE_BOLD);
    }
    return abertas[ch] = f;
}

int alturaLinha(int tam) { TTF_Font* f = fonte(0, tam, false); return f ? TTF_FontHeight(f) : tam; }

static size_t lerLetra(const std::string& t, size_t i, Uint32& c) {
    unsigned char a = t[i];
    int n = a < 0x80 ? 1 : (a >> 5) == 6 ? 2 : (a >> 4) == 14 ? 3 : (a >> 3) == 30 ? 4 : 0;
    if (!n || i + n > t.size()) { c = 0; return 1; }
    c = n == 1 ? a : a & (0xFF >> (n + 1));
    for (int k = 1; k < n; k++) {
        if ((t[i + k] & 0xC0) != 0x80) { c = 0; return 1; }
        c = c << 6 | (t[i + k] & 0x3F);
    }
    return n;
}

struct Trecho { TTF_Font* f; std::string t; };

static std::vector<Trecho> trechos(const std::string& t, int tam, bool neg) {
    std::vector<Trecho> r;
    for (size_t i = 0; i < t.size();) {
        Uint32 c;
        size_t n = lerLetra(t, i, c);
        if (c == '\t') c = ' ';
        if (c >= 0x20 && c != 0x7F) {
            for (int k = 0; k < NF; k++) {
                TTF_Font* f = fonte(k, tam, neg);
                if (!f || !TTF_GlyphIsProvided32(f, c)) continue;
                if (r.empty() || r.back().f != f) r.push_back({f, ""});
                if (n == 1) r.back().t += (char)c; else r.back().t.append(t, i, n);
                break;     // se nenhuma fonte tem (emoji), só pula
            }
        }
        i += n;
    }
    return r;
}

struct TextoPronto { SDL_Texture* t = nullptr; int w = 0, h = 0; Uint32 uso = 0; };
static std::unordered_map<std::string, TextoPronto> textos;
static std::unordered_map<std::string, float> larguras;
static std::unordered_map<std::string, std::string> cortados;

static std::string chaveTxt(const std::string& t, int tam, bool n) { return std::to_string(tam) + (n ? "b" : "n") + t; }

float largura(const std::string& t, int tam, bool neg) {
    std::string ch = chaveTxt(t, tam, neg);
    auto it = larguras.find(ch);
    if (it != larguras.end()) return it->second;
    int total = 0;
    for (auto& p : trechos(t, tam, neg)) { int w = 0; TTF_SizeUTF8(p.f, p.t.c_str(), &w, nullptr); total += w; }
    if (larguras.size() > 6000) larguras.clear();
    return larguras[ch] = (float)total;
}

static TextoPronto* pronto(const std::string& t, int tam, bool neg) {
    if (t.empty()) return nullptr;
    std::string ch = chaveTxt(t, tam, neg);
    auto it = textos.find(ch);
    if (it == textos.end()) {
        TextoPronto p;
        std::vector<SDL_Surface*> partes;
        std::vector<int> sobe;
        int asc = 0, baixo = 0;
        for (auto& tr : trechos(t, tam, neg)) {
            SDL_Surface* s = TTF_RenderUTF8_Blended(tr.f, tr.t.c_str(), {255, 255, 255, 255});
            if (!s) continue;
            partes.push_back(s);
            sobe.push_back(TTF_FontAscent(tr.f));
            asc = std::max(asc, sobe.back());
            baixo = std::max(baixo, s->h - sobe.back());
            p.w += s->w;
        }
        p.h = asc + baixo;
        p.w = std::min(p.w, 4096);
        if (p.w && p.h) {
            SDL_Surface* tudo = SDL_CreateRGBSurfaceWithFormat(0, p.w, p.h, 32, SDL_PIXELFORMAT_RGBA32);
            if (tudo) {
                // fundo branco transparente: a borda das letras não escurece
                SDL_FillRect(tudo, nullptr, SDL_MapRGBA(tudo->format, 255, 255, 255, 0));
                int x = 0;
                for (size_t k = 0; k < partes.size(); k++) {
                    SDL_SetSurfaceBlendMode(partes[k], SDL_BLENDMODE_NONE);
                    SDL_Rect d{x, asc - sobe[k], partes[k]->w, partes[k]->h};
                    SDL_BlitSurface(partes[k], nullptr, tudo, &d);
                    x += partes[k]->w;
                }
                p.t = SDL_CreateTextureFromSurface(ren, tudo);
                SDL_FreeSurface(tudo);
                if (p.t) SDL_SetTextureBlendMode(p.t, SDL_BLENDMODE_BLEND);
            }
        }
        for (auto s : partes) SDL_FreeSurface(s);
        it = textos.emplace(ch, p).first;
    }
    it->second.uso = quadro;
    return it->second.t ? &it->second : nullptr;
}

static const std::string& cortar(const std::string& t, int tam, bool neg, float maxW) {
    std::string ch = std::to_string((int)maxW) + "|" + chaveTxt(t, tam, neg);
    auto it = cortados.find(ch);
    if (it != cortados.end()) return it->second;
    if (cortados.size() > 3000) cortados.clear();
    std::vector<size_t> pos;
    for (size_t i = 0; i < t.size();) { Uint32 c; pos.push_back(i); i += lerLetra(t, i, c); }
    size_t a = 0, b = pos.size();
    while (a < b) {       // acha o maior pedaço que cabe com as reticências
        size_t m = (a + b + 1) / 2;
        std::string s = t.substr(0, m < pos.size() ? pos[m] : t.size()) + "…";
        float w = 0;
        for (auto& p : trechos(s, tam, neg)) { int k = 0; TTF_SizeUTF8(p.f, p.t.c_str(), &k, nullptr); w += k; }
        if (w <= maxW) a = m; else b = m - 1;
    }
    std::string s = t.substr(0, a < pos.size() ? pos[a] : t.size());
    while (!s.empty() && s.back() == ' ') s.pop_back();
    return cortados[ch] = s + "…";
}

void texto(const std::string& t, float x, float y, int tam, Cor c, bool neg, float maxW, int al) {
    const std::string* s = &t;
    if (maxW > 0 && largura(t, tam, neg) > maxW) s = &cortar(t, tam, neg, maxW);
    TextoPronto* p = pronto(*s, tam, neg);
    if (!p) return;
    if (al == 1) x -= p->w / 2.f;
    if (al == 2) x -= p->w;
    pintar(p->t, c);
    SDL_FRect d{roundf(x), roundf(y), (float)p->w, (float)p->h};
    SDL_RenderCopyF(ren, p->t, nullptr, &d);
}

void letreiro(const std::string& t, float x, float y, int tam, Cor c, bool neg, float maxW) {
    static std::string atual;
    static Uint32 desde = 0;
    float w = largura(t, tam, neg);
    if (w <= maxW) { texto(t, x, y, tam, c, neg); return; }
    if (atual != t) { atual = t; desde = SDL_GetTicks(); }
    TextoPronto* p = pronto(t, tam, neg);
    if (!p) return;
    const float espaco = 80, vel = 55;
    float volta = (w + espaco) / vel, parado = 2.5f;
    float s = fmodf((SDL_GetTicks() - desde) / 1000.f, volta + parado);
    float off = s < parado ? 0 : (s - parado) * vel;
    Ret r{x, y - 4, maxW, (float)p->h + 8};
    recorte(&r);
    pintar(p->t, c);
    for (int k = 0; k < 2; k++) {
        SDL_FRect d{roundf(x - off + k * (w + espaco)), roundf(y), (float)p->w, (float)p->h};
        SDL_RenderCopyF(ren, p->t, nullptr, &d);
    }
    recorte(nullptr);
}

std::vector<std::string> quebrar(const std::string& t, int tam, float maxW) {
    std::vector<std::string> r;
    size_t i = 0;
    while (i <= t.size()) {
        size_t f = t.find('\n', i);
        if (f == std::string::npos) f = t.size();
        std::string linha = t.substr(i, f - i), atual;
        size_t p = 0;
        while (p < linha.size()) {
            size_t q = linha.find(' ', p);
            if (q == std::string::npos) q = linha.size();
            std::string pal = linha.substr(p, q - p), junto = atual.empty() ? pal : atual + " " + pal;
            if (largura(junto, tam) <= maxW) atual = junto;
            else {
                if (!atual.empty()) r.push_back(atual);
                atual.clear();
                // palavra maior que a linha (japonês não tem espaço): corta por letra
                for (size_t k = 0; k < pal.size();) {
                    Uint32 c; size_t n = lerLetra(pal, k, c);
                    std::string mais = atual + pal.substr(k, n);
                    if (!atual.empty() && largura(mais, tam) > maxW) { r.push_back(atual); atual.clear(); continue; }
                    atual = mais; k += n;
                }
            }
            p = q + 1;
        }
        r.push_back(atual);
        i = f + 1;
    }
    return r;
}

void recorte(const Ret* r) {
    if (!r) { SDL_RenderSetClipRect(ren, nullptr); return; }
    SDL_Rect q{(int)r->x, (int)r->y, (int)r->w, (int)r->h};
    SDL_RenderSetClipRect(ren, &q);
}

// ---------------------------------------------------------------- capas

struct Pedido {
    std::string url;
    int tam = 0, raio = 0;          // tam 0 = fundo borrado
    std::atomic<Uint32> uso{0};
    // preenchido pela thread; lido só depois de "chegou"
    std::vector<Uint8> px;
    int w = 0, h = 0;
    Cor cor{255, 59, 59};
    std::atomic<int> chegou{0};     // 0 esperando, 1 pronto, -1 falhou, -2 desistiu (saiu da tela)
    SDL_Texture* tex = nullptr;
    Uint32 falhouEm = 0, mostrouEm = 0;
};
using PPedido = std::shared_ptr<Pedido>;

static std::map<std::string, PPedido> capas;
static std::deque<PPedido> filaCapas;
static std::mutex travaCapas;
static std::condition_variable avisoCapas;
static std::vector<std::thread> threadsCapas;
static std::atomic<Uint32> quadroAtual{1};

// Reduz fazendo a média (fica nítido e sem serrilhado) já cortando no centro
static void reduzir(const Uint8* o, int ow, int oh, std::vector<Uint8>& d, int dw, int dh) {
    float esc = std::min((float)ow / dw, (float)oh / dh);
    float ox = (ow - dw * esc) / 2, oy = (oh - dh * esc) / 2;
    d.assign(dw * dh * 4, 255);
    for (int y = 0; y < dh; y++) for (int x = 0; x < dw; x++) {
        int x0 = std::clamp((int)(ox + x * esc), 0, ow - 1), x1 = std::clamp((int)ceilf(ox + (x + 1) * esc), x0 + 1, ow);
        int y0 = std::clamp((int)(oy + y * esc), 0, oh - 1), y1 = std::clamp((int)ceilf(oy + (y + 1) * esc), y0 + 1, oh);
        unsigned s[3] = {0, 0, 0}, n = (x1 - x0) * (y1 - y0);
        for (int b = y0; b < y1; b++) for (int a = x0; a < x1; a++) for (int c = 0; c < 3; c++) s[c] += o[(b * ow + a) * 4 + c];
        for (int c = 0; c < 3; c++) d[(y * dw + x) * 4 + c] = (Uint8)(s[c] / n);
    }
}

static void borrar(std::vector<Uint8>& p, int w, int h, int R) {
    std::vector<Uint8> t(p.size());
    for (int eixo = 0; eixo < 2; eixo++) {
        for (int y = 0; y < h; y++) for (int x = 0; x < w; x++) for (int c = 0; c < 4; c++) {
            int s = 0;
            for (int k = -R; k <= R; k++) {
                int a = eixo ? x : std::clamp(x + k, 0, w - 1), b = eixo ? std::clamp(y + k, 0, h - 1) : y;
                s += p[(b * w + a) * 4 + c];
            }
            t[(y * w + x) * 4 + c] = (Uint8)(s / (2 * R + 1));
        }
        p.swap(t);
    }
}

// Cor de destaque: separa a capa em 12 tons, escolhe o mais forte e tira a média só dele
// (misturar todos os tons deixa a cor cinza)
static Cor corViva(const std::vector<Uint8>& p) {
    float soma[12][4] = {};
    for (size_t i = 0; i + 3 < p.size(); i += 4) {
        float r = p[i], g = p[i + 1], b = p[i + 2];
        float mx = std::max({r, g, b}), mn = std::min({r, g, b}), d = mx - mn;
        if (mx < 45 || d < 28) continue;
        float h = mx == r ? fmodf((g - b) / d + 6, 6) : mx == g ? (b - r) / d + 2 : (r - g) / d + 4;
        int k = std::clamp((int)(h * 2), 0, 11);
        float peso = d * (d / mx);
        soma[k][0] += r * peso; soma[k][1] += g * peso; soma[k][2] += b * peso; soma[k][3] += peso;
    }
    int melhor = 0;
    float maior = 0;
    for (int k = 0; k < 12; k++) {
        float v = soma[k][3] + .5f * (soma[(k + 1) % 12][3] + soma[(k + 11) % 12][3]);
        if (v > maior && soma[k][3] > 0) { maior = v; melhor = k; }
    }
    if (maior <= 0) return {120, 150, 255};
    float c[3];
    for (int i = 0; i < 3; i++) c[i] = soma[melhor][i] / soma[melhor][3];
    // mais viva e mais clara, pra dar pra ler em cima do fundo escuro
    float mx = std::max({c[0], c[1], c[2]});
    for (float& v : c) v = std::max(0.f, mx - (mx - v) * 1.25f) * 245 / mx;
    float luz = .3f * c[0] + .59f * c[1] + .11f * c[2];
    if (luz < 145) { float k = (145 - luz) / (255 - luz); for (float& v : c) v += (255 - v) * k; }
    return {(Uint8)std::min(c[0], 255.f), (Uint8)std::min(c[1], 255.f), (Uint8)std::min(c[2], 255.f)};
}

static void trabalharCapas() {
    while (!rede::saindo) {
        PPedido p;
        {
            std::unique_lock<std::mutex> l(travaCapas);
            avisoCapas.wait_for(l, std::chrono::milliseconds(200), [] { return !filaCapas.empty() || rede::saindo; });
            if (filaCapas.empty()) continue;
            p = filaCapas.back();        // a última pedida é a que está na tela agora
            filaCapas.pop_back();
        }
        if (quadroAtual - p->uso > 40) { p->chegou = -2; continue; }
        int lado = p->tam ? p->tam : 160;
        Resposta r = rede::get("/api/capa?t=" + std::to_string(lado) + "&u=" + rede::codificar(p->url), 10000);
        int w = 0, h = 0, n = 0;
        Uint8* img = r.ok() ? stbi_load_from_memory((const Uint8*)r.corpo.data(), (int)r.corpo.size(), &w, &h, &n, 4) : nullptr;
        if (!img) { p->chegou = -1; continue; }
        if (p->tam) {
            p->w = p->h = p->tam;
            reduzir(img, w, h, p->px, p->w, p->h);
            int R = p->raio, T = p->tam;
            for (int y = 0; y < T; y++) for (int x = 0; x < T; x++) {
                float cx = x < R ? R : x >= T - R ? T - R : x + .5f, cy = y < R ? R : y >= T - R ? T - R : y + .5f;
                float a = std::clamp(R - hypotf(x + .5f - cx, y + .5f - cy) + .5f, 0.f, 1.f);
                if (R > 0) p->px[(y * T + x) * 4 + 3] = (Uint8)(a * 255);
            }
        } else {
            p->w = 96; p->h = 54;
            std::vector<Uint8> peq;
            reduzir(img, w, h, peq, 48, 48);
            p->cor = corViva(peq);
            reduzir(img, w, h, p->px, p->w, p->h);
            for (int k = 0; k < 3; k++) borrar(p->px, p->w, p->h, 7);
        }
        stbi_image_free(img);
        p->chegou = 1;
    }
}

static PPedido pedirCapa(const std::string& url, int tam, int raio) {
    std::string ch = std::to_string(tam) + "/" + std::to_string(raio) + "/" + url;
    PPedido& p = capas[ch];
    bool pedir = false;
    if (!p) pedir = true;
    else if (p->chegou == -2) pedir = true;
    else if (p->chegou == -1) {
        if (!p->falhouEm) p->falhouEm = SDL_GetTicks();
        else if (SDL_GetTicks() - p->falhouEm > 8000) pedir = true;   // tenta de novo depois
    }
    if (pedir) {
        p = std::make_shared<Pedido>();
        p->url = url; p->tam = tam; p->raio = raio; p->uso = quadro;
        { std::lock_guard<std::mutex> l(travaCapas); filaCapas.push_back(p); }
        avisoCapas.notify_one();
    }
    p->uso = quadro;
    if (p->chegou == 1 && !p->tex) {
        p->tex = textura(p->px, p->w, p->h);
        std::vector<Uint8>().swap(p->px);
        p->mostrouEm = SDL_GetTicks();
        if (!p->tex) p->chegou = -1;
    }
    return p;
}

bool capa(const std::string& url, Ret r, float raio, Cor vazio) {
    PPedido p = url.empty() ? nullptr : pedirCapa(url, (int)r.w, (int)raio);
    float surge = p && p->tex ? std::min(1.f, (SDL_GetTicks() - p->mostrouEm) / 220.f) : 0;
    if (surge < 1) {
        redondo(r, raio, vazio);
        icone(Ic::Nota, r.x + r.w / 2, r.y + r.h / 2, r.w * .42f, {255, 255, 255, 50});
    }
    if (surge <= 0) return false;
    pintar(p->tex, {255, 255, 255, (Uint8)(surge * 255)});
    SDL_FRect d{roundf(r.x), roundf(r.y), r.w, r.h};
    SDL_RenderCopyF(ren, p->tex, nullptr, &d);
    return true;
}

static float corAtual[3] = {120, 150, 255};
Cor destaque() { return {(Uint8)corAtual[0], (Uint8)corAtual[1], (Uint8)corAtual[2]}; }

void fundo(const std::string& url) {
    static PPedido novo, velho;
    static Uint32 trocou = 0;
    if (!url.empty()) {
        PPedido p = pedirCapa(url, 0, 0);
        if (p->tex && p != novo) { velho = novo; novo = p; trocou = SDL_GetTicks(); }
    }
    if (novo) novo->uso = quadro;
    if (velho) velho->uso = quadro;
    float k = std::min(1.f, (SDL_GetTicks() - trocou) / 700.f);
    SDL_FRect d{0, 0, (float)W, (float)H};
    if (velho && velho->tex && k < 1) { pintar(velho->tex, {255, 255, 255}); SDL_RenderCopyF(ren, velho->tex, nullptr, &d); }
    if (novo && novo->tex) {
        pintar(novo->tex, {255, 255, 255, (Uint8)(k * 255)});
        SDL_RenderCopyF(ren, novo->tex, nullptr, &d);
        float alvo[3] = {(float)novo->cor.r, (float)novo->cor.g, (float)novo->cor.b};
        for (int i = 0; i < 3; i++) corAtual[i] += (alvo[i] - corAtual[i]) * .08f;
    }
    if (k >= 1) velho = nullptr;
    caixa({0, 0, (float)W, (float)H}, {9, 9, 14, 196});
}

// ---------------------------------------------------------------- começo e fim

bool iniciar() {
    if (SDL_Init(SDL_INIT_VIDEO) < 0) return false;
    if (TTF_Init() < 0) return false;
    if (R_FAILED(plInitialize(PlServiceType_User))) return false;
    for (int i = 0; i < NF; i++) temFonte[i] = R_SUCCEEDED(plGetSharedFontByType(&dadosFonte[i], TIPOS[i]));
    if (!temFonte[0]) return false;
    SDL_SetHint(SDL_HINT_RENDER_SCALE_QUALITY, "1");
    jan = SDL_CreateWindow("Controle YT Music", 0, 0, W, H, SDL_WINDOW_SHOWN);
    if (!jan) return false;
    ren = SDL_CreateRenderer(jan, -1, SDL_RENDERER_ACCELERATED | SDL_RENDERER_PRESENTVSYNC);
    if (!ren) return false;
    SDL_RenderSetLogicalSize(ren, W, H);
    SDL_SetRenderDrawBlendMode(ren, SDL_BLENDMODE_BLEND);
    for (int i = 0; i < 2; i++) threadsCapas.emplace_back(trabalharCapas);
    return true;
}

void comecar() {
    SDL_SetRenderDrawColor(ren, 12, 12, 18, 255);
    SDL_RenderClear(ren);
}

void mostrar() {
    SDL_RenderPresent(ren);
    quadro++;
    quadroAtual = quadro;
    if (quadro % 120) return;
    // limpeza: solta o que não aparece há uns segundos
    for (auto it = textos.begin(); it != textos.end();)
        if (quadro - it->second.uso > 300) { if (it->second.t) SDL_DestroyTexture(it->second.t); it = textos.erase(it); } else ++it;
    if (capas.size() > 90) {
        for (auto it = capas.begin(); it != capas.end();)
            if (quadro - it->second->uso > 300 && it->second->chegou) {
                if (it->second->tex) SDL_DestroyTexture(it->second->tex);
                it = capas.erase(it);
            } else ++it;
    }
}

bool salvarFoto(const char* caminho) {
    SDL_Surface* s = SDL_CreateRGBSurfaceWithFormat(0, W, H, 32, SDL_PIXELFORMAT_ARGB8888);
    if (!s) return false;
    bool ok = SDL_RenderReadPixels(ren, nullptr, SDL_PIXELFORMAT_ARGB8888, s->pixels, s->pitch) == 0 && SDL_SaveBMP(s, caminho) == 0;
    SDL_FreeSurface(s);
    return ok;
}

void fechar() {
    avisoCapas.notify_all();
    for (auto& t : threadsCapas) t.join();
    threadsCapas.clear();
    if (ren) SDL_DestroyRenderer(ren);
    if (jan) SDL_DestroyWindow(jan);
    TTF_Quit();
    SDL_Quit();
    plExit();
}
}
