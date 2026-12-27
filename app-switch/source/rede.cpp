#include "rede.hpp"
#include <algorithm>
#include <arpa/inet.h>
#include <cerrno>
#include <cstring>
#include <fcntl.h>
#include <mutex>
#include <netinet/in.h>
#include <poll.h>
#include <switch.h>
#include <sys/socket.h>
#include <unistd.h>
#include <vector>

namespace rede {
std::atomic<bool> saindo{false};
static std::mutex trava;
static std::string servIp;
static int servPorta = 5000;

static u64 agoraMs() { return armTicksToNs(armGetSystemTick()) / 1000000ULL; }

void definirServidor(const std::string& ip, int porta) {
    std::lock_guard<std::mutex> l(trava);
    servIp = ip; servPorta = porta;
}

// Espera o socket em pedaços de 100 ms, pra o app poder fechar sem travar
static bool esperar(int fd, short evento, u64 fim) {
    while (!saindo) {
        u64 a = agoraMs();
        if (a >= fim) return false;
        pollfd p{fd, evento, 0};
        int r = poll(&p, 1, (int)std::min<u64>(100, fim - a));
        if (r > 0) return true;
        if (r < 0 && errno != EINTR) return false;
    }
    return false;
}

static int abrir(const std::string& ip, int porta, bool& pronto) {
    pronto = false;
    int fd = socket(AF_INET, SOCK_STREAM, 0);
    if (fd < 0) return -1;
    int fl = fcntl(fd, F_GETFL, 0);
    fcntl(fd, F_SETFL, fl | O_NONBLOCK);
    sockaddr_in e{};
    e.sin_family = AF_INET;
    e.sin_port = htons(porta);
    if (inet_pton(AF_INET, ip.c_str(), &e.sin_addr) != 1) { close(fd); return -1; }
    if (connect(fd, (sockaddr*)&e, sizeof e) == 0) { pronto = true; return fd; }
    if (errno != EINPROGRESS && errno != EWOULDBLOCK) { close(fd); return -1; }
    return fd;
}

static bool conectou(int fd) {
    int erro = 0;
    socklen_t t = sizeof erro;
    return getsockopt(fd, SOL_SOCKET, SO_ERROR, &erro, &t) == 0 && erro == 0;
}

static std::string semChunks(const std::string& c) {
    std::string r;
    size_t p = 0;
    while (p < c.size()) {
        size_t q = c.find("\r\n", p);
        if (q == std::string::npos) break;
        size_t n = strtoul(c.c_str() + p, nullptr, 16);
        if (!n || q + 2 + n > c.size()) break;
        r.append(c, q + 2, n);
        p = q + 2 + n + 2;
    }
    return r;
}

static Resposta pedir(const std::string& ip, int porta, const std::string& metodo, const std::string& caminho,
                      const std::string& corpo, int limiteMs, int conexaoMs = 2500) {
    Resposta r;
    if (ip.empty()) return r;
    u64 inicio = agoraMs(), fim = inicio + limiteMs;
    bool pronto;
    int fd = abrir(ip, porta, pronto);
    if (fd < 0) return r;
    if (!pronto && (!esperar(fd, POLLOUT, std::min(fim, inicio + conexaoMs)) || !conectou(fd))) { close(fd); return r; }

    std::string req = metodo + " " + caminho + " HTTP/1.1\r\nHost: " + ip + ":" + std::to_string(porta) +
                      "\r\nUser-Agent: ControleYTMusic-Switch/1\r\nConnection: close\r\n";
    if (metodo == "POST") req += "Content-Type: application/json\r\nContent-Length: " + std::to_string(corpo.size()) + "\r\n";
    req += "\r\n" + corpo;

    size_t env = 0;
    while (env < req.size()) {
        ssize_t n = send(fd, req.data() + env, req.size() - env, 0);
        if (n > 0) { env += n; continue; }
        if (n < 0 && (errno == EAGAIN || errno == EWOULDBLOCK) && esperar(fd, POLLOUT, fim)) continue;
        close(fd); return r;
    }

    std::string d;
    std::vector<char> buf(16384);
    size_t cab = std::string::npos, tam = std::string::npos;
    bool chunked = false, completo = false;
    while (d.size() < 8u * 1024 * 1024) {
        ssize_t n = recv(fd, buf.data(), buf.size(), 0);
        if (n == 0) { completo = true; break; }
        if (n < 0) {
            if ((errno == EAGAIN || errno == EWOULDBLOCK) && esperar(fd, POLLIN, fim)) continue;
            break;
        }
        d.append(buf.data(), n);
        if (cab == std::string::npos && (cab = d.find("\r\n\r\n")) != std::string::npos) {
            std::string c = d.substr(0, cab);
            std::transform(c.begin(), c.end(), c.begin(), [](unsigned char x) { return tolower(x); });
            size_t p = c.find("\r\ncontent-length:");
            if (p != std::string::npos) tam = strtoul(c.c_str() + p + 17, nullptr, 10);
            chunked = c.find("transfer-encoding: chunked") != std::string::npos;
        }
        if (cab != std::string::npos && tam != std::string::npos && d.size() >= cab + 4 + tam) { completo = true; break; }
    }
    close(fd);
    if (cab == std::string::npos || !completo || d.size() < 12) return r;
    if (tam != std::string::npos && d.size() < cab + 4 + tam) return r;   // veio pela metade
    r.status = atoi(d.c_str() + 9);
    r.corpo = d.substr(cab + 4);
    if (chunked) r.corpo = semChunks(r.corpo);
    return r;
}

static void alvo(std::string& ip, int& porta) {
    std::lock_guard<std::mutex> l(trava);
    ip = servIp; porta = servPorta;
}

Resposta get(const std::string& caminho, int limiteMs) {
    std::string ip; int porta; alvo(ip, porta);
    return pedir(ip, porta, "GET", caminho, "", limiteMs);
}

Resposta post(const std::string& caminho, const std::string& json, int limiteMs) {
    std::string ip; int porta; alvo(ip, porta);
    return pedir(ip, porta, "POST", caminho, json, limiteMs);
}

std::string codificar(const std::string& t) {
    std::string r;
    char h[4];
    for (unsigned char c : t) {
        if (isalnum(c) || c == '-' || c == '_' || c == '.' || c == '~') r += (char)c;
        else { snprintf(h, sizeof h, "%%%02X", c); r += h; }
    }
    return r;
}

std::string meuIp() {
    u32 ip = 0;
    if (R_FAILED(nifmGetCurrentIpAddress(&ip)) || !ip) return "";
    in_addr a; a.s_addr = ip;
    char t[INET_ADDRSTRLEN];
    return inet_ntop(AF_INET, &a, t, sizeof t) ? t : "";
}

static bool ehServidor(const std::string& ip, int porta) {
    Resposta r = pedir(ip, porta, "GET", "/api/ping", "", 2500, 1200);
    return r.ok() && r.corpo.find("controle-yt-music") != std::string::npos;
}

std::string procurar(int porta, const std::string& ultimo, std::atomic<int>& progresso) {
    progresso = 0;
    if (!ultimo.empty() && ehServidor(ultimo, porta)) return ultimo;
    std::string eu = meuIp();
    size_t p = eu.rfind('.');
    if (p == std::string::npos) return "";
    std::string base = eu.substr(0, p + 1);

    const int LOTE = 24;
    for (int ini = 1; ini <= 254 && !saindo; ini += LOTE) {
        std::vector<pollfd> fds;
        std::vector<std::string> ips, abertos;
        for (int i = ini; i < ini + LOTE && i <= 254; i++) {
            std::string ip = base + std::to_string(i);
            bool pronto;
            int fd = abrir(ip, porta, pronto);
            if (fd < 0) continue;
            fds.push_back({fd, POLLOUT, 0});
            ips.push_back(ip);
        }
        u64 fim = agoraMs() + 450;
        size_t faltam = fds.size();
        while (faltam && !saindo) {
            u64 a = agoraMs();
            if (a >= fim) break;
            if (poll(fds.data(), fds.size(), (int)std::min<u64>(100, fim - a)) <= 0) continue;
            for (size_t k = 0; k < fds.size(); k++) {
                if (fds[k].fd < 0 || !fds[k].revents) continue;
                if (conectou(fds[k].fd) && !(fds[k].revents & (POLLERR | POLLNVAL))) abertos.push_back(ips[k]);
                close(fds[k].fd);
                fds[k].fd = -1;     // poll ignora os negativos
                faltam--;
            }
        }
        for (auto& f : fds) if (f.fd >= 0) close(f.fd);
        for (auto& ip : abertos) if (ehServidor(ip, porta)) return ip;
        progresso = std::min(100, (ini + LOTE) * 100 / 254);
    }
    return "";
}
}
