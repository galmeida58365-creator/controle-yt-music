"""Copia para o app de PC a página do celular (que está dentro do servidor.py) e o tema Neon.
Rode de novo sempre que mudar um dos dois:  ..\\.venv\\Scripts\\python.exe gerar_pagina.py"""
import ast
import os

AQUI = os.path.dirname(os.path.abspath(__file__))
with open(os.path.join(AQUI, "..", "servidor.py"), encoding="utf-8") as f:
    arvore = ast.parse(f.read())
html = next(ast.literal_eval(n.value) for n in arvore.body
            if isinstance(n, ast.Assign) and n.targets[0].id == "HTML")
trocas = [
    ("se o iniciar_servidor.bat está rodando", "se o app está aberto no PC"),
    ("Login das playlists não configurado. No PC, rode o configurar_login.bat.", "Entre na sua conta do YouTube Music na janela do PC."),
    ("Confira se o login foi feito com a mesma conta do YouTube Music (rode o configurar_login.bat de novo para trocar).", "Confira qual conta está aberta na janela do PC."),
    # aqui o volume informado é confiável: só ignora por 3 s, enquanto a mudança chega no player
    ("if (volumeDesejado !== null) { vol = volumeDesejado; }", "if (volumeDesejado !== null && Date.now() < volumeAte) { vol = volumeDesejado; }"),
    ("volumeDesejado = parseInt(valor);", "volumeDesejado = parseInt(valor); volumeAte = Date.now() + 3000;"),
    ("var volumeDesejado = null;", "var volumeAte = 0, volumeDesejado = null;"),
]
for antes, depois in trocas:
    assert html.count(antes) == 1, antes
    html = html.replace(antes, depois)
html = html.strip() + "\n"
with open(os.path.join(AQUI, "pagina.html"), "w", encoding="utf-8", newline="\n") as f:
    f.write(html)
print("pagina.html:", len(html), "caracteres")

with open(os.path.join(AQUI, "..", "temas", "projetinhos-neon.css"), encoding="utf-8") as f:
    tema = f.read()
with open(os.path.join(AQUI, "tema.css"), "w", encoding="utf-8", newline="\n") as f:
    f.write(tema)
print("tema.css:", len(tema), "caracteres")
