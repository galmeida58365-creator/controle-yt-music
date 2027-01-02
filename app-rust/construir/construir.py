"""Monta o instalador do SolarMusic em Rust.

Antes: compilar com "cargo build --release" (veja o README).
Uso:   ..\\..\\.venv\\Scripts\\python.exe construir.py <pasta com solarmusic.exe> [pasta das ferramentas]
A pasta das ferramentas (padrão D:\\ferramentas-pc) precisa ter nsis\\nsis-bundle e rcedit, como no app-pc.
"""
import os
import re
import shutil
import subprocess
import sys

AQUI = os.path.dirname(os.path.abspath(__file__))
APP = os.path.dirname(AQUI)
ORIGEM = sys.argv[1]
FERR = sys.argv[2] if len(sys.argv) > 2 else r"D:\ferramentas-pc"
DIST = os.path.join(APP, "dist")
PASTA = os.path.join(DIST, "SolarMusicRust")
VERSAO = re.search(r'^version = "([^"]+)"', open(os.path.join(APP, "Cargo.toml"), encoding="utf-8").read(), re.M).group(1)

os.makedirs(PASTA, exist_ok=True)
exe = os.path.join(PASTA, "SolarMusicRust.exe")
shutil.copy2(os.path.join(ORIGEM, "solarmusic.exe"), exe)
shutil.copy2(os.path.join(APP, "dll", "WebView2Loader.dll"), PASTA)
shutil.copy2(os.path.join(APP, "LICENCAS.txt"), PASTA)
subprocess.run([os.path.join(FERR, "rcedit", "rcedit-x64.exe"), exe, "--set-icon", os.path.join(APP, "icone.ico"),
                "--set-file-version", VERSAO, "--set-product-version", VERSAO,
                "--set-version-string", "ProductName", "SolarMusic Rust", "--set-version-string", "FileDescription", "SolarMusic",
                "--set-version-string", "CompanyName", "Projetinhos", "--set-version-string", "LegalCopyright", "Projetinhos",
                "--set-version-string", "OriginalFilename", "SolarMusicRust.exe"], check=True)
assert sorted(os.listdir(PASTA)) == ["LICENCAS.txt", "SolarMusicRust.exe", "WebView2Loader.dll"], os.listdir(PASTA)
saida = os.path.join(DIST, "SolarMusic-Rust-Instalador-%s.exe" % VERSAO)
nsis = os.path.join(FERR, "nsis", "nsis-bundle", "windows")
subprocess.run([os.path.join(nsis, "makensis.exe"), "/V2", "/INPUTCHARSET", "UTF8", "/DVERSAO=" + VERSAO, "/DPASTA=" + PASTA,
                "/DSAIDA=" + saida, os.path.join(AQUI, "instalador.nsi")], check=True, env={**os.environ, "NSISDIR": nsis}, cwd=AQUI)
print("programa: %.1f MB | instalador: %.1f MB -> %s" % (sum(os.path.getsize(os.path.join(PASTA, f)) for f in os.listdir(PASTA)) / 1e6, os.path.getsize(saida) / 1e6, saida))
