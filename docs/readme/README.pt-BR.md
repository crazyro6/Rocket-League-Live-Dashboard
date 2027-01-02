<div align="center">

<img src="../../public/logo.svg" width="96" height="96" alt="">

# RL Match Pulse

**Sua partida de Rocket League na outra tela: o placar, o rank de todos e o seu MMR, ao vivo.**

<!-- languages -->
[English](../../README.md) · [Español](README.es.md) · **Português** · [Français](README.fr.md) · [Deutsch](README.de.md)

[![Última versão](https://img.shields.io/github/v/release/crazyro6/rl-match-pulse?label=vers%C3%A3o&color=2f80ed)](https://github.com/crazyro6/rl-match-pulse/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/crazyro6/rl-match-pulse/total?color=2ea44f)](https://github.com/crazyro6/rl-match-pulse/releases)
[![Windows 10 | 11](https://img.shields.io/badge/Windows-10%20%7C%2011-0078D4)](#instalação)
[![Licença MIT](https://img.shields.io/badge/licen%C3%A7a-MIT-lightgrey)](../../LICENSE)

[![Baixar para Windows](https://img.shields.io/badge/Baixar_para_Windows-2f80ed?style=for-the-badge)](https://github.com/crazyro6/rl-match-pulse/releases/latest/download/RL-Match-Pulse-setup.exe)

[Site e demo](https://roypara.com/en/pulse/) · [Notas das versões](https://github.com/crazyro6/rl-match-pulse/releases) · [Relatar um problema](https://github.com/crazyro6/rl-match-pulse/issues/new/choose)

</div>

App gratuito para Windows. A interface está em **inglês e espanhol**; os nomes de menus abaixo são os
da versão em inglês.

![Uma partida 2v2 ao vivo](../../.github/capturas/partida.png)

## O que faz

**Partida**
- Placar, relógio e eventos (gols, defesas, demolições…) em tempo real.
- Rank, divisão e MMR de cada jogador em 1v1, 2v2 e 3v3, com os totais da carreira.
- O boost do seu time. O do adversário não aparece: o jogo não envia esse dado enquanto você joga.
- Painel da sessão: MMR ganho ou perdido, vitórias e derrotas, sequência e médias.

**Perfil**
- Totais e médias da carreira; rank, MMR, partidas da temporada e sequência em cada modo; recompensas
  da temporada, seu MMR ao longo do tempo e suas últimas partidas.
- Também o de qualquer outro jogador: procure pelo nome ou clique em **Profile** no cartão dele. Você
  pode adicionar aos favoritos quem consulta com frequência.
- O app detecta quem você é pelas suas partidas. Dá para escolher outro em **Settings → Profile**.

**Histórico**
- Todas as suas partidas, agrupadas em sessões, com gráficos de MMR e tempo jogado por período e modo.
- Uma sessão termina após 2 horas sem jogar (configurável) ou ao clicar em **New**.
- **Settings → General** exporta e importa tudo, para você mudar de PC.

**Overlay**
- Seus dados por cima do jogo: um overlay pequeno e um completo, que aparecem a cada gol e somem quando
  o jogo recomeça. Cada um tem seu atalho (**Alt + P** e **Alt + O**, configuráveis).
- Você pode deixá-los sempre visíveis. Ao ativar isso, o app informa o custo e pede confirmação.
- Em **Settings → Overlay** você arrasta os elementos sobre uma captura do jogo e escolhe o que cada um
  mostra, o tamanho e a opacidade.
- Vem desligado. O jogo precisa estar em modo sem bordas.
- Enquanto há algo visível por cima, o jogo fica um pouco menos fluido. Escondido, não.

**Em segundo plano**
- Ao fechar a janela, o app fica perto do relógio e continua registrando suas partidas. Para sair,
  clique com o botão direito no ícone e em **Quit**.
- Avisa quando há versão nova e atualiza sozinho se você clicar em **Update**.

| Perfil | Histórico |
|---|---|
| ![Aba Perfil](../../.github/capturas/perfil.png) | ![Aba Histórico](../../.github/capturas/historial.png) |

## Instalação

Você precisa do Windows 10 ou 11.

1. Baixe o instalador e abra. Ele não é assinado, então o Windows vai avisar: **Mais informações →
   Executar assim mesmo**.
2. Com o Rocket League fechado, edite `TAGame\Config\DefaultStatsAPI.ini` na pasta onde o jogo está
   instalado e troque `PacketSendRate=0` por `PacketSendRate=30`. Deixe o resto como está.
3. Abra o jogo e entre em uma partida. O app se conecta sozinho.

Para testar sem o jogo: **Settings → About → Demo mode**.

### Se algo não funcionar

| O que acontece | O que fazer |
|---|---|
| Não conecta, ou o painel trava | O jogo guarda uma cópia das configurações em `Documentos\My Games\Rocket League\TAGame\Config\TAStatsAPI.ini`. Com o jogo fechado, confira se lá também está `PacketSendRate=30` e se `Port` é o mesmo de **Settings → Game connection** (49123). |
| Um jogador aparece como “No rank data” | O Prime não o encontra. No Switch isso é normal. |
| O app acha que você é outro jogador | Clique em **This is me** no seu cartão. |
| Seu MMR está cinza e diz “Pending” | Ainda não conta a última partida: o jogo leva cerca de um minuto para atualizar. Partidas casuais não mudam o MMR. |
| O jogo diz que há um login duplicado | Você colocou um token do Prime da conta em que joga. Use o de uma conta secundária ou remova. |

## Ranks e privacidade

A partida é lida da **Stats API**, os dados que o próprio jogo oferece no seu PC. Os ranks vêm do
[Prime](https://prime.rocketplanet.gg), por meio de `roypara.com/api/rank`.

- Não precisa de conta nem de configuração.
- O app envia o nome e o ID dos jogadores da partida, inclusive o seu, e de quem você procurar. O
  servidor não registra quem é consultado. O código está em [`server/`](../../server/README.md).
- Se o servidor não responder, os ranks são pedidos ao tracker.gg, que muitas vezes bloqueia.
- O app também pergunta ao GitHub se há versão nova.
- Seu histórico e favoritos ficam no seu PC.

**Com seu próprio token (opcional).** Cole em **Settings → Ranks**. Tem que ser de uma **conta Epic
secundária**: o Prime entra no jogo com ela, e com a principal você seria expulso da partida.

## Mais

Desempenho medido e como compilar: [README em inglês](../../README.md#performance). Para contribuir:
[CONTRIBUTING.md](../../CONTRIBUTING.md). Apoie o projeto no [Ko-fi](https://ko-fi.com/roypara).

## Licença e aviso legal

O código é [MIT](../../LICENSE). A licença não cobre os ícones de rank nem as imagens do jogo, da Epic
Games, nem o botão do Ko-fi.

App não oficial, sem vínculo com a Psyonix ou a Epic Games.

Portions of the materials used are trademarks and/or copyrighted works of Epic Games, Inc. All
rights reserved by Epic. This material is not official and is not endorsed by Epic.
