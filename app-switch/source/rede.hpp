// Conversa com o servidor.py do PC (HTTP simples pela rede local).
#pragma once
#include <atomic>
#include <string>

struct Resposta {
    int status = 0;          // 0 = não conectou
    std::string corpo;
    bool ok() const { return status >= 200 && status < 300; }
};

namespace rede {
    extern std::atomic<bool> saindo;             // faz qualquer espera terminar logo
    void definirServidor(const std::string& ip, int porta);
    Resposta get(const std::string& caminho, int limiteMs = 8000);
    Resposta post(const std::string& caminho, const std::string& json, int limiteMs = 8000);
    std::string codificar(const std::string& texto);   // pra colocar no endereço
    // Procura o servidor.py em toda a rede local. Devolve o IP ou "".
    std::string procurar(int porta, const std::string& ultimo, std::atomic<int>& progresso);
    std::string meuIp();
}
