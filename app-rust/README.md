# SolarMusic em Rust

A mesma ideia do `app-pc`, com as telas, o servidor, as letras e o Discord escritos em Rust. O som vem do site oficial do
YouTube Music, aberto escondido no navegador que já vem no Windows (WebView2). Os anúncios, a conta e as regras são os do site.

| Arquivo | O que faz |
|---|---|
| `src/motor.rs` | a janela escondida com o site, e a ponte entre a página e o Rust |
| `pagina/*.js` | rodam dentro da página: player, fila, som e leitura das páginas |
| `src/app.rs` | o estado do app e os pedidos que demoram |
| `src/tela.rs`, `src/fotos.rs` | as telas (egui) e as capas |
| `src/servidor.rs` | a API do celular e do Nintendo Switch, com as mesmas rotas de sempre |
| `src/letras.rs`, `src/discord.rs`, `src/janela.rs` | letras, Discord e coisas do Windows |
| `src/roteiro.rs` | testes automáticos com fotos da janela (só na versão de desenvolvimento) |

**Compilar:** Rust 1.92 ou mais novo, `cargo build --release`, e deixar `dll/WebView2Loader.dll` ao lado do programa.
Depois, `construir/licencas.py` junta as licenças das bibliotecas e `construir/construir.py` monta o instalador.
