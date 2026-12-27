// Desenho: formas arredondadas, texto, ícones e capas.
#pragma once
#include <SDL.h>
#include <functional>
#include <string>
#include <vector>

struct Cor { Uint8 r, g, b, a = 255; };
struct Ret {
    float x, y, w, h;
    bool tem(float px, float py) const { return px >= x && px < x + w && py >= y && py < y + h; }
};

enum class Ic { Play, Pause, Prox, Ant, Aleatorio, Repetir, Som, Mudo, Fila, Listas, Buscar, Letra, Ajustes, Mais, Fechar, Voltar, Nota, Total };

namespace tela {
    constexpr int W = 1280, H = 720;
    bool iniciar();
    void fechar();
    void comecar();      // começo do quadro
    void mostrar();      // fim do quadro
    SDL_Renderer* sdl();

    void caixa(Ret r, Cor c);
    void redondo(Ret r, float raio, Cor c);
    void icone(Ic i, float cx, float cy, float tam, Cor c);

    float largura(const std::string& t, int tam, bool negrito = false);
    int alturaLinha(int tam);
    // maxW > 0 corta com "…"; alinhar: 0 esquerda, 1 centro, 2 direita
    void texto(const std::string& t, float x, float y, int tam, Cor c, bool negrito = false, float maxW = 0, int alinhar = 0);
    // Texto que corre pro lado quando não cabe
    void letreiro(const std::string& t, float x, float y, int tam, Cor c, bool negrito, float maxW);
    std::vector<std::string> quebrar(const std::string& t, int tam, float maxW);

    void recorte(const Ret* r);

    // Capas: pede em segundo plano e desenha quando chegar. false = ainda não tem.
    bool capa(const std::string& url, Ret r, float raio, Cor vazio);
    // Fundo borrado com a capa atual (troca com transição) e a cor de destaque tirada dela
    void fundo(const std::string& url);
    Cor destaque();
    bool salvarFoto(const char* caminho);
}
