// Só é ligado com "make TESTE=1": aperta botões e tira fotos da tela seguindo um roteiro.
#pragma once
namespace teste {
#ifndef TESTE
inline void injetar(u64&, u64&, bool&, float&, float&) {}
inline void foto() {}
#else
struct Passo { string cmd, a; float n[5] = {}; };
static vector<Passo> passos;
static size_t atual = 0;
static Uint32 comecou = 0;
static bool lido = false, primeiro = true;
static string fotoPendente;

static void injetar(u64& novos, u64& seg, bool& ha, float& x, float& y) {
    if (!lido) {
        lido = true;
        if (FILE* f = fopen("sdmc:/switch/controle-yt-music/teste.txt", "r")) {
            char l[300], c[32], a[200];
            while (fgets(l, sizeof l, f)) {
                Passo p; c[0] = a[0] = 0;
                if (sscanf(l, "%31s", c) != 1) continue;
                p.cmd = c;
                if (p.cmd == "foto" || p.cmd == "tecla" || p.cmd == "ip") { sscanf(l, "%*s %199s", a); p.a = a; }
                else if (p.cmd == "busca") { sscanf(l, "%*s %199[^\r\n]", a); p.a = a; }
                else sscanf(l, "%*s %f %f %f %f %f", p.n, p.n + 1, p.n + 2, p.n + 3, p.n + 4);
                passos.push_back(p);
            }
            fclose(f);
        }
        comecou = agora();
    }
    if (atual >= passos.size()) return;
    Passo& p = passos[atual];
    Uint32 t = agora() - comecou;
    bool fim = true;
    if (p.cmd == "espera") fim = t >= p.n[0];
    else if (p.cmd == "tecla") {
        static const std::pair<const char*, u64> T[] = {{"A", HidNpadButton_A}, {"B", HidNpadButton_B}, {"X", HidNpadButton_X}, {"Y", HidNpadButton_Y},
            {"L", HidNpadButton_L}, {"R", HidNpadButton_R}, {"ZL", HidNpadButton_ZL}, {"ZR", HidNpadButton_ZR}, {"CIMA", HidNpadButton_Up},
            {"BAIXO", HidNpadButton_Down}, {"ESQ", HidNpadButton_Left}, {"DIR", HidNpadButton_Right}, {"MENOS", HidNpadButton_Minus}, {"MAIS", HidNpadButton_Plus}};
        for (auto& k : T) if (p.a == k.first) novos |= k.second;
    }
    else if (p.cmd == "toque") { ha = t < 90; x = p.n[0]; y = p.n[1]; fim = !ha; }
    else if (p.cmd == "arrasta") {          // x1 y1 x2 y2 ms
        float k = std::min(1.f, t / std::max(1.f, p.n[4]));
        ha = k < 1; x = p.n[0] + (p.n[2] - p.n[0]) * k; y = p.n[1] + (p.n[3] - p.n[1]) * k; fim = !ha;
    }
    else if (p.cmd == "foto") fotoPendente = p.a;
    else if (p.cmd == "busca") pesquisar(p.a);
    else if (p.cmd == "ip") usarServidor(p.a, PORTA_PADRAO);
    else if (p.cmd == "sair") sair = true;
    (void)seg; (void)primeiro;
    if (fim) { atual++; comecou = agora(); }
}

static void foto() {
    if (fotoPendente.empty()) return;
    tela::salvarFoto((string(PASTA) + "/" + fotoPendente + ".bmp").c_str());
    fotoPendente.clear();
}
#endif
}
