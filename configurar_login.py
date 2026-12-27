"""Cria o login da conta Google (oauth.json) usado pela aba Listas (playlists).
Precisa do Client ID e Client Secret criados no Google Cloud (veja o README)."""
import json
import os
from ytmusicapi import setup_oauth

PASTA = os.path.dirname(os.path.abspath(__file__))
CLIENT_FILE = os.path.join(PASTA, "oauth_client.json")
AUTH_FILE = os.path.join(PASTA, "oauth.json")

print("=" * 60)
print("CONFIGURAR LOGIN DO YOUTUBE (playlists)")
print("=" * 60)

if os.path.exists(CLIENT_FILE):
    with open(CLIENT_FILE, encoding="utf-8") as f:
        cfg = json.load(f)
    print("Usando o Client ID salvo em oauth_client.json")
else:
    cfg = {
        "client_id": input("Cole o Client ID: ").strip(),
        "client_secret": input("Cole o Client Secret: ").strip(),
    }
    with open(CLIENT_FILE, "w", encoding="utf-8") as f:
        json.dump(cfg, f, indent=2)
    print("Salvo em oauth_client.json")

print()
print("Vai abrir uma pagina do Google. Entre na sua conta, digite o codigo")
print("que aparecer aqui e autorize. Depois volte aqui e aperte ENTER.")
print()
setup_oauth(cfg["client_id"], cfg["client_secret"], filepath=AUTH_FILE, open_browser=True)
print()

# O Google só manda "refresh_token_expires_in" quando o app está em MODO DE TESTE:
# nesse caso o login vence em 7 dias e as playlists param de aparecer.
try:
    with open(AUTH_FILE, encoding="utf-8") as f:
        tok = json.load(f)
    resta = tok.get("refresh_token_expires_in")
except Exception:
    resta = None

if resta:
    dias = round(int(resta) / 86400, 1)
    print("!" * 60)
    print("ATENCAO: o login foi salvo, mas ele VENCE em " + str(dias) + " dias.")
    print("Isso quer dizer que o app ainda esta em MODO DE TESTE no Google Cloud.")
    print("Faca o passo 7.2 do README (Publico-alvo > Publicar app) e")
    print("depois rode este configurar_login.bat de novo.")
    print("!" * 60)
else:
    print("Pronto! Login salvo em oauth.json (nao vence). Reinicie o servidor.")
