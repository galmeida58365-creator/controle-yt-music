"""Monta o SolarMusic para Windows e gera o instalador.

Uso:  ..\\..\\.venv\\Scripts\\python.exe construir.py [pasta das ferramentas]
A pasta das ferramentas (padrão D:\\ferramentas-pc) precisa ter:
  electron-45.8.2   (electron-v45.8.2-win32-x64.zip, do GitHub do Electron)
  nsis\\nsis-bundle  (nsis-bundle-3.13.tar.gz)
  rcedit            (rcedit-windows-2_0_0.zip), os dois de electron-userland/electron-builder-binaries
"""
import json
import os
import shutil
import subprocess
import sys

AQUI = os.path.dirname(os.path.abspath(__file__))
APP = os.path.dirname(AQUI)
FERR = sys.argv[1] if len(sys.argv) > 1 else r"D:\ferramentas-pc"
ELECTRON = os.path.join(FERR, "electron-45.8.2")
DIST = os.path.join(APP, "dist")
PASTA = os.path.join(DIST, "SolarMusic")
VERSAO = json.load(open(os.path.join(APP, "package.json"), encoding="utf-8"))["version"]
ARQUIVOS = ["package.json", "main.js", "player.js", "extras.js", "cor.js", "discord.js", "servidor.js", "pagina.html", "tema.css", "neon-extra.css",
            "ajustes.css", "icone.ico", "icone.png", "casca", "qrcode", "barra"]


def travar(exe):
    """Desliga no programa pronto os atalhos de desenvolvedor do Electron (rodar como Node, NODE_OPTIONS, --inspect),
    para outro programa não usar o SolarMusic para chegar no seu login."""
    dados = bytearray(open(exe, "rb").read())
    marca = b"dL7pKGdnNz796PbbjQWNKmHXBZaB9tsX"
    assert dados.count(marca) == 1, "marca dos fusíveis não encontrada"
    i = dados.index(marca) + len(marca)
    versao, quantos = dados[i], dados[i + 1]
    assert versao == 1 and quantos >= 4, (versao, quantos)
    for k in (0, 2, 3):          # RunAsNode, NODE_OPTIONS, --inspect
        assert dados[i + 2 + k] in b"01", dados[i + 2 + k]
        dados[i + 2 + k] = ord("0")
    open(exe, "wb").write(dados)


subprocess.run([sys.executable, "-X", "utf8", os.path.join(APP, "gerar_pagina.py")], check=True)
if os.path.isdir(PASTA):
    shutil.rmtree(PASTA)
os.makedirs(DIST, exist_ok=True)
shutil.copytree(ELECTRON, PASTA, ignore=shutil.ignore_patterns("default_app.asar", "electron.exe"))
for f in os.listdir(os.path.join(PASTA, "locales")):          # só português e inglês
    if f not in ("pt-BR.pak", "en-US.pak"):
        os.remove(os.path.join(PASTA, "locales", f))
exe = os.path.join(PASTA, "SolarMusic.exe")
shutil.copy2(os.path.join(ELECTRON, "electron.exe"), exe)
subprocess.run([os.path.join(FERR, "rcedit", "rcedit-x64.exe"), exe, "--set-icon", os.path.join(APP, "icone.ico"),
                "--set-file-version", VERSAO, "--set-product-version", VERSAO,
                "--set-version-string", "ProductName", "SolarMusic", "--set-version-string", "FileDescription", "SolarMusic",
                "--set-version-string", "CompanyName", "Projetinhos", "--set-version-string", "LegalCopyright", "Projetinhos",
                "--set-version-string", "OriginalFilename", "SolarMusic.exe", "--set-version-string", "InternalName", "SolarMusic"], check=True)
travar(exe)
destino = os.path.join(PASTA, "resources", "app")
os.makedirs(destino)
for nome in ARQUIVOS:
    o = os.path.join(APP, nome)
    (shutil.copytree if os.path.isdir(o) else shutil.copy2)(o, os.path.join(destino, nome))

# lista do que o desinstalador apaga
lista = os.path.join(DIST, "arquivos.nsh")
with open(lista, "w", encoding="utf-8") as f:
    for nome in sorted(os.listdir(PASTA)):
        if os.path.isfile(os.path.join(PASTA, nome)):
            f.write('  Delete "$INSTDIR\\%s"\n' % nome)
        else:
            assert nome in ("resources", "locales"), nome
saida = os.path.join(DIST, "SolarMusic-Instalador-%s.exe" % VERSAO)
nsis = os.path.join(FERR, "nsis", "nsis-bundle", "windows")
subprocess.run([os.path.join(nsis, "makensis.exe"), "/V2", "/INPUTCHARSET", "UTF8", "/DVERSAO=" + VERSAO, "/DPASTA=" + PASTA,
                "/DSAIDA=" + saida, "/DLISTA=" + lista, os.path.join(AQUI, "instalador.nsi")],
               check=True, env={**os.environ, "NSISDIR": nsis}, cwd=AQUI)
total = sum(os.path.getsize(os.path.join(r, x)) for r, _, fs in os.walk(PASTA) for x in fs)
print("programa: %.0f MB | instalador: %.0f MB -> %s" % (total / 1e6, os.path.getsize(saida) / 1e6, saida))
