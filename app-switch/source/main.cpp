// Controle YT Music para Nintendo Switch.
// É um controle remoto: a música toca no PC e este app conversa com o servidor.py pelo Wi-Fi.
#include "json.hpp"
#include "rede.hpp"
#include "tela.hpp"
#include <algorithm>
#include <cmath>
#include <condition_variable>
#include <cstdio>
#include <deque>
#include <mutex>
#include <switch.h>
#include <sys/stat.h>
#include <thread>

using std::string;
using std::vector;
using Acao = std::function<void()>;

static const char* PASTA = "sdmc:/switch/controle-yt-music";
static const char* ARQ_CONFIG = "sdmc:/switch/controle-yt-music/config.txt";
static const int PORTA_PADRAO = 5000;

static const Cor BRANCO{255, 255, 255}, FRACO{176, 178, 192}, APAGADO{122, 124, 140};
static const Cor VIDRO{255, 255, 255, 20}, VIDRO2{255, 255, 255, 38};

static Cor alfa(Cor c, int a) { c.a = (Uint8)a; return c; }
static Uint32 agora() { return SDL_GetTicks(); }

// ================================================================ segundo plano
// As threads só buscam dados. Quem mexe no estado do app é sempre a tela, por esta fila.

static std::mutex travaTela;
static vector<Acao> paraTela;
static void naTela(Acao f) { std::lock_guard<std::mutex> l(travaTela); paraTela.push_back(std::move(f)); }

class Fila {
    std::deque<Acao> q;
    std::mutex m;
    std::condition_variable cv;
    std::thread t;
public:
    void iniciar() {
        t = std::thread([this] {
            while (!rede::saindo) {
                Acao f;
                {
                    std::unique_lock<std::mutex> l(m);
                    cv.wait_for(l, std::chrono::milliseconds(200), [this] { return !q.empty() || rede::saindo; });
                    if (q.empty()) continue;
                    f = std::move(q.front());
                    q.pop_front();
                }
                f();
            }
        });
    }
    void por(Acao f) { { std::lock_guard<std::mutex> l(m); q.push_back(std::move(f)); } cv.notify_one(); }
    void fechar() { cv.notify_all(); if (t.joinable()) t.join(); }
};
static Fila comandos, dados, letras;

// ================================================================ estado

enum Aba { A_PLAYER, A_FILA, A_LISTAS, A_BUSCAR, A_LETRA, A_AJUSTES, N_ABAS };
static const char* NOME_ABA[] = {"Player", "Fila", "Listas", "Buscar", "Letra", "Ajustes"};
static const Ic ICONE_ABA[] = {Ic::Nota, Ic::Fila, Ic::Listas, Ic::Buscar, Ic::Letra, Ic::Ajustes};
static int aba = A_PLAYER;
static bool sair = false;

struct Musica { string titulo, artista, capa, id; double dur = 0, pos = 0; bool pausada = true; Uint32 em = 0; };
static Musica mus;
static int volume = 50, volServidor = -1;
static bool mudo = false, aleatorio = false;
static string repetir = "NONE";
static Uint32 ignorarPausaAte = 0, ignorarPosAte = 0, ignorarVolAte = 0, ignorarModoAte = 0;

static string ip;
static int porta = PORTA_PADRAO;
static bool telaLigada = true;
static int falhas = 0;
static bool conectado = false, procurando = false, jaProcurei = false;
static bool jaConectou = false;
// No começo desiste logo (o IP do PC pode ter mudado); depois tolera uma falha de Wi-Fi
static int limiteFalhas() { return jaConectou ? 4 : 1; }
static std::atomic<int> progressoBusca{0};
static std::atomic<bool> temServidor{false};
static std::atomic<Uint32> lerEm{0};

static bool passou(Uint32 t) { return (Sint32)(agora() - t) >= 0; }

static double posAgora() {
    double p = mus.pos + (mus.pausada ? 0 : (agora() - mus.em) / 1000.0);
    return std::clamp(p, 0.0, std::max(0.0, mus.dur));
}

struct Aviso { string t; bool erro = false; Uint32 ate = 0; };
static Aviso aviso;
static void avisar(const string& t, bool erro = false) { aviso = {t, erro, agora() + 2600}; }

struct Rolagem { float y = 0, alvo = 0, vel = 0, max = 0; bool indo = false; };
struct Faixa { string titulo, sub, capa, id; int indice = -1; bool atual = false; };
enum Estado { E_NADA, E_CARREGANDO, E_OK, E_ERRO };
struct Lista {
    vector<Faixa> itens;
    Rolagem rol;
    int sel = 0;
    Estado estado = E_NADA;
    string erro;
    void zerar() { itens.clear(); rol = Rolagem(); sel = 0; estado = E_NADA; erro.clear(); }
};
static Lista fila, listas, faixas, busca, opcoes;
static bool dentroDaLista = false;
static string nomeLista, idLista, termo;
static bool campoBusca = true;      // na aba Buscar: o campo de texto está selecionado
static int pedidoFaixas = 0, pedidoBusca = 0, pedidoLetra = 0;
static std::atomic<int> pedidoLetraAtual{0};     // cópia que a outra thread pode ler

static struct { string id, titulo, fonte; vector<string> linhas; Estado estado = E_NADA; Rolagem rol; } letra;

// ================================================================ configuração

static void salvarConfig() {
    mkdir("sdmc:/switch", 0777);
    mkdir(PASTA, 0777);
    if (FILE* f = fopen(ARQ_CONFIG, "w")) {
        fprintf(f, "ip=%s\nporta=%d\ntela_ligada=%d\n", ip.c_str(), porta, telaLigada ? 1 : 0);
        fclose(f);
    }
}

static void lerConfig() {
    FILE* f = fopen(ARQ_CONFIG, "r");
    if (!f) return;
    char l[200];
    while (fgets(l, sizeof l, f)) {
        string s = l;
        while (!s.empty() && (unsigned char)s.back() <= ' ') s.pop_back();
        size_t p = s.find('=');
        if (p == string::npos) continue;
        string n = s.substr(0, p), v = s.substr(p + 1);
        if (n == "ip") ip = v;
        else if (n == "porta" && atoi(v.c_str()) > 0) porta = atoi(v.c_str());
        else if (n == "tela_ligada") telaLigada = v == "1";
    }
    fclose(f);
}

static void aplicarTelaLigada() { appletSetMediaPlaybackState(telaLigada); }

// Aceita "192.168.0.10" ou "192.168.0.10:5000"
static bool lerEndereco(const string& t, string& nip, int& np) {
    int a, b, c, d, p = PORTA_PADRAO;
    char resto;
    int n = sscanf(t.c_str(), "%d.%d.%d.%d:%d%c", &a, &b, &c, &d, &p, &resto);
    if (n != 5) {
        p = PORTA_PADRAO;
        if (sscanf(t.c_str(), "%d.%d.%d.%d%c", &a, &b, &c, &d, &resto) != 4) return false;
    }
    for (int v : {a, b, c, d}) if (v < 0 || v > 255) return false;
    if (p < 1 || p > 65535) return false;
    nip = std::to_string(a) + "." + std::to_string(b) + "." + std::to_string(c) + "." + std::to_string(d);
    np = p;
    return true;
}

// ================================================================ conversa com o servidor

static void lerLogo(int ms) { lerEm = agora() + ms; }

static void comando(const string& nome, const string& json = "null", const char* erro = "O PC não respondeu ao comando.") {
    string e = erro;
    comandos.por([=] {
        Resposta r = rede::post("/api/command", "{\"endpoint\":" + Json::aspas(nome) + ",\"data\":" + json + "}", 6000);
        if (!r.ok()) naTela([=] { avisar(e, true); });
        lerLogo(350);
    });
}

static void usarServidor(const string& novo, int p) {
    ip = novo; porta = p;
    rede::definirServidor(ip, porta);
    temServidor = !ip.empty();
    falhas = 0;
    salvarConfig();
    lerLogo(0);
}

static void procurarPC() {
    if (procurando) return;
    procurando = true;
    jaProcurei = true;
    progressoBusca = 0;
    string ultimo = ip;
    int p = porta;
    dados.por([=] {
        string achado = rede::procurar(p, ultimo, progressoBusca);
        naTela([=] {
            procurando = false;
            if (achado.empty()) { if (!conectado) avisar("Não achei o PC na rede.", true); return; }
            if (achado != ip || !conectado) avisar("PC encontrado: " + achado);
            usarServidor(achado, p);
        });
    });
}

static void carregarFila();
static void carregarLetra();

static void lerEstado() {
    Resposta r = rede::get("/api/state", 5000);
    bool certo = false;
    Json j = r.ok() ? Json::ler(r.corpo, &certo) : Json();
    naTela([=] {
        if (!certo) {
            if (++falhas >= limiteFalhas()) {
                conectado = false;
                if (!jaProcurei) procurarPC();      // o IP do PC pode ter mudado
            }
            return;
        }
        falhas = 0;
        conectado = jaConectou = true;
        jaProcurei = false;
        string id = j["videoId"].texto();
        bool trocou = id != mus.id;
        mus.titulo = j["title"].texto();
        mus.artista = j["artist"].texto();
        mus.capa = j["imageSrc"].texto();
        mus.id = id;
        mus.dur = j["songDuration"].num();
        if (trocou || passou(ignorarPosAte)) { mus.pos = j["elapsedSeconds"].num(); mus.em = agora(); }
        if (passou(ignorarPausaAte) && !j["isPaused"].nulo()) {
            bool p = j["isPaused"].sim();
            if (p != mus.pausada) { mus.pos = posAgora(); mus.em = agora(); mus.pausada = p; }
        }
        if (trocou && aba == A_FILA) carregarFila();
    });
}

static void lerModos() {
    Json v = Json::ler(rede::get("/api/volume", 4000).corpo);
    Json p = Json::ler(rede::get("/api/repeat", 4000).corpo);
    Json s = Json::ler(rede::get("/api/shuffle", 4000).corpo);
    naTela([=] {
        if (!v["volume"].nulo() && passou(ignorarVolAte)) {
            // O YouTube Music às vezes informa um volume velho. Só vale quando o número dele muda.
            int novo = (int)v["volume"].num();
            if (novo != volServidor) { volServidor = novo; volume = std::clamp(novo, 0, 100); }
            mudo = v["isMuted"].sim();
        }
        if (passou(ignorarModoAte)) {
            repetir = p["mode"].texto("NONE");
            if (!s["state"].nulo()) aleatorio = s["state"].sim();
        }
    });
}

static std::thread leitor;
static void iniciarLeitor() {
    leitor = std::thread([] {
        int volta = 0;
        while (!rede::saindo) {
            if (temServidor) {
                lerEm = agora() + 1000;
                lerEstado();
                if (volta++ % 3 == 0) lerModos();
            }
            while (!rede::saindo && (!temServidor || !passou(lerEm))) svcSleepThread(30000000ULL);
        }
    });
}

// ---- ações

static void alternarPlay() {
    if (mus.titulo.empty()) return;
    mus.pos = posAgora(); mus.em = agora();
    mus.pausada = !mus.pausada;
    ignorarPausaAte = agora() + 1500;
    ignorarPosAte = agora() + 900;
    comando("toggle-play");
}
static void proxima() { comando("next"); avisar("Próxima música"); }
static void anterior() { comando("previous"); avisar("Música anterior"); }

static void alternarAleatorio() {
    aleatorio = !aleatorio;
    ignorarModoAte = agora() + 2000;
    comando("shuffle");
    avisar(aleatorio ? "Aleatório ligado" : "Aleatório desligado");
}
static void alternarRepetir() {
    repetir = repetir == "NONE" || repetir.empty() ? "ALL" : repetir == "ALL" ? "ONE" : "NONE";
    ignorarModoAte = agora() + 2000;
    comando("switch-repeat", "{\"iteration\":1}");
    avisar(repetir == "ALL" ? "Repetindo a fila" : repetir == "ONE" ? "Repetindo esta música" : "Repetir desligado");
}
static void alternarMudo() {
    mudo = !mudo;
    ignorarVolAte = agora() + 2500;
    comando("toggle-mute");
}

// Volume: se o dedo anda rápido, manda só o valor mais novo
static std::atomic<int> volPendente{-1};
static std::atomic<bool> volNaFila{false};
static void mudarVolume(int v) {
    v = std::clamp(v, 0, 100);
    ignorarVolAte = agora() + 3500;
    if (v == volume) return;
    volume = v;
    volPendente = v;
    if (volNaFila.exchange(true)) return;
    comandos.por([] {
        volNaFila = false;
        int x = volPendente.exchange(-1);
        if (x < 0) return;
        Resposta r = rede::post("/api/command", "{\"endpoint\":\"volume\",\"data\":{\"volume\":" + std::to_string(x) + "}}", 5000);
        if (!r.ok()) naTela([] { avisar("Não consegui mudar o volume.", true); });
    });
}

static bool pularPendente = false;
static Uint32 pularEm = 0;
static void irPara(double s, bool ja) {
    if (mus.dur <= 0) return;
    mus.pos = std::clamp(s, 0.0, std::max(0.0, mus.dur - 1));
    mus.em = agora();
    ignorarPosAte = agora() + 2500;
    pularPendente = true;
    pularEm = agora() + (ja ? 0 : 350);     // nos botões, espera parar de apertar
}
static void mandarPulo() {
    if (!pularPendente || !passou(pularEm)) return;
    pularPendente = false;
    comando("seek-to", "{\"seconds\":" + std::to_string((int)posAgora()) + "}");
}

static void tocarFaixa(const Faixa& f) {
    if (f.id.empty()) return;
    avisar("Tocando: " + f.titulo);
    string id = f.id;
    comandos.por([=] {
        Resposta r = rede::post("/api/play", "{\"videoId\":" + Json::aspas(id) + "}", 20000);
        if (!r.ok()) naTela([] { avisar("Não consegui tocar essa música.", true); });
        lerLogo(300);
    });
}
static void porNaFila(const Faixa& f) {
    if (f.id.empty()) return;
    string id = f.id;
    comandos.por([=] {
        bool ok = rede::post("/api/add-queue", "{\"videoId\":" + Json::aspas(id) + "}", 10000).ok();
        naTela([=] { avisar(ok ? "Adicionada no fim da fila" : "Não consegui adicionar na fila.", !ok); });
    });
}
static void filaAcao(const char* rota, int indice, const char* erro) {
    if (indice < 0) return;
    string r = rota, e = erro;
    comandos.por([=] {
        bool ok = rede::post(r, "{\"index\":" + std::to_string(indice) + "}", 8000).ok();
        if (!ok) naTela([=] { avisar(e, true); });
        svcSleepThread(350000000ULL);       // dá tempo do YouTube Music mexer na fila
        lerLogo(0);
        naTela([] { carregarFila(); });
    });
}

// ---- listas

static Faixa lerFaixa(const Json& j) {
    Faixa f;
    f.titulo = j["title"].texto("Sem título");
    f.sub = j["artist"].texto();
    string d = j["duration"].texto();
    if (!d.empty()) f.sub += (f.sub.empty() ? "" : "  •  ") + d;
    f.capa = j["thumbnail"].texto();
    f.id = j["videoId"].texto();
    f.indice = (int)j["index"].num(-1);
    f.atual = j["selected"].sim();
    return f;
}

static void carregarFila() {
    if (fila.estado == E_CARREGANDO) return;
    bool primeira = fila.itens.empty();
    fila.estado = E_CARREGANDO;
    dados.por([=] {
        Resposta r = rede::get("/api/queue", 10000);
        bool certo = false;
        Json j = r.ok() ? Json::ler(r.corpo, &certo) : Json();
        vector<Faixa> v;
        for (auto& x : j.itens) v.push_back(lerFaixa(x));
        naTela([=] {
            fila.estado = certo ? E_OK : E_ERRO;
            if (!certo) return;
            fila.itens = v;
            if (primeira) {       // abre já na música que está tocando
                for (size_t i = 0; i < v.size(); i++) if (v[i].atual) fila.sel = (int)i;
                fila.rol.y = fila.rol.alvo = std::max(0.f, (fila.sel - 1) * 82.f);
            }
            fila.sel = std::clamp(fila.sel, 0, std::max(0, (int)v.size() - 1));
        });
    });
}

static void carregarListas() {
    if (listas.estado == E_CARREGANDO) return;
    listas.estado = E_CARREGANDO;
    dados.por([] {
        Resposta r = rede::get("/api/playlists", 20000);
        Json j = Json::ler(r.corpo);
        naTela([=] {
            listas.itens.clear();
            for (auto& x : j["playlists"].itens) {
                Faixa f;
                f.titulo = x["title"].texto("Playlist");
                string n = x["count"].texto();
                f.sub = n.empty() ? "" : n + (n == "1" ? " música" : " músicas");
                f.capa = x["thumbnail"].texto();
                f.id = x["playlistId"].texto();
                listas.itens.push_back(f);
            }
            listas.estado = r.ok() && j["auth"].sim() ? E_OK : E_ERRO;
            listas.erro = j["erro"].texto("Não consegui carregar as playlists.");
        });
    });
}

static void abrirLista(const Faixa& f) {
    dentroDaLista = true;
    nomeLista = f.titulo;
    idLista = f.id;
    faixas.zerar();
    faixas.estado = E_CARREGANDO;
    int n = ++pedidoFaixas;
    string id = f.id;
    dados.por([=] {
        Resposta r = rede::get("/api/playlist-tracks?id=" + rede::codificar(id), 30000);
        bool certo = false;
        Json j = r.ok() ? Json::ler(r.corpo, &certo) : Json();
        naTela([=] {
            if (n != pedidoFaixas) return;       // já abriu outra
            for (auto& x : j.itens) faixas.itens.push_back(lerFaixa(x));
            faixas.estado = certo ? E_OK : E_ERRO;
            faixas.erro = "Não consegui carregar as músicas.";
        });
    });
}

static void pesquisar(const string& t) {
    termo = t;
    busca.zerar();
    busca.estado = E_CARREGANDO;
    int n = ++pedidoBusca;
    dados.por([=] {
        Resposta r = rede::get("/api/search?q=" + rede::codificar(t), 20000);
        bool certo = false;
        Json j = r.ok() ? Json::ler(r.corpo, &certo) : Json();
        naTela([=] {
            if (n != pedidoBusca) return;
            for (auto& x : j.itens) busca.itens.push_back(lerFaixa(x));
            busca.estado = certo ? E_OK : E_ERRO;
            busca.erro = "A busca falhou. Tente de novo.";
            campoBusca = busca.itens.empty();
        });
    });
}

static const float LETRA_W = 900;
static void carregarLetra() {
    letra.id = mus.id;
    letra.titulo = mus.titulo;
    letra.linhas.clear();
    letra.fonte.clear();
    letra.rol = Rolagem();
    letra.estado = E_CARREGANDO;
    int n = ++pedidoLetra;
    pedidoLetraAtual = n;
    letras.por([=] {      // separado: a letra pode demorar e não deve segurar as listas
        if (n != pedidoLetraAtual) return;
        Resposta r = rede::get("/api/lyrics", 30000);
        bool certo = false;
        Json j = r.ok() ? Json::ler(r.corpo, &certo) : Json();
        naTela([=] {
            if (n != pedidoLetra) return;
            letra.estado = certo ? E_OK : E_ERRO;
            string t = j["lyrics"].texto();
            letra.fonte = j["source"].texto();
            if (!t.empty()) letra.linhas = tela::quebrar(t, 27, LETRA_W);
        });
    });
}

// ================================================================ teclado do console

static bool digitar(const char* titulo, const char* dica, const string& inicial, bool numeros, string& saida) {
    SwkbdConfig k;
    if (R_FAILED(swkbdCreate(&k, 0))) return false;
    swkbdConfigMakePresetDefault(&k);
    if (numeros) {
        swkbdConfigSetType(&k, SwkbdType_NumPad);
        swkbdConfigSetLeftOptionalSymbolKey(&k, ".");
        swkbdConfigSetRightOptionalSymbolKey(&k, ":");
    }
    swkbdConfigSetHeaderText(&k, titulo);
    swkbdConfigSetGuideText(&k, dica);
    swkbdConfigSetInitialText(&k, inicial.c_str());
    swkbdConfigSetStringLenMax(&k, numeros ? 21 : 80);
    char t[512] = "";
    Result r = swkbdShow(&k, t, sizeof t);
    swkbdClose(&k);
    saida = t;
    while (!saida.empty() && saida.back() == ' ') saida.pop_back();
    return R_SUCCEEDED(r) && !saida.empty();
}

static void digitarBusca() {
    string t;
    if (digitar("Buscar música", "Nome da música ou artista", termo, false, t)) pesquisar(t);
}

static void digitarIp() {
    string t, nip;
    int np;
    string meu = rede::meuIp(), ini = ip;
    if (ini.empty() && meu.rfind('.') != string::npos) ini = meu.substr(0, meu.rfind('.') + 1);
    if (!digitar("Endereço do PC", "Ex.: 192.168.0.15", ini, true, t)) return;
    if (!lerEndereco(t, nip, np)) { avisar("Esse endereço não parece certo.", true); return; }
    conectado = false;
    jaProcurei = true;        // a pessoa escolheu: não troca sozinho
    usarServidor(nip, np);
    avisar("Conectando em " + nip + "...");
}

// ================================================================ toque
// A cada quadro a tela anota onde estão os botões; o toque usa o que foi anotado.

struct Botao { Ret r; Acao f; };
struct Barra { int id; Ret area; float x, w; };
enum { B_NENHUMA, B_TEMPO, B_VOLUME };
static vector<Botao> botoes;
static vector<Barra> barras;
static struct { Ret r; Rolagem* rol = nullptr; } areaRol;
static struct {
    bool ativo = false, arrastando = false;
    float x0 = 0, y0 = 0, x = 0, y = 0, rol0 = 0;
    int barra = B_NENHUMA;
    Rolagem* rol = nullptr;
    float fracao = 0;
} toque;
static bool modoToque = false;       // esconde o contorno de seleção quando a pessoa usa o dedo

static void botao(Ret r, Acao f) { botoes.push_back({r, std::move(f)}); }
static bool apertado(Ret r) { return toque.ativo && !toque.arrastando && !toque.barra && r.tem(toque.x0, toque.y0); }

static void moverBarra() {
    for (auto& b : barras) if (b.id == toque.barra) {
        toque.fracao = std::clamp((toque.x - b.x) / b.w, 0.f, 1.f);
        if (b.id == B_VOLUME) mudarVolume((int)roundf(toque.fracao * 100));
    }
}

static void tratarToque(bool ha, float x, float y, float dt) {
    if (ha && !toque.ativo) {
        toque = {};
        toque.ativo = true;
        toque.x0 = toque.x = x; toque.y0 = toque.y = y;
        modoToque = true;
        for (auto& b : barras) if (b.area.tem(x, y)) { toque.barra = b.id; moverBarra(); }
        if (!toque.barra && areaRol.rol && areaRol.r.tem(x, y)) {
            toque.rol = areaRol.rol;
            if (fabsf(toque.rol->vel) > 220) toque.arrastando = true;     // parar a lista não é tocar numa música
            toque.rol->vel = 0; toque.rol->indo = false;
            toque.rol0 = toque.rol->y;
        }
    } else if (ha) {
        float dy = y - toque.y;
        toque.x = x; toque.y = y;
        if (toque.barra) { moverBarra(); return; }
        if (!toque.arrastando && hypotf(x - toque.x0, y - toque.y0) > 16) {
            toque.arrastando = true;
            toque.y0 = y;          // começa a rolar daqui, sem dar um pulo
        }
        if (toque.arrastando && toque.rol) {
            toque.rol->y = std::clamp(toque.rol0 - (y - toque.y0), 0.f, toque.rol->max);
            float v = -dy / std::max(dt, .001f);
            toque.rol->vel = toque.rol->vel * .6f + v * .4f;
        }
    } else if (toque.ativo) {
        toque.ativo = false;
        if (toque.barra == B_TEMPO) irPara(toque.fracao * mus.dur, true);
        else if (!toque.barra && !toque.arrastando) {
            Acao f;
            for (auto& b : botoes) if (b.r.tem(toque.x0, toque.y0)) f = b.f;    // o último desenhado está por cima
            if (f) f();
        }
        toque.barra = B_NENHUMA;
        toque.rol = nullptr;
    }
}

static void rolar(Rolagem& r, float dt, float analogico) {
    if (toque.ativo && toque.rol == &r) return;
    if (fabsf(analogico) > .15f) { r.y -= analogico * 1100 * dt; r.indo = false; r.vel = 0; }
    else if (r.indo) {
        r.y += (r.alvo - r.y) * std::min(1.f, dt * 16);
        if (fabsf(r.alvo - r.y) < .5f) { r.y = r.alvo; r.indo = false; }
    } else if (fabsf(r.vel) > 8) { r.y += r.vel * dt; r.vel *= powf(.05f, dt); }
    else r.vel = 0;
    if (r.y < 0 || r.y > r.max) r.vel = 0;
    r.y = std::clamp(r.y, 0.f, r.max);
}

// ================================================================ peças da tela

static const float MENU_W = 104, CONT_X = 128, CONT_W = 1128, RODAPE_Y = 672;

static float dica(float xDir, const char* tecla, const char* nome) {
    float wn = tela::largura(nome, 18), wt = tela::largura(tecla, 15, true);
    float bw = std::max(26.f, wt + 14);
    float x = xDir - wn;
    tela::texto(nome, x, RODAPE_Y + 12, 18, FRACO);
    x -= bw + 8;
    tela::redondo({x, RODAPE_Y + 11, bw, 26}, 13, {255, 255, 255, 215});
    tela::texto(tecla, x + bw / 2, RODAPE_Y + 14, 15, {20, 20, 28}, true, 0, 1);
    return x - 24;
}
static void dicas(std::initializer_list<std::pair<const char*, const char*>> l) {
    float x = 1256;
    for (auto it = l.end(); it != l.begin();) { --it; x = dica(x, it->first, it->second); }
}

static void trocarAba(int nova);

static void desenharMenu() {
    tela::caixa({0, 0, MENU_W, 720}, {0, 0, 0, 90});
    const float h = 96, y0 = (720 - h * N_ABAS) / 2;
    for (int i = 0; i < N_ABAS; i++) {
        Ret r{8, y0 + i * h + 4, MENU_W - 16, h - 8};
        bool a = i == aba;
        if (a) tela::redondo(r, 18, alfa(tela::destaque(), 46));
        else if (apertado(r)) tela::redondo(r, 18, VIDRO);
        Cor c = a ? tela::destaque() : FRACO;
        tela::icone(ICONE_ABA[i], r.x + r.w / 2, r.y + 34, 32, c);
        tela::texto(NOME_ABA[i], r.x + r.w / 2, r.y + 56, 16, c, a, 0, 1);
        botao({0, y0 + i * h, MENU_W, h}, [i] { trocarAba(i); });
    }
}

static string tempo(double s) {
    int t = std::max(0, (int)s);
    char b[24];
    if (t >= 3600) snprintf(b, sizeof b, "%d:%02d:%02d", t / 3600, t / 60 % 60, t % 60);
    else snprintf(b, sizeof b, "%d:%02d", t / 60, t % 60);
    return b;
}

static void barra(int id, float x, float y, float w, float f, bool bolinha) {
    f = std::clamp(f, 0.f, 1.f);
    bool mexendo = toque.barra == id;
    float g = mexendo ? 10 : 6;
    tela::redondo({x, y - g / 2, w, g}, g / 2, {255, 255, 255, 46});
    if (f * w >= g) tela::redondo({x, y - g / 2, w * f, g}, g / 2, tela::destaque());
    float R = mexendo ? 14 : 9;
    if (bolinha) tela::redondo({x + w * f - R, y - R, R * 2, R * 2}, R, BRANCO);
    barras.push_back({id, {x - 16, y - 28, w + 32, 56}, x, w});
}

static void botaoRedondo(Ic i, float cx, float cy, float raio, float tamIcone, Acao f, bool ligado = false) {
    Ret r{cx - raio, cy - raio, raio * 2, raio * 2};
    if (apertado(r)) tela::redondo(r, raio, VIDRO2);
    tela::icone(i, cx, cy, tamIcone, ligado ? tela::destaque() : BRANCO);
    if (ligado) tela::redondo({cx - 3, cy + tamIcone / 2 + 6, 6, 6}, 3, tela::destaque());
    botao(r, std::move(f));
}

static void botaoPlay(float cx, float cy, float raio) {
    Ret r{cx - raio, cy - raio, raio * 2, raio * 2};
    float k = apertado(r) ? raio * .92f : raio;
    tela::redondo({cx - k, cy - k, k * 2, k * 2}, k, tela::destaque());
    tela::icone(mus.pausada ? Ic::Play : Ic::Pause, cx, cy, roundf(raio * .95f), {14, 14, 20});
    botao(r, alternarPlay);
}

static void miniPlayer() {
    if (mus.titulo.empty()) return;
    Ret r{CONT_X, 584, CONT_W, 78};
    tela::redondo(r, 20, {30, 30, 42, 235});
    tela::capa(mus.capa, {r.x + 10, r.y + 9, 60, 60}, 12, VIDRO);
    tela::texto(mus.titulo, r.x + 86, r.y + 12, 22, BRANCO, true, 780);
    tela::texto(mus.artista, r.x + 86, r.y + 42, 18, FRACO, false, 780);
    float f = mus.dur > 0 ? (float)(posAgora() / mus.dur) : 0;
    if (f * (r.w - 40) > 3) tela::redondo({r.x + 20, r.y + r.h - 4, (r.w - 40) * f, 3}, 1, tela::destaque());
    botao(r, [] { trocarAba(A_PLAYER); });
    botaoRedondo(Ic::Ant, r.x + r.w - 184, r.y + 38, 30, 28, anterior);
    botaoPlay(r.x + r.w - 112, r.y + 38, 28);
    botaoRedondo(Ic::Prox, r.x + r.w - 40, r.y + 38, 30, 28, proxima);
}

static void mensagem(const string& t, const string& sub = "") {
    float cx = CONT_X + CONT_W / 2;
    tela::texto(t, cx, 290, 26, BRANCO, false, CONT_W - 60, 1);
    float y = 332;
    for (auto& l : tela::quebrar(sub, 20, 820)) { tela::texto(l, cx, y, 20, FRACO, false, 0, 1); y += 30; }
}

static void girando(float cx, float cy) {
    for (int i = 0; i < 8; i++) {
        float a = i * (float)M_PI / 4;
        int fase = (int)(agora() / 90) % 8, d = (fase - i + 8) % 8;
        tela::redondo({cx + cosf(a) * 22 - 4, cy + sinf(a) * 22 - 4, 8, 8}, 4, alfa(tela::destaque(), 255 - d * 28));
    }
}

static const Ret AREA_LISTA{CONT_X, 88, CONT_W, 484};
static const float LINHA = 82;

// Leva a seleção pra dentro da parte visível
static void mostrarSel(Lista& l, float alt = LINHA, Ret area = AREA_LISTA) {
    float y = l.sel * alt, base = l.rol.indo ? l.rol.alvo : l.rol.y;
    float a = base;
    if (y < base) a = y;
    if (y + alt > base + area.h) a = y + alt - area.h;
    l.rol.alvo = std::clamp(a, 0.f, std::max(0.f, l.itens.size() * alt - area.h));
    l.rol.indo = true;
}

static bool andar(Lista& l, int d) {
    int n = (int)l.itens.size();
    if (!n) return false;
    float base = l.rol.indo ? l.rol.alvo : l.rol.y;
    int prim = (int)ceilf(base / LINHA - .3f), ult = (int)((base + AREA_LISTA.h) / LINHA) - 1;
    int antes = l.sel;
    // depois de rolar com o dedo, recomeça do que está na tela
    if (l.sel < prim - 1) l.sel = prim;
    else if (l.sel > ult + 1) l.sel = std::max(prim, ult);
    else l.sel += d;
    l.sel = std::clamp(l.sel, 0, n - 1);
    mostrarSel(l);
    return l.sel != antes;
}

static void desenharLista(Lista& l, const char* vazio, Ic iconeAcao, bool comAcao, std::function<void(int)> aoTocar,
                          std::function<void(int)> aoAgir, bool selVisivel = true) {
    if (l.itens.empty()) {
        if (l.estado == E_CARREGANDO) girando(CONT_X + CONT_W / 2, 320);
        else if (l.estado == E_ERRO) mensagem("Não deu certo", l.erro.empty() ? "Não consegui carregar." : l.erro);
        else if (l.estado == E_OK) mensagem(vazio);
        return;
    }
    const Ret& A = AREA_LISTA;
    l.rol.max = std::max(0.f, l.itens.size() * LINHA - A.h);
    areaRol.r = A; areaRol.rol = &l.rol;
    tela::recorte(&A);
    int ini = std::max(0, (int)(l.rol.y / LINHA)), fim = std::min((int)l.itens.size(), (int)((l.rol.y + A.h) / LINHA) + 1);
    for (int i = ini; i < fim; i++) {
        const Faixa& f = l.itens[i];
        Ret r{A.x, A.y + i * LINHA - l.rol.y, A.w, LINHA - 6};
        bool tocando = f.atual || (!f.id.empty() && f.id == mus.id);
        bool sel = selVisivel && !modoToque && i == l.sel;
        Cor fundo = tocando ? alfa(tela::destaque(), 40) : alfa(BRANCO, 13);
        if (apertado(r)) fundo = VIDRO2;
        if (sel) { tela::redondo(r, 16, tela::destaque()); tela::redondo({r.x + 3, r.y + 3, r.w - 6, r.h - 6}, 13, {28, 28, 40}); }
        tela::redondo(r, 16, fundo);
        tela::capa(f.capa, {r.x + 10, r.y + 8, 60, 60}, 10, VIDRO);
        float w = r.w - 86 - (comAcao ? 90 : 30);
        tela::texto(f.titulo, r.x + 86, r.y + (f.sub.empty() ? 23 : 11), 23, tocando ? tela::destaque() : BRANCO, true, w);
        tela::texto(f.sub, r.x + 86, r.y + 42, 18, FRACO, false, w);
        // só a parte visível da linha aceita toque
        float y0 = std::max(r.y, A.y), y1 = std::min(r.y + r.h, A.y + A.h);
        if (y1 <= y0) continue;
        botao({r.x, y0, r.w, y1 - y0}, [=, &l] { l.sel = i; aoTocar(i); });
        if (comAcao) {
            float cx = r.x + r.w - 42, cy = r.y + r.h / 2;
            Ret b{cx - 36, y0, 72, y1 - y0};
            if (apertado(b)) tela::redondo({cx - 26, cy - 26, 52, 52}, 26, VIDRO2);
            tela::icone(iconeAcao, cx, cy, 28, FRACO);
            botao(b, [=, &l] { l.sel = i; aoAgir(i); });
        }
    }
    tela::recorte(nullptr);
    if (l.rol.max > 0) {      // barrinha mostrando em que parte da lista está
        float h = std::max(40.f, A.h * A.h / (A.h + l.rol.max));
        tela::redondo({A.x + A.w + 8, A.y + (A.h - h) * (l.rol.y / l.rol.max), 5, h}, 2, {255, 255, 255, 80});
    }
}

static void titulo(const string& t, float x = CONT_X, float maxW = 800) { tela::texto(t, x, 28, 32, BRANCO, true, maxW); }

// ================================================================ telas

static void telaPlayer() {
    if (mus.titulo.empty()) {
        mensagem("Nada tocando", "Abra o YouTube Music no PC e coloque uma música. Se ele já está aberto, confira se o plugin API Server está ligado.");
        dicas({{"ZL/ZR", "Trocar de aba"}, {"+", "Sair"}});
        return;
    }
    tela::redondo({162, 124, 428, 428}, 34, {0, 0, 0, 60});
    tela::capa(mus.capa, {160, 116, 420, 420}, 30, VIDRO);

    const float X = 640, L = 580;
    tela::texto(mus.pausada ? "PAUSADO" : "TOCANDO AGORA", X, 122, 17, tela::destaque(), true);
    tela::letreiro(mus.titulo, X, 150, 40, BRANCO, true, L);
    tela::texto(mus.artista, X, 212, 25, FRACO, false, L);

    double p = toque.barra == B_TEMPO ? toque.fracao * mus.dur : posAgora();
    barra(B_TEMPO, X, 296, L, mus.dur > 0 ? (float)(p / mus.dur) : 0, true);
    tela::texto(tempo(p), X, 314, 18, FRACO);
    tela::texto(tempo(mus.dur), X + L, 314, 18, FRACO, false, 0, 2);

    const float cx = X + L / 2, cy = 402;
    botaoRedondo(Ic::Aleatorio, cx - 236, cy, 38, 30, alternarAleatorio, aleatorio);
    botaoRedondo(Ic::Ant, cx - 124, cy, 42, 42, anterior);
    botaoPlay(cx, cy, 48);
    botaoRedondo(Ic::Prox, cx + 124, cy, 42, 42, proxima);
    bool rep = repetir == "ALL" || repetir == "ONE";
    botaoRedondo(Ic::Repetir, cx + 236, cy, 38, 32, alternarRepetir, rep);
    if (repetir == "ONE") {
        tela::redondo({cx + 247, cy - 24, 20, 20}, 10, tela::destaque());
        tela::texto("1", cx + 257, cy - 23, 14, {14, 14, 20}, true, 0, 1);
    }

    botaoRedondo(mudo ? Ic::Mudo : Ic::Som, X + 14, 508, 32, 30, alternarMudo);
    barra(B_VOLUME, X + 58, 508, L - 136, mudo ? 0 : volume / 100.f, true);
    tela::texto(mudo ? "Mudo" : std::to_string(volume) + "%", X + L, 494, 21, BRANCO, true, 0, 2);

    dicas({{"A", "Play/pausa"}, {"L/R", "Trocar música"}, {"↑↓", "Volume"}, {"←→", "10 s"}, {"Y", "Aleatório"}, {"−", "Repetir"}, {"+", "Sair"}});
}

static void pularNaFila(int i) {
    if (i < 0 || i >= (int)fila.itens.size()) return;
    avisar("Tocando: " + fila.itens[i].titulo);
    filaAcao("/api/queue-jump", fila.itens[i].indice, "Não consegui pular para essa música.");
}
static void tirarDaFila(int i) {
    if (i < 0 || i >= (int)fila.itens.size()) return;
    int ind = fila.itens[i].indice;
    filaAcao("/api/queue-remove", ind, "Não consegui tirar da fila.");
    // some na hora; as de baixo sobem uma posição
    fila.itens.erase(fila.itens.begin() + i);
    for (auto& f : fila.itens) if (f.indice > ind) f.indice--;
    fila.sel = std::clamp(fila.sel, 0, std::max(0, (int)fila.itens.size() - 1));
}

static void telaFila() {
    titulo("Fila");
    if (!fila.itens.empty()) tela::texto(std::to_string(fila.itens.size()) + " músicas", CONT_X + CONT_W, 40, 19, FRACO, false, 0, 2);
    desenharLista(fila, "A fila está vazia", Ic::Fechar, true, pularNaFila, tirarDaFila);
    dicas({{"A", "Tocar"}, {"Y", "Tirar da fila"}, {"X", "Play/pausa"}, {"ZL/ZR", "Abas"}, {"+", "Sair"}});
}

static void tocarDe(Lista& l, int i) { if (i >= 0 && i < (int)l.itens.size()) tocarFaixa(l.itens[i]); }
static void porDe(Lista& l, int i) { if (i >= 0 && i < (int)l.itens.size()) porNaFila(l.itens[i]); }

static void voltarListas() { dentroDaLista = false; pedidoFaixas++; }

static void telaListas() {
    if (dentroDaLista) {
        Ret v{CONT_X - 4, 24, 48, 48};
        if (apertado(v)) tela::redondo(v, 24, VIDRO2);
        tela::icone(Ic::Voltar, v.x + 24, v.y + 24, 32, BRANCO);
        botao(v, voltarListas);
        titulo(nomeLista, CONT_X + 54);
        desenharLista(faixas, "Essa playlist está vazia", Ic::Mais, true, [](int i) { tocarDe(faixas, i); }, [](int i) { porDe(faixas, i); });
        dicas({{"A", "Tocar"}, {"Y", "Pôr na fila"}, {"B", "Voltar"}, {"X", "Play/pausa"}, {"+", "Sair"}});
        return;
    }
    titulo("Suas playlists");
    desenharLista(listas, "Você ainda não tem playlists", Ic::Mais, false, [](int i) { abrirLista(listas.itens[i]); }, nullptr);
    dicas({{"A", "Abrir"}, {"X", "Play/pausa"}, {"ZL/ZR", "Abas"}, {"+", "Sair"}});
}

static void telaBuscar() {
    Ret c{CONT_X, 18, CONT_W, 56};
    bool sel = campoBusca && !modoToque;
    if (sel) { tela::redondo(c, 28, tela::destaque()); tela::redondo({c.x + 3, c.y + 3, c.w - 6, c.h - 6}, 25, {28, 28, 40}); }
    else tela::redondo(c, 28, apertado(c) ? VIDRO2 : VIDRO);
    tela::icone(Ic::Buscar, c.x + 34, c.y + 28, 26, FRACO);
    tela::texto(termo.empty() ? "Buscar música ou artista" : termo, c.x + 62, c.y + 12, 23, termo.empty() ? APAGADO : BRANCO, false, c.w - 100);
    botao(c, digitarBusca);
    if (busca.estado == E_NADA) mensagem("O que você quer ouvir?", "Aperte A ou toque na barra de busca para digitar.");
    else desenharLista(busca, "Não achei nada com esse nome", Ic::Mais, true, [](int i) { campoBusca = false; tocarDe(busca, i); },
                       [](int i) { campoBusca = false; porDe(busca, i); }, !campoBusca);
    if (campoBusca) dicas({{"A", "Digitar"}, {"X", "Play/pausa"}, {"ZL/ZR", "Abas"}, {"+", "Sair"}});
    else dicas({{"A", "Tocar"}, {"Y", "Pôr na fila"}, {"B", "Nova busca"}, {"X", "Play/pausa"}, {"+", "Sair"}});
}

static void telaLetra() {
    titulo(mus.titulo.empty() ? "Letra" : mus.titulo, CONT_X, 760);
    if (!letra.fonte.empty()) tela::texto("Fonte: " + letra.fonte, CONT_X + CONT_W, 42, 16, APAGADO, false, 340, 2);
    if (mus.titulo.empty()) mensagem("Nenhuma música tocando agora");
    else if (letra.estado == E_CARREGANDO) girando(CONT_X + CONT_W / 2, 320);
    else if (letra.estado == E_ERRO) mensagem("Não consegui buscar a letra", "Aperte A para tentar de novo.");
    else if (letra.linhas.empty()) mensagem("Não achei a letra desta música", "No celular, use Ver no Letras.com e depois Colar letra. Ela fica salva e aparece aqui também.");
    else {
        const Ret& A = AREA_LISTA;
        const float h = 42;
        letra.rol.max = std::max(0.f, letra.linhas.size() * h + 40 - A.h);
        areaRol.r = A; areaRol.rol = &letra.rol;
        tela::recorte(&A);
        int ini = std::max(0, (int)(letra.rol.y / h) - 1);
        for (int i = ini; i < (int)letra.linhas.size(); i++) {
            float y = A.y + 10 + i * h - letra.rol.y;
            if (y > A.y + A.h) break;
            // some aos poucos perto das bordas
            float cima = letra.rol.y > 4 ? y + h / 2 - A.y : 99, baixo = letra.rol.y < letra.rol.max - 4 ? A.y + A.h - y - h / 2 : 99;
            float borda = std::min(cima, baixo);
            tela::texto(letra.linhas[i], CONT_X + CONT_W / 2, y, 27, alfa(BRANCO, (int)std::clamp(borda * 5, 0.f, 240.f)), false, 0, 1);
        }
        tela::recorte(nullptr);
        if (letra.rol.max > 0) {
            float b = std::max(40.f, A.h * A.h / (A.h + letra.rol.max));
            tela::redondo({A.x + A.w + 8, A.y + (A.h - b) * (letra.rol.y / letra.rol.max), 5, b}, 2, {255, 255, 255, 80});
        }
    }
    dicas({{"↑↓", "Rolar"}, {"L/R", "Trocar música"}, {"X", "Play/pausa"}, {"ZL/ZR", "Abas"}, {"+", "Sair"}});
}

static const int N_OPCOES = 4;
static void usarOpcao(int i) {
    opcoes.sel = i;
    if (i == 0) procurarPC();
    else if (i == 1) digitarIp();
    else if (i == 2) {
        telaLigada = !telaLigada;
        aplicarTelaLigada();
        salvarConfig();
    } else sair = true;
}

static void telaAjustes() {
    titulo("Ajustes");
    string end = ip.empty() ? "nenhum" : ip + (porta == PORTA_PADRAO ? "" : ":" + std::to_string(porta));
    const string nomes[N_OPCOES] = {procurando ? "Procurando... " + std::to_string(progressoBusca) + "%" : "Procurar o PC na rede",
                                    "Digitar o endereço do PC", "Manter a tela ligada", "Sair do app"};
    const string subs[N_OPCOES] = {ip.empty() ? "Nenhum PC configurado" : (conectado ? "Conectado em " : "Sem resposta de ") + end,
                                   "Ele aparece na janela do iniciar_servidor.bat", telaLigada ? "Sim: a tela não apaga enquanto o app está aberto" : "Não: a tela apaga no tempo normal do console", ""};
    for (int i = 0; i < N_OPCOES; i++) {
        Ret r{CONT_X, 96 + i * 88.f, 660, 78};
        bool sel = !modoToque && opcoes.sel == i;
        if (sel) { tela::redondo(r, 18, tela::destaque()); tela::redondo({r.x + 3, r.y + 3, r.w - 6, r.h - 6}, 15, {28, 28, 40}); }
        tela::redondo(r, 18, apertado(r) ? VIDRO2 : alfa(BRANCO, 16));
        tela::texto(nomes[i], r.x + 24, r.y + (subs[i].empty() ? 24 : 12), 23, BRANCO, true, 540);
        Cor cs = i == 0 && !ip.empty() ? (conectado ? Cor{120, 225, 150} : Cor{255, 140, 130}) : FRACO;
        tela::texto(subs[i], r.x + 24, r.y + 43, 18, cs, false, 540);
        if (i == 2) {
            Ret c{r.x + r.w - 88, r.y + 22, 64, 34};
            tela::redondo(c, 17, telaLigada ? tela::destaque() : Cor{90, 90, 105});
            tela::redondo({telaLigada ? c.x + 33 : c.x + 3, c.y + 3, 28, 28}, 14, BRANCO);
        }
        botao(r, [i] { usarOpcao(i); });
    }
    const float X = CONT_X + 700;
    tela::redondo({X, 96, CONT_W - 700, 470}, 20, alfa(BRANCO, 13));
    tela::texto("Botões", X + 24, 112, 23, BRANCO, true);
    static const char* TECLAS[][2] = {{"X", "Play/pausa em qualquer aba"}, {"L/R", "Música anterior / próxima"}, {"ZL/ZR", "Trocar de aba"},
                                      {"↑↓", "Volume (no Player)"}, {"←→", "Voltar / avançar 10 s"}, {"Y", "Aleatório / pôr na fila"},
                                      {"−", "Repetir (no Player)"}, {"(R)", "Rolar (analógico direito)"}, {"+", "Sair"}};
    float y = 156;
    for (auto& t : TECLAS) {
        float w = std::max(34.f, tela::largura(t[0], 16, true) + 18);
        tela::redondo({X + 24, y, w, 28}, 14, {255, 255, 255, 215});
        tela::texto(t[0], X + 24 + w / 2, y + 3, 16, {20, 20, 28}, true, 0, 1);
        tela::texto(t[1], X + 112, y + 2, 18, FRACO, false, CONT_W - 700 - 124);
        y += 43;
    }
    dicas({{"A", "Escolher"}, {"ZL/ZR", "Abas"}, {"+", "Sair"}});
}

static void telaSemConexao() {
    float cx = CONT_X + CONT_W / 2;
    Ret c{cx - 380, 130, 760, 420};
    tela::redondo(c, 28, {24, 24, 34, 240});
    tela::texto(procurando ? "Procurando o PC..." : ip.empty() ? "Vamos achar o seu PC" : "Sem conexão com o PC", cx, c.y + 36, 32, BRANCO, true, 0, 1);
    if (procurando) {
        girando(cx, c.y + 150);
        tela::redondo({cx - 200, c.y + 222, 400, 8}, 4, VIDRO2);
        if (progressoBusca > 2) tela::redondo({cx - 200, c.y + 222, 4.f * progressoBusca, 8}, 4, tela::destaque());
        tela::texto("Olhando os aparelhos do Wi-Fi", cx, c.y + 250, 20, FRACO, false, 0, 1);
    } else {
        float y = c.y + 100;
        for (const char* l : {"1.  No PC, abra o iniciar_servidor.bat e deixe a janela aberta.",
                              "2.  Deixe o Switch e o PC no mesmo Wi-Fi.",
                              "3.  Se o Windows perguntar do Firewall, permita em Redes privadas."}) {
            tela::texto(l, c.x + 44, y, 20, FRACO, false, c.w - 80);
            y += 38;
        }
        if (!ip.empty()) tela::texto("Último endereço: " + ip, c.x + 44, y + 6, 18, APAGADO);
    }
    Ret a{c.x + 44, c.y + 316, 326, 64}, b{c.x + c.w - 370, c.y + 316, 326, 64};
    Cor d = tela::destaque();
    tela::redondo(a, 32, procurando ? alfa(d, 90) : apertado(a) ? alfa(d, 190) : d);
    tela::texto("Procurar", a.x + a.w / 2, a.y + 16, 22, {14, 14, 20}, true, 0, 1);
    botao(a, procurarPC);
    tela::redondo(b, 32, apertado(b) ? alfa(BRANCO, 60) : VIDRO2);
    tela::texto("Digitar endereço", b.x + b.w / 2, b.y + 16, 22, BRANCO, true, 0, 1);
    botao(b, digitarIp);
    dicas({{"A", "Procurar"}, {"Y", "Digitar endereço"}, {"ZL/ZR", "Abas"}, {"+", "Sair"}});
}

static bool semConexao() { return aba != A_AJUSTES && !conectado && (ip.empty() || falhas >= limiteFalhas() || procurando); }

static void trocarAba(int nova) {
    nova = (nova + N_ABAS) % N_ABAS;
    if (nova == aba && nova == A_LISTAS && dentroDaLista) voltarListas();
    aba = nova;
    areaRol.rol = nullptr;
    if (!conectado) return;
    if (aba == A_FILA) { fila.itens.clear(); fila.sel = 0; if (fila.estado != E_CARREGANDO) carregarFila(); }
    if (aba == A_LISTAS && listas.itens.empty()) carregarListas();
}

static void desenharAviso() {
    if (aviso.t.empty() || passou(aviso.ate)) return;
    float w = std::min(900.f, tela::largura(aviso.t, 21) + 56), cx = CONT_X + CONT_W / 2;
    float resta = (aviso.ate - agora()) / 250.f;
    int a = (int)(std::min(1.f, resta) * 245);
    Ret r{cx - w / 2, 22, w, 50};
    tela::redondo(r, 25, aviso.erro ? Cor{150, 38, 44, (Uint8)a} : Cor{44, 46, 62, (Uint8)a});
    tela::texto(aviso.t, cx, r.y + 11, 21, alfa(BRANCO, a), false, w - 40, 1);
}

// ================================================================ botões do console

static const u64 K_CIMA = HidNpadButton_Up | HidNpadButton_StickLUp, K_BAIXO = HidNpadButton_Down | HidNpadButton_StickLDown,
                 K_ESQ = HidNpadButton_Left | HidNpadButton_StickLLeft, K_DIR = HidNpadButton_Right | HidNpadButton_StickLRight;

static void tratarBotoes(u64 k, u64 rep) {        // k = apertou agora; rep = inclui repetição de segurar
    if (k) modoToque = false;
    if (rep) modoToque = false;
    if (k & HidNpadButton_Plus) { sair = true; return; }
    if (k & HidNpadButton_ZL) { trocarAba(aba - 1); return; }
    if (k & HidNpadButton_ZR) { trocarAba(aba + 1); return; }

    if (semConexao()) {
        if (k & HidNpadButton_A) procurarPC();
        if (k & HidNpadButton_Y) digitarIp();
        return;
    }
    if (conectado) {
        if (k & HidNpadButton_X) alternarPlay();
        if (k & HidNpadButton_L) anterior();
        if (k & HidNpadButton_R) proxima();
    }
    int d = rep & K_BAIXO ? 1 : rep & K_CIMA ? -1 : 0;
    switch (aba) {
        case A_PLAYER:
            if (mus.titulo.empty()) break;
            if (k & HidNpadButton_A) alternarPlay();
            if (d) { if (mudo) alternarMudo(); mudarVolume(volume - d * 5); }
            if (rep & K_ESQ) irPara(posAgora() - 10, false);
            if (rep & K_DIR) irPara(posAgora() + 10, false);
            if (k & HidNpadButton_Y) alternarAleatorio();
            if (k & HidNpadButton_Minus) alternarRepetir();
            break;
        case A_FILA:
            if (d) andar(fila, d);
            if (k & HidNpadButton_A) pularNaFila(fila.sel);
            if (k & HidNpadButton_Y) tirarDaFila(fila.sel);
            break;
        case A_LISTAS:
            if (dentroDaLista) {
                if (d) andar(faixas, d);
                if (k & HidNpadButton_A) tocarDe(faixas, faixas.sel);
                if (k & HidNpadButton_Y) porDe(faixas, faixas.sel);
                if (k & HidNpadButton_B) voltarListas();
            } else {
                if (d) andar(listas, d);
                if (k & HidNpadButton_A) {
                    if (listas.sel < (int)listas.itens.size()) abrirLista(listas.itens[listas.sel]);
                    else if (listas.estado == E_ERRO) carregarListas();
                }
            }
            break;
        case A_BUSCAR:
            if (campoBusca) {
                if (d > 0 && !busca.itens.empty()) campoBusca = false;
                if (k & HidNpadButton_A) digitarBusca();
            } else {
                if (d < 0 && busca.sel == 0) campoBusca = true;
                else if (d) andar(busca, d);
                if (k & HidNpadButton_A) tocarDe(busca, busca.sel);
                if (k & HidNpadButton_Y) porDe(busca, busca.sel);
                if (k & HidNpadButton_B) { campoBusca = true; digitarBusca(); }
            }
            break;
        case A_LETRA:
            if (d) {
                float base = letra.rol.indo ? letra.rol.alvo : letra.rol.y;
                letra.rol.alvo = std::clamp(base + d * 126.f, 0.f, letra.rol.max);
                letra.rol.indo = true;
            }
            if ((k & HidNpadButton_A) && letra.estado != E_CARREGANDO && letra.linhas.empty()) carregarLetra();
            break;
        case A_AJUSTES:
            if (d) opcoes.sel = std::clamp(opcoes.sel + d, 0, N_OPCOES - 1);
            if (k & HidNpadButton_A) usarOpcao(opcoes.sel);
            break;
    }
}

// Segurar o direcional repete
static u64 repetidos(u64 novos, u64 segurando) {
    static u64 qual = 0;
    static Uint32 prox = 0;
    u64 dir = K_CIMA | K_BAIXO | K_ESQ | K_DIR;
    if (novos & dir) { qual = novos & dir; prox = agora() + 380; return novos; }
    if (!(segurando & qual)) qual = 0;
    if (qual && passou(prox)) { prox = agora() + 85; return novos | (segurando & qual); }
    return novos;
}

#include "teste.hpp"

// ================================================================ principal

int main(int, char**) {
    socketInitializeDefault();
    nifmInitialize(NifmServiceType_User);
    padConfigureInput(1, HidNpadStyleSet_NpadStandard);
    PadState pad;
    padInitializeDefault(&pad);
    hidInitializeTouchScreen();

    lerConfig();
    aplicarTelaLigada();
    bool ok = tela::iniciar();
    if (ok) {
        comandos.iniciar();
        dados.iniciar();
        letras.iniciar();
        iniciarLeitor();
        opcoes.itens.resize(N_OPCOES);
        if (ip.empty()) procurarPC();
        else { rede::definirServidor(ip, porta); temServidor = true; }
    }

    Uint32 antes = agora();
    while (ok && !sair && appletMainLoop()) {
        Uint32 t = agora();
        float dt = std::min(.05f, (t - antes) / 1000.f);
        antes = t;
        SDL_Event e;
        while (SDL_PollEvent(&e)) if (e.type == SDL_QUIT) sair = true;

        vector<Acao> feitos;
        { std::lock_guard<std::mutex> l(travaTela); feitos.swap(paraTela); }
        for (auto& f : feitos) f();

        padUpdate(&pad);
        u64 novos = padGetButtonsDown(&pad), segurando = padGetButtons(&pad);
        float analogico = padGetStickPos(&pad, 1).y / 32767.f;
        HidTouchScreenState ts = {};
        hidGetTouchScreenStates(&ts, 1);
        bool ha = ts.count > 0;
        float tx = ha ? (float)ts.touches[0].x : 0, ty = ha ? (float)ts.touches[0].y : 0;
        teste::injetar(novos, segurando, ha, tx, ty);

        tratarToque(ha, tx, ty, dt);
        u64 rep = repetidos(novos, segurando);
        if (rep) tratarBotoes(novos, rep);
        mandarPulo();
        if (aba == A_LETRA && conectado && !mus.id.empty() && letra.id != mus.id) carregarLetra();
        if (areaRol.rol) rolar(*areaRol.rol, dt, analogico);

        botoes.clear(); barras.clear();
        areaRol.rol = nullptr;
        tela::comecar();
        tela::fundo(mus.capa);
        desenharMenu();
        if (semConexao()) telaSemConexao();
        else if (!conectado && aba != A_AJUSTES) { girando(CONT_X + CONT_W / 2, 320); dicas({{"+", "Sair"}}); }
        else {
            switch (aba) {
                case A_PLAYER: telaPlayer(); break;
                case A_FILA: telaFila(); break;
                case A_LISTAS: telaListas(); break;
                case A_BUSCAR: telaBuscar(); break;
                case A_LETRA: telaLetra(); break;
                case A_AJUSTES: telaAjustes(); break;
            }
            if (aba != A_PLAYER) miniPlayer();
        }
        desenharAviso();
        teste::foto();
        tela::mostrar();
    }

    rede::saindo = true;
    if (ok) { comandos.fechar(); dados.fechar(); letras.fechar(); leitor.join(); }
    tela::fechar();
    appletSetMediaPlaybackState(false);
    nifmExit();
    socketExit();
    return 0;
}
