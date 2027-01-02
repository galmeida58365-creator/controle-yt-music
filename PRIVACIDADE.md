# Política de Privacidade: Controle de Musica

*Última atualização: 2 de janeiro de 2027*

O **Controle de Musica** (projeto [controle-yt-music](https://github.com/galmeida58365-creator/controle-yt-music)) é um programa de código aberto que cada pessoa roda **no próprio computador** para controlar o YouTube Music Desktop pelo celular ou pelo Nintendo Switch. O **SolarMusic** é a versão em um programa só.

## Quais dados o app acessa
Quando você ativa a aba de playlists, o app pede permissão à sua conta Google (escopo `https://www.googleapis.com/auth/youtube`) **apenas para listar as suas playlists e as músicas delas**, usando a API oficial do YouTube (YouTube Data API v3). O app não publica, altera ou apaga nada na sua conta.

## Onde os dados ficam
- O login (token de acesso) fica salvo **somente no seu computador**, no arquivo `oauth.json`, dentro da pasta do programa.
- As informações das playlists são mostradas na tela do seu celular ou do seu Nintendo Switch, que se conectam direto ao seu PC pela sua rede Wi-Fi.
- **Nenhum dado é enviado para servidores do desenvolvedor.** Não existe servidor central: cada pessoa roda a sua própria cópia.
- Os dados da sua conta Google (login e playlists) **não são enviados a terceiros**.
- O app não usa cookies de rastreamento, anúncios ou análise de uso.

## SolarMusic (programa de PC)
- Abre o site oficial do YouTube Music. O login é feito na página do próprio Google, e o programa **não vê nem guarda a sua senha**.
- A sessão (cookies do site) fica **somente no seu computador**, na pasta `%APPDATA%\SolarMusic` (ou `%LOCALAPPDATA%\SolarMusicRust`, na versão em Rust), como em um navegador. O que o site do YouTube Music coleta segue a política do Google.
- O controle pelo celular e pelo Switch funciona só na sua rede. Quem estiver no mesmo Wi-Fi e souber o endereço também consegue controlar a música e ver os nomes das suas playlists.
- **Discord (desligado por padrão):** se você ligar, o nome da música, o artista, a capa, o tempo e um link da música vão para o Discord aberto no seu PC, e quem vê o seu perfil vê isso também. Desligou, sai do perfil.
- O QR code só tem o endereço do seu PC na rede de casa. No app Android, quem lê o código é o leitor do Google, e o app não usa a câmera diretamente.
- Para apagar tudo, saia da conta dentro do programa ou responda **Sim** quando o desinstalador perguntar sobre os seus dados.

## Letras das músicas
Para mostrar a letra, o programa no seu computador envia **apenas o nome da música e do artista que estão tocando**
(sem nenhum dado da sua conta) para:
- o [LRCLIB](https://lrclib.net), uma base de letras aberta, para buscar a letra;
- a busca do [Letras.com](https://www.letras.mus.br), para achar o link da página da música.

Ao tocar em **Ver no Letras.com**, a página do site abre dentro do app e segue a política de privacidade do próprio Letras.com.
As letras que você cola e salva ficam **somente no seu computador**, no arquivo `letras_salvas.json`.

## Como remover o acesso
- Apague o arquivo `oauth.json` da pasta do programa; e/ou
- Revogue o acesso em [myaccount.google.com/permissions](https://myaccount.google.com/permissions).

## Uso dos dados do Google
O uso de informações recebidas das APIs do Google segue a [Política de Dados do Usuário dos Serviços de API do Google](https://developers.google.com/terms/api-services-user-data-policy), incluindo os requisitos de Uso Limitado.

## Contato
Dúvidas: abra uma *issue* em [github.com/galmeida58365-creator/controle-yt-music/issues](https://github.com/galmeida58365-creator/controle-yt-music/issues).
