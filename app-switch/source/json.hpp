// Leitor de JSON pequeno: só o que o app precisa pra entender as respostas do servidor.
#pragma once
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <string>
#include <utility>
#include <vector>

struct Json {
    enum Tipo { Nulo, Bool, Num, Texto, Lista, Objeto };
    Tipo tipo = Nulo;
    bool b = false;
    double n = 0;
    std::string s;
    std::vector<Json> itens;
    std::vector<std::pair<std::string, Json>> campos;

    static const Json& vazio() { static const Json j; return j; }

    const Json& operator[](const char* nome) const {
        for (auto& c : campos) if (c.first == nome) return c.second;
        return vazio();
    }
    bool nulo() const { return tipo == Nulo; }
    std::string texto(const char* padrao = "") const {
        if (tipo == Texto) return s;
        if (tipo == Num) { char t[32]; snprintf(t, sizeof t, "%g", n); return t; }
        return padrao;
    }
    double num(double padrao = 0) const {
        if (tipo == Num) return n;
        if (tipo == Texto && !s.empty()) return atof(s.c_str());
        return padrao;
    }
    bool sim(bool padrao = false) const { return tipo == Bool ? b : padrao; }

    static Json ler(const std::string& t, bool* certo = nullptr) {
        const char* p = t.data();
        const char* fim = p + t.size();
        Json j;
        bool ok = valor(p, fim, j, 0);
        if (certo) *certo = ok;
        return ok ? j : Json();
    }

    // Texto pronto pra ir dentro de um JSON (com aspas)
    static std::string aspas(const std::string& t) {
        std::string r = "\"";
        for (unsigned char c : t) {
            if (c == '"' || c == '\\') { r += '\\'; r += (char)c; }
            else if (c < 0x20) { char u[8]; snprintf(u, sizeof u, "\\u%04x", c); r += u; }
            else r += (char)c;
        }
        return r + "\"";
    }

    static void utf8(std::string& r, unsigned c) {
        if (c < 0x80) r += (char)c;
        else if (c < 0x800) { r += (char)(0xC0 | c >> 6); r += (char)(0x80 | (c & 63)); }
        else if (c < 0x10000) { r += (char)(0xE0 | c >> 12); r += (char)(0x80 | (c >> 6 & 63)); r += (char)(0x80 | (c & 63)); }
        else { r += (char)(0xF0 | c >> 18); r += (char)(0x80 | (c >> 12 & 63)); r += (char)(0x80 | (c >> 6 & 63)); r += (char)(0x80 | (c & 63)); }
    }

private:
    static void espaco(const char*& p, const char* f) { while (p < f && (*p == ' ' || *p == '\n' || *p == '\r' || *p == '\t')) p++; }
    static bool hex4(const char*& p, const char* f, unsigned& v) {
        if (f - p < 4) return false;
        v = 0;
        for (int i = 0; i < 4; i++, p++) {
            char c = *p; v <<= 4;
            if (c >= '0' && c <= '9') v |= c - '0';
            else if (c >= 'a' && c <= 'f') v |= c - 'a' + 10;
            else if (c >= 'A' && c <= 'F') v |= c - 'A' + 10;
            else return false;
        }
        return true;
    }
    static bool str(const char*& p, const char* f, std::string& r) {
        if (p >= f || *p != '"') return false;
        p++;
        while (p < f && *p != '"') {
            if (*p != '\\') { r += *p++; continue; }
            if (++p >= f) return false;
            char c = *p++;
            switch (c) {
                case 'n': r += '\n'; break;
                case 't': r += '\t'; break;
                case 'r': break;
                case 'b': case 'f': break;
                case 'u': {
                    unsigned v, w;
                    if (!hex4(p, f, v)) return false;
                    if (v >= 0xD800 && v < 0xDC00 && f - p >= 6 && p[0] == '\\' && p[1] == 'u') {
                        p += 2;
                        if (!hex4(p, f, w)) return false;
                        v = 0x10000 + ((v - 0xD800) << 10) + ((w - 0xDC00) & 0x3FF);
                    }
                    utf8(r, v);
                    break;
                }
                default: r += c;
            }
        }
        if (p >= f) return false;
        p++;
        return true;
    }
    static bool valor(const char*& p, const char* f, Json& j, int nivel) {
        if (nivel > 40) return false;
        espaco(p, f);
        if (p >= f) return false;
        if (*p == '"') { j.tipo = Texto; return str(p, f, j.s); }
        if (*p == '{') {
            j.tipo = Objeto; p++; espaco(p, f);
            if (p < f && *p == '}') { p++; return true; }
            while (true) {
                std::string nome; espaco(p, f);
                if (!str(p, f, nome)) return false;
                espaco(p, f);
                if (p >= f || *p++ != ':') return false;
                j.campos.emplace_back(std::move(nome), Json());
                if (!valor(p, f, j.campos.back().second, nivel + 1)) return false;
                espaco(p, f);
                if (p >= f) return false;
                char c = *p++;
                if (c == '}') return true;
                if (c != ',') return false;
            }
        }
        if (*p == '[') {
            j.tipo = Lista; p++; espaco(p, f);
            if (p < f && *p == ']') { p++; return true; }
            while (true) {
                j.itens.emplace_back();
                if (!valor(p, f, j.itens.back(), nivel + 1)) return false;
                espaco(p, f);
                if (p >= f) return false;
                char c = *p++;
                if (c == ']') return true;
                if (c != ',') return false;
            }
        }
        size_t resta = f - p;
        if (resta >= 4 && !memcmp(p, "true", 4)) { j.tipo = Bool; j.b = true; p += 4; return true; }
        if (resta >= 5 && !memcmp(p, "false", 5)) { j.tipo = Bool; p += 5; return true; }
        if (resta >= 4 && !memcmp(p, "null", 4)) { p += 4; return true; }
        char* e = nullptr;
        j.n = strtod(p, &e);   // o texto vem de std::string, então termina em \0
        if (e == p || e > f) return false;
        j.tipo = Num; p = e;
        return true;
    }
};
