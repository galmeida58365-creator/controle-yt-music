"""Junta num arquivo só as licenças das bibliotecas que vão dentro do programa (LICENCAS.txt)."""
import glob
import hashlib
import json
import os
import subprocess

APP = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
ALVO = "x86_64-pc-windows-gnu"
r = lambda *a: subprocess.run(["cargo", *a], cwd=APP, capture_output=True, text=True, encoding="utf-8", check=True).stdout
usadas = {tuple(l.split(" ")[:2]) for l in r("tree", "--target", ALVO, "-e", "normal", "--prefix", "none", "--format", "{p}").splitlines() if l.strip()}
textos, lista = {}, []
for p in sorted(json.loads(r("metadata", "--format-version", "1", "--filter-platform", ALVO))["packages"], key=lambda p: p["name"]):
    if (p["name"], "v" + p["version"]) not in usadas or p["name"] == "solarmusic":
        continue
    lista.append("%s %s | %s | %s" % (p["name"], p["version"], p["license"] or "ver o texto", p["repository"] or ""))
    pasta = os.path.dirname(p["manifest_path"])
    for f in sorted(x for m in ("LICEN*", "COPYING*", "NOTICE*", "licenses/*", "fonts/*.txt") for x in glob.glob(os.path.join(pasta, m)) if os.path.isfile(x)):
        t = open(f, encoding="utf-8", errors="replace").read().strip()
        textos.setdefault(hashlib.sha256(" ".join(t.split()).encode()).hexdigest(), (t, []))[1].append(p["name"])
with open(os.path.join(APP, "LICENCAS.txt"), "w", encoding="utf-8", newline="\n") as s:
    s.write("O SolarMusic em Rust usa estas bibliotecas de código aberto. Obrigado a quem fez!\n\n" + "\n".join(lista))
    s.write("\n\nWebView2Loader.dll: Copyright (C) Microsoft Corporation, do WebView2 SDK (https://www.nuget.org/packages/Microsoft.Web.WebView2).\n")
    for t, quem in textos.values():
        s.write("\n\n" + "=" * 90 + "\n" + ", ".join(sorted(set(quem))) + "\n" + "=" * 90 + "\n\n" + t + "\n")
print(len(lista), "bibliotecas,", len(textos), "textos")
