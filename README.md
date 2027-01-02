# Controle YT Music

Controle o **YouTube Music Desktop** do seu PC pelo celular ou pelo **Nintendo Switch**: play/pause, pular músicas, volume,
fila, busca, suas playlists e letras que aparecem sozinhas quando a música muda.

```
Celular (app ou navegador)  ──┐
                              ├─Wi-Fi──>  servidor.py (no PC)  ──>  YouTube Music Desktop (no PC)
Nintendo Switch (.nro)      ──┘
```

Tem **dois jeitos** de usar no PC:

| | [SolarMusic](#jeito-fácil-solarmusic) (recomendado) | [Servidor em Python](#jeito-clássico-servidor-em-python) |
|---|---|---|
| O que é | Um programa só, com o YouTube Music e o controle dentro | Usa o YouTube Music Desktop e uma janela de comando |
| Instalar | Um instalador `.exe` | Vários passos |
| Playlists | Direto da sua conta | Precisa de uma chave no Google Cloud |
| Letra | No PC, no celular e no Switch | No celular e no Switch |

O app do celular e o do Switch são os mesmos em todos. Só não dá para usar dois **ao mesmo tempo**.

> Funciona só no **Windows**, com o celular (ou o Switch) e o PC **na mesma rede Wi-Fi**.
> A música sempre toca no PC: o celular e o Switch são só o controle.

---

## Jeito fácil: SolarMusic

O YouTube Music numa janela própria, com:

- **letra ao lado**, que acompanha a música quando existe letra com tempo (clique numa linha para ir até ela);
- **controle pelo celular e pelo Nintendo Switch**, com QR code;
- **som do seu jeito**: equalizador, volume nivelado, velocidade, pular silêncios e visualizador;
- **timer para dormir**, vídeo numa janelinha, qualidade do vídeo e preferência pela versão só de música;
- visual **Neon**, que dá para desligar, ou a **cor do álbum** que está tocando;
- notificação da próxima música e botões na barra de tarefas;
- **presença no Discord**, mostrando o que você está ouvindo;
- **ícone perto do relógio**: fechar a janela não para a música.

### Duas versões: escolha uma

| | **SolarMusic Rust** (nova, mais leve) | **SolarMusic** (a primeira) |
|---|---|---|
| Instalador | 3 MB, `SolarMusic-Rust-Instalador` | 109 MB, `SolarMusic-Instalador` ([na v2.1](https://github.com/galmeida58365-creator/controle-yt-music/releases/tag/v2.1)) |
| Memória em uso tocando¹ | cerca de 300 MB | cerca de 830 MB |
| Telas | próprias, feitas em Rust | o site do YouTube Music |
| Ainda não tem | aviso da próxima música, relógio, vídeo na janelinha, qualidade do vídeo e botões na barra de tarefas | |

¹ Medido num PC só, com a mesma música, por menos de um minuto. O seu número pode ser outro.

Nas duas, o som vem do site oficial do YouTube Music. Na versão em Rust, ele fica aberto escondido, no navegador que já vem no
Windows (WebView2). As duas podem ficar instaladas, mas abra uma de cada vez. Na primeira vez, a versão em Rust já traz as letras que
você salvou na outra.

### Instalar

1. Baixe o **`SolarMusic-Rust-Instalador`** na aba **Releases** deste repositório e abra.
   O Windows pode mostrar **"O Windows protegeu o computador"**, porque o instalador não tem assinatura paga.
   Se você baixou daqui, clique em **Mais informações → Executar assim mesmo**.
2. Abra o SolarMusic e entre na sua conta do Google, como no site. Na versão em Rust, clique em **Entrar na conta**.
3. Se o Windows perguntar do **Firewall**, clique em **Permitir**.
4. Na barra da direita, clique em **Celular** e aponte a câmera para o QR code.
   A câmera abre o controle no navegador. No **app Android**, toque em **Escanear QR code**, e ele já conecta.
   Para usar os apps, veja o [app Android](#passo-6-abrir-no-celular) e o [Nintendo Switch](#passo-6b-opcional-usar-no-nintendo-switch).

Pronto: não precisa de nenhum outro passo abaixo.

- **Sair de vez:** clique com o botão direito no ícone perto do relógio → **Sair**.
- **Abrir junto com o Windows:** ligue em **Ajustes**, na barra da direita.
- **Mostrar no Discord:** também em **Ajustes**. O Discord precisa estar aberto no mesmo PC. Pausou, some do perfil.
- **Usava o servidor antigo?** Feche a janela do `iniciar_servidor.bat` antes.

> O SolarMusic é um projeto independente, sem ligação com o YouTube ou o Google. Ele abre o site oficial do YouTube Music,
> com os anúncios e as regras da sua conta, e não baixa músicas.

---

## Jeito clássico: servidor em Python

### O que você vai precisar

- Um PC com Windows
- Um celular Android (ou qualquer celular com navegador)
- Opcional: um Nintendo Switch **já desbloqueado**, com o hbmenu
- Todos conectados no **mesmo Wi-Fi**
- Uns 15 minutos (mais uns 10 se quiser a aba de playlists)

---

## Passo 1: Instalar o YouTube Music Desktop

1. Baixe o instalador em **https://github.com/th-ch/youtube-music/releases**
   (pegue o arquivo `YouTube-Music-Setup-x.x.x.exe` da versão mais recente).
2. Instale, abra e entre na sua conta do YouTube.

## Passo 2: Ligar a API do YouTube Music

O servidor conversa com o YouTube Music por um plugin que vem desligado.

1. No YouTube Music Desktop, abra o menu **Plugins** (no topo da janela).
2. Ative **API Server**.
3. No mesmo menu, entre nas opções do **API Server** e confira:
   - **Port**: `26538`
   - Na opção de autorização: **Não autorizar**

   ⚠️ Sem o "Não autorizar", o servidor não consegue controlar o player.

## Passo 3: Instalar o Python

1. Baixe em **https://www.python.org/downloads/** (versão 3.10 ou mais nova).
2. Na primeira tela do instalador, **marque a caixa "Add python.exe to PATH"** e clique em *Install Now*.

## Passo 4: Baixar este projeto

- Na página do projeto no GitHub, clique em **Code → Download ZIP** e extraia numa pasta
  (ex.: `Documentos\controle-yt-music`).
- Ou, se você usa git: `git clone <link do repositório>`.

## Passo 5: Rodar o servidor

1. Deixe o **YouTube Music Desktop aberto**.
2. Dê dois cliques em **`iniciar_servidor.bat`**.
   - Na **primeira vez** ele instala as bibliotecas sozinho (demora 1–2 minutos).
3. Se o Windows perguntar sobre o **Firewall**, marque **Redes privadas** e clique em **Permitir acesso**.
4. Na janela preta vai aparecer algo assim:

   ```
   No app do celular, use o endereco:  192.168.0.15:5000
   ```

   Anote esse endereço. **Deixe essa janela aberta** enquanto usar o controle.

## Passo 6: Abrir no celular

**Opção A, pelo app (recomendado)**

1. Instale o APK no celular (veja a aba **Releases** deste repositório, ou compile, veja abaixo).
   O Android pode pedir para permitir "instalar apps de fontes desconhecidas".
2. Abra o app:
   - **Com o SolarMusic:** toque em **Escanear QR code** e aponte para o código da aba **Celular**, no PC.
   - **Com o servidor em Python:** digite o endereço que apareceu no Passo 5 (ex.: `192.168.0.15:5000`).

**Opção B, pelo navegador**

Abra o Chrome do celular e acesse `http://192.168.0.15:5000` (com o seu endereço).
Dica: no menu do Chrome, *Adicionar à tela inicial* para virar um "atalho de app".

Pronto! A aba **Player**, **Buscar**, **Fila**, **Letra** e **Volume** já funcionam.
A aba **Listas** (suas playlists) precisa do passo opcional abaixo.

> Já tinha o app instalado e o Android diz **"App não instalado"** ao atualizar?
> O APK novo foi gerado em outro PC (assinatura diferente). Desinstale o app antigo,
> instale o novo e digite o endereço do PC de novo.

---

## Passo 6B (opcional): Usar no Nintendo Switch

É um app próprio para o Switch, com botões e toque na tela. Precisa de um console **já desbloqueado**, que abra o hbmenu.

1. Pegue o `ControleYTMusic.nro` (veja a aba **Releases** deste repositório, ou compile, veja abaixo).
2. Copie para a pasta **`switch`** do cartão SD. Fica assim: `sd:/switch/ControleYTMusic.nro`.
3. No PC, deixe o `iniciar_servidor.bat` aberto (Passo 5).
4. No Switch, no mesmo Wi-Fi, abra o hbmenu e escolha **Controle YT Music**.

O app **procura o PC sozinho** na rede e guarda o endereço. Se o IP do PC mudar, ele procura de novo.
Se não achar, aperte **Y** (ou toque em **Digitar endereço**) e digite o endereço do Passo 5.

| Botão | O que faz |
|---|---|
| **A** | Play/pausa no Player; escolher nas outras abas |
| **B** | Voltar (playlists) ou nova busca |
| **X** | Play/pausa em qualquer aba |
| **Y** | Aleatório no Player; pôr na fila na busca e nas playlists; tirar da fila na aba Fila |
| **L / R** | Música anterior / próxima |
| **ZL / ZR** | Trocar de aba |
| **↑ ↓** | Volume no Player; andar nas listas e na letra |
| **← →** | Voltar / avançar 10 segundos no Player |
| **−** | Repetir no Player |
| **Analógico direito** | Rolar as listas e a letra |
| **+** | Sair do app |

No modo portátil, tudo também funciona **por toque**: botões, barras de tempo e volume, e rolar as listas com o dedo.
Em **Ajustes** dá para trocar o PC e escolher se a tela fica sempre ligada.

> Para colar a letra de uma música, use o celular. A letra salva aparece no Switch também.

---

## Como funciona a aba Letra

Com a aba **Letra** aberta, a letra aparece **sozinha** toda vez que a música muda. O servidor procura nesta ordem:

1. **Letra salva por você** (veja abaixo)
2. **YouTube Music**
3. **[LRCLIB](https://lrclib.net)** (base de letras aberta e gratuita)

Embaixo da letra sempre aparece o botão **Ver no Letras.com**, que leva direto para a página da música lá.
No app, o Letras.com abre numa janela **dentro do próprio app**. Para sair, toque em **✕ Fechar** ou no botão voltar do celular.

**A música não tem letra?** Faça isso uma vez:

1. Toque em **Ver no Letras.com** e copie a letra.
2. Feche a janela e toque em **Colar letra**.
3. Cole e toque em **Salvar**.

Pronto: da próxima vez que a música tocar, a letra aparece sozinha (no áudio, no clipe e na versão ao vivo).
Para corrigir ou apagar, toque em **Editar letra**.

> O Letras.com não deixa outros programas copiarem as letras sozinhos, por isso esse passo é manual.
> As letras que você salva ficam só no seu PC, no arquivo `letras_salvas.json`.

---

## Passo 7 (opcional): Ativar a aba de playlists

Para ler as **suas** playlists, o servidor precisa de permissão da sua conta Google.
Isso é feito pela API oficial do YouTube, que é gratuita, mas exige criar uma "chave" sua.

### 7.1 Criar a chave no Google Cloud

1. Acesse **https://console.cloud.google.com/** e entre com sua conta Google.
2. No topo, clique no seletor de projetos → **Novo projeto** → dê um nome (ex.: `controle-yt-music`) → **Criar**.
   Confirme que o projeto novo está selecionado.
3. Menu ☰ → **APIs e serviços → Biblioteca** → pesquise **YouTube Data API v3** → **Ativar**.

   ⚠️ **Não pule este item!** É o erro mais comum: sem a API ativada, o login funciona,
   mas a aba Listas não mostra nenhuma playlist. Confira se o botão mudou para **Gerenciar**
   (isso quer dizer que ativou). Depois de ativar, pode levar alguns minutos para funcionar.
4. Menu ☰ → **APIs e serviços → Tela de consentimento OAuth** (ou *Google Auth Platform*):
   - Tipo de usuário: **Externo**.
   - Preencha o nome do app e seu e-mail (o resto pode deixar em branco) e salve.
   - Em **Público-alvo / Usuários de teste**, adicione **o seu próprio e-mail**.
5. Menu ☰ → **APIs e serviços → Credenciais → Criar credenciais → ID do cliente OAuth**:
   - Tipo de aplicativo: **TVs e dispositivos de entrada limitada**.
   - Clique em **Criar** e copie o **ID do cliente** e a **Chave secreta do cliente**.

### 7.2 Publicar o app (senão o login expira a cada 7 dias)

Enquanto o projeto do Google estiver em **modo de teste**, o Google derruba o login a cada **7 dias**.
Para publicar, o Google pede uma página inicial e uma política de privacidade. Você pode usar as deste projeto:

1. Menu ☰ → **Google Auth Platform → Branding** (ou *Tela de consentimento OAuth*):
   - **Página inicial do aplicativo:** `https://galmeida58365-creator.github.io/controle-yt-music/`
   - **Link da Política de Privacidade:** `https://galmeida58365-creator.github.io/controle-yt-music/PRIVACIDADE.html`
   - **Domínios autorizados → Adicionar domínio:** `galmeida58365-creator.github.io`
   - Evite "YouTube" ou "Google" no **Nome do app** (ex.: use `Controle de Musica`). Clique em **Salvar**.
2. Menu ☰ → **Google Auth Platform → Público-alvo** → **Publicar app** → **Confirmar**.
   O status deve mudar de *Testando* para **Em produção**. Não precisa enviar para verificação.

> ⚠️ **Publicou depois de fazer o login? Faça o login de novo (passo 7.3).**
> Publicar o app **não conserta** o login que já existe: ele foi criado em modo de teste e continua vencendo
> 7 dias depois de feito, mesmo com o app "Em produção". Só um login feito **depois** de publicar não vence.

### 7.3 Fazer o login

1. Dê dois cliques em **`configurar_login.bat`**.
2. Cole o **ID do cliente** e a **Chave secreta** quando pedir.
3. Vai abrir uma página do Google: entre na sua conta, digite o código que aparece na janela preta e autorize.
   Se aparecer *"O Google não verificou este app"*, clique em **Avançado → Acessar (não seguro)**.
   O "app" é você mesmo, então é seguro.
4. Volte na janela preta e aperte **Enter**.
5. Confira a última mensagem:
   - **"Pronto! Login salvo em oauth.json (nao vence)"** → tudo certo.
   - **"ATENCAO: o login foi salvo, mas ele VENCE em 7 dias"** → o app ainda está em modo de teste.
     Faça o passo 7.2 e rode o `configurar_login.bat` de novo.
6. Feche e abra de novo o `iniciar_servidor.bat`.

> Ao abrir, o servidor também avisa na janela preta se o login das playlists **vence** ou **já venceu**, com a data.

> 🔒 Os arquivos `oauth.json` e `oauth_client.json` são o seu login. **Não compartilhe.**
> Eles já estão no `.gitignore` e não vão para o GitHub.

---

## Bônus: tema "Projetinhos Neon" para o YouTube Music Desktop

Na pasta [`temas/`](temas/) tem o **`projetinhos-neon.css`**: fundo azul-marinho com luzes animadas, vidro fosco,
capas arredondadas e barra de progresso em degradê azul→ciano.

1. No YouTube Music Desktop: **Opções → Ajustes visuais → Temas** → importe o `projetinhos-neon.css`.
   (Se já tiver outro tema ativo, remova antes. Dois temas juntos brigam entre si.)
2. Feche o app por completo (ícone perto do relógio → Sair) e abra de novo.

Para mudar as cores, edite as variáveis no topo do arquivo (seção **"CORES (mude aqui)"**).

---

## Problemas comuns

| Problema | O que fazer |
|---|---|
| SolarMusic: "O controle pelo celular não ligou" | O `iniciar_servidor.bat` ou outro programa está usando a porta 5000. Feche ele, saia do SolarMusic pelo ícone perto do relógio e abra de novo. |
| SolarMusic: o Google recusa o login ("navegador não seguro") | Tente de novo em alguns minutos. Depois que entra, o login fica salvo. |
| Switch: "Sem conexão com o PC" | O mais comum é o SolarMusic (ou o `iniciar_servidor.bat`) estar **fechado** no PC. Abra e aperte **A** (Procurar). Confira também se os dois estão no mesmo Wi-Fi. |
| Switch: não acha o PC, mas o celular conecta | O servidor pode ser uma versão antiga, sem as rotas do Switch. Atualize o `servidor.py`, feche o servidor e abra de novo. |
| Switch: o app fecha sozinho ou trava | Pelo Álbum, os apps têm menos memória. Abra o hbmenu **segurando R ao iniciar um jogo** e tente de novo. |
| "Aviso de Segurança" ao abrir o `.bat` | É normal em arquivo que veio de ZIP baixado. Clique em **Executar** (desmarque *Sempre perguntar* para não aparecer mais). |
| O app não conecta / tela branca | Confira se o `iniciar_servidor.bat` está aberto e se o celular está no **mesmo Wi-Fi**. |
| Conectava e parou de conectar | O IP do PC mudou. No app, toque em **Escanear QR code** de novo, ou veja o endereço novo na janela do servidor e digite. |
| Não conecta nunca | Firewall: no Windows, a rede Wi-Fi tem que estar como **Rede privada** (*Configurações → Rede e Internet → Wi-Fi → propriedades*). Teste também abrir `http://IP:5000` no navegador do celular. |
| Aviso "O YouTube Music não respondeu" | O YouTube Music Desktop está fechado ou o plugin **API Server** está desligado (Passo 2). |
| Botões não fazem nada | No plugin API Server, a opção de autorização precisa estar em **Não autorizar**. |
| "Python não encontrado" | Reinstale o Python marcando **Add python.exe to PATH**. |
| Aba Listas não mostra as playlists | Leia a mensagem que aparece na aba: ela diz o motivo. O mais comum é a **YouTube Data API v3** não estar ativada (passo 7.1, item 3). |
| Aba Listas diz "login expirado" | Rode o `configurar_login.bat` de novo. Se isso acontece **toda semana**, o app ainda está em modo de teste: faça o passo 7.2. |
| Playlists pararam "do nada", mesmo com o app publicado | O login foi feito **antes** de publicar e venceu 7 dias depois. A aba Listas e a janela do servidor mostram a data. Rode o `configurar_login.bat` de novo (passo 7.3). |
| Pasta do projeto dentro do **OneDrive** e o login some às vezes | O OneDrive pode deixar os arquivos "só na nuvem" e o servidor não consegue lê-los. Clique com o botão direito na pasta do projeto → **Sempre manter neste dispositivo** (ou deixe o projeto fora do OneDrive). |
| Volume no app diferente do PC | Limitação da API do YouTube Music: o app mostra o último volume escolhido nele. |
| App Android: "O leitor ainda não está pronto" | O leitor de QR é do Google e baixa sozinho na primeira vez. Confira a internet e tente de novo em um minuto, ou digite o endereço. |
| O Discord não mostra a música | Ligue em **Ajustes → Mostrar no Discord** e, no Discord, em **Configurações → Privacidade da atividade**, permita mostrar a atividade. Precisa ser o Discord instalado no PC, não o do navegador. |
| "App não instalado" ao atualizar o app | O APK novo tem outra assinatura. Desinstale o app antigo e instale o novo. |
| A letra não aparece | Nem toda música tem letra nas fontes automáticas. Use **Ver no Letras.com** → **Colar letra** (veja *Como funciona a aba Letra*). |
| O botão diz "Copiar link do Letras.com" | Você está com o app antigo, que não sabe abrir o site dentro dele. Atualize o app (veja a aba **Releases**). |
| Mudei o `servidor.py` e nada mudou | Confira se o `iniciar_servidor.bat` aberto é o **desta** pasta (pode ter outro rodando de uma cópia antiga). Feche todos e abra de novo. |

---

## Para desenvolvedores

| Arquivo | Pra que serve |
|---|---|
| `servidor.py` | Servidor Flask + a tela de controle (o HTML está dentro do arquivo). |
| `iniciar_servidor.bat` | Cria o `.venv` na primeira vez e inicia o servidor. |
| `configurar_login.py` / `.bat` | Cria o `oauth.json` (login das playlists) e avisa se o login vai vencer. |
| `app-android/` | App Android (Java): abre a tela do servidor, guarda o IP do PC e mostra o Letras.com numa janela própria. |
| `app-pc/` | SolarMusic (Electron). `main.js` cuida da janela, `player.js` roda dentro da página, `servidor.js` tem as mesmas rotas do `servidor.py` e `casca/` é a barra lateral com o painel de letra. |
| `app-rust/` | SolarMusic em Rust, com as telas em egui e o som pelo WebView2. Como compilar: [`app-rust/README.md`](app-rust/README.md). |
| `app-switch/` | App do Nintendo Switch (C++ com SDL2 e libnx). Conversa com o SolarMusic ou com o `servidor.py`. |
| `letras_salvas.json` | Criado sozinho quando você salva uma letra. Fica só no seu PC (está no `.gitignore`). |

- Mudou o `servidor.py`? É só reiniciar o servidor; **não precisa recompilar o app**.
- **Compilar o APK**: abra a pasta `app-android` no Android Studio →
  menu **Build → Generate App Bundles or APKs → Generate APKs**. O arquivo sai como `app-debug.apk`.
- **Compilar sem o Android Studio**: precisa do Java 17, do SDK do Android 34 (`platforms;android-34` e `build-tools;34.0.0`)
  e do Gradle 8.9. Com `JAVA_HOME` e `ANDROID_HOME` configurados, rode dentro de `app-android`:
  ```
  gradle assembleDebug
  ```
  O APK sai em `app-android\app\build\outputs\apk\debug\app-debug.apk`.
- **Rodar o SolarMusic pelo código**: baixe o [Electron](https://github.com/electron/electron/releases) 45.8.2 (`win32-x64.zip`),
  extraia e rode `electron.exe <pasta app-pc>`. Não precisa de `npm install`.
- **Gerar o instalador**: `app-pc/construir/construir.py` (o começo do arquivo diz quais ferramentas ele usa). Sai em `app-pc/dist`.
- A página do celular fica no `servidor.py` e o tema em `temas/`. Mudou um deles? Rode `app-pc/gerar_pagina.py` para levar ao SolarMusic.
- **Compilar o .NRO do Switch**: instale o [devkitPro](https://devkitpro.org/wiki/Getting_Started) com os pacotes
  `switch-dev`, `switch-sdl2` e `switch-sdl2_ttf`. No terminal do devkitPro (MSYS2), rode dentro de `app-switch`:
  ```
  make
  ```
  Sai o `ControleYTMusic.nro` na mesma pasta. Com `make TESTE=1` ele segue um roteiro de botões e toques
  (`source/teste.hpp`) e tira fotos da tela; rode `make clean` antes de trocar de um modo para o outro.
- Rotas do Switch: `GET /api/ping` (achar o PC na rede), `GET /api/shuffle` e `GET /api/capa?u=<url>&t=<tamanho>`.
  A última repassa a capa por HTTP, porque o app do Switch não abre `https`; ela só aceita endereços de imagem do Google/YouTube.
- O app do Android se identifica para o servidor com `ControleYTMusic/2` no User-Agent. Sem isso (app antigo), a página troca
  o link do Letras.com por "Copiar link", porque o app antigo abriria o site no lugar do controle e a pessoa ficava presa.
- Rotas de letra: `GET /api/lyrics` (letra da música atual) e `POST /api/lyrics-save`
  (`{videoId, title, artist, lyrics}`; `lyrics` vazio apaga a letra salva).
- Login que vence: o Google só manda `refresh_token_expires_in` no token quando o app está em modo de teste.
  O `configurar_login.py` e o servidor (`vencimento_login()`) usam esse campo para avisar a data em que o login vence.
- Servidor sem o `.bat`:
  ```
  python -m venv .venv
  .venv\Scripts\pip install -r requirements.txt
  .venv\Scripts\python servidor.py
  ```
