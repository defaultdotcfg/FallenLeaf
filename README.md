<p align="center">
  <img src="assets/FallenLeaf-logo.svg" width="160" alt="Ícone do FallenLeaf: uma folha de carvalho laranja em um quadrado claro">
</p>

<p align="center"><b>Português</b> | <a href="README.en.md">English</a></p>

# FallenLeaf

> Animal Crossing: New Leaf rodando de forma **nativa** no Nintendo Switch.

O **FallenLeaf** é um port não oficial do Animal Crossing: New Leaf (Welcome amiibo) para o Switch. Ele não usa um emulador externo: o código da sua cópia do jogo é recompilado para o processador do console, e um renderizador próprio desenha a imagem na placa de vídeo do Switch. O projeto tem duas partes:

| Parte | O que é | O que faz |
|---|---|---|
| **Jogo** | O New Leaf adaptado para uma tela só. | A tela de cima ocupa a TV inteira, e a de baixo vira quadros, botões e atalhos que aparecem quando são necessários. |
| **Launcher** | O menu que abre antes do jogo, em português, inglês e espanhol. | Cuida de perfis, backups do save, aparência do personagem, criação de cidade e desempenho. |

> [!IMPORTANT]
> **Nenhum arquivo do jogo é distribuído aqui, nem o `FallenLeaf.nro` pronto.** O executável contém o código do jogo recompilado, então cada pessoa precisa gerar o seu a partir da própria cópia.

> [!NOTE]
> Este é um projeto de fã, feito com ajuda de ferramentas de IA. Ele ainda pode ter erros. Se encontrar algum, abra uma *issue*.

**Plataforma testada:** Nintendo Switch desbloqueado, na base e no modo portátil.
**Idioma do jogo:** o da sua cópia. O seletor de idioma muda só o launcher e os avisos do FallenLeaf.

---

## Índice

- [Recursos](#recursos)
- [Launcher](#launcher)
- [Jogando](#jogando)
  - [O que você precisa](#o-que-você-precisa)
  - [Arquivos compatíveis](#arquivos-compatíveis)
  - [Gerando o executável](#gerando-o-executável)
  - [O que há em cada pasta](#o-que-há-em-cada-pasta)
  - [Instalando no Switch](#instalando-no-switch)
- [Desempenho](#desempenho)
- [Controles](#controles)
- [Tradução Português Brasileiro e Mods](#tradução-português-brasileiro-e-mods)
- [Status da tradução](#status-da-tradução)
- [O que ainda falta](#o-que-ainda-falta)
- [Problemas comuns](#problemas-comuns)
- [Apoie o projeto](#apoie-o-projeto)
- [Agradecimentos](#agradecimentos)
- [Licença](#licença)

---

## Recursos

### Imagem e desempenho

- **1080p na base**, com a cena desenhada em 4x a resolução original, e 720p no portátil.
- **Três perfis para o portátil**, do mais econômico ao mais bonito.
- **Ajuste automático no portátil:** a placa de vídeo acelera só nas cenas pesadas e volta ao normal depois.

### Câmeras

- **Quatro modelos:** original fixa, clássica do GameCube com inclinação, livre, e em primeira pessoa, essa sendo controlada com o analógico direito.
- A **câmera em primeira pessoa** pode ser usada ao ar livre, em casas, lojas, no acampamento e na rua das lojas. Ao falar com alguém, a câmera do jogo volta sozinha.

### Itens e dia a dia

- **Cinto de ferramentas** fora dos bolsos, trocado com esquerda e direita.
- **Itens iguais no mesmo espaço:** até 20 por espaço, ou 10 no caso dos peixes.
- **Bells direto na carteira**, até 99.999.
- **Museu mais rápido:** os fósseis para avaliar e os novos para doar já vêm marcados.
- **Relógio em tempo real:** o jogo acompanha a hora do console mesmo se ela mudar com ele aberto.

### Uma tela só

- **Segunda tela integrada:** minimapa, mapa em tela cheia, inventário e respostas, tudo por botão ou toque.
- **Telas que só aceitavam toque agora usam botões:** caixa eletrônico, máquina de cupons, cabine de fotos e a van do acampamento, entre outras.
- **Inventário pelos botões:** pegue, mova e solte itens sem tocar na tela.
- **Teclado do Switch** para nomes e chat.

### Recursos do console

- **Leitura de cartões amiibo**, testada no Joy-Con e no Pro Controller.
- **Megafone** com um headset com microfone.
- **Fotos em PNG**, salvas na pasta do jogo.
- **Estados salvos:** guarde um momento e volte a ele com um atalho.

### Menu do launcher

- **Perfis e backups:** várias cidades no mesmo cartão, com cópia do save antes de cada mudança.
- **Editor de personagem:** penteado, rosto, cores e roupas iniciais.
- **Assistente de cidade nova:** escolha nome, aniversário, mapa, lugar da barraca e os cinco primeiros vizinhos.
- **Mods:** ligue e desligue cada um pela aba [Mods](#mods).
- **Três idiomas:** português, inglês e espanhol.

### Gerador do NRO

- **Pelo navegador ou pelo Windows**, a partir da sua cópia do jogo, sem enviar nada para a internet.
- **Atualizações rápidas:** o que já foi montado fica guardado, e as próximas versões refazem só o que mudou.

---

## Launcher

<p align="center">
  <img src="assets/launcher/inicio.png" width="800" alt="Tela inicial do launcher, com dois perfis, o botão Jogar e as opções de visual e backup">
</p>

| Criar um perfil | Restaurar um backup |
|---|---|
| <img src="assets/launcher/novo-perfil.png" width="400" alt="Tela que pergunta como começar: montar a cidade no launcher ou começar do jeito do jogo"> | <img src="assets/launcher/backups.png" width="400" alt="Lista de backups com data, personagem e motivo"> |

Os perfis das imagens são de exemplo. O `?` aparece no lugar do retrato do personagem, que é gerado a partir da sua cópia do jogo e por isso não é mostrado aqui.

---

## Jogando

### O que você precisa

| Item | Detalhe |
|---|---|
| Console | Nintendo Switch desbloqueado, com Atmosphère |
| Jogo | Animal Crossing: New Leaf, da **sua própria cópia**, já descriptografado, com o nome `game.cci` |
| Atualização | Welcome amiibo, também da sua cópia e descriptografada, com o nome `update.cia` |
| Espaço no cartão | Cerca de 1,5 GB |

Este projeto não fornece esses arquivos e não ajuda a encontrá-los.

### Arquivos compatíveis

> [!IMPORTANT]
> **Os dois arquivos precisam estar descriptografados.** O FallenLeaf não abre arquivos criptografados e não faz a descriptografia.

O port foi feito para **uma versão específica** do jogo e da atualização. Confira se os seus arquivos são estes:

| | Jogo base | Atualização |
|---|---|---|
| **Nome** | Animal Crossing: New Leaf | Animal Crossing: New Leaf (Welcome amiibo) |
| **Região** | EUA (USA) | EUA (USA) |
| **ID do título** | `0004000000086300` | `0004000E00086300` |
| **Código do produto** | `CTR-P-EGDE` | `CTR-U-EGDE` |
| **Versão** | 3.0.0 (`v3072`) | 6.3.0 (`v6192`) |
| **Formato** | `.cci` descriptografado | `.cia` descriptografado |
| **Nome do arquivo** | `game.cci` | `update.cia` |
| **Tamanho aproximado** | 776 MB | 276 MB |

- **Os dois arquivos são obrigatórios.**
- **Só mudar a extensão não funciona:** o jogo base precisa ser convertido de verdade para `.cci`.
- **A atualização pode aparecer como 6.0.0** (`v6144`) depois de descriptografada. É normal: algumas ferramentas regravam só o número principal da versão.
- **Outras versões não são compatíveis**, como a europeia, a japonesa, a coreana e a edição *Welcome amiibo* vendida como jogo completo. O código delas é diferente.

### Gerando o executável

O FallenLeaf monta tudo para você: escolha os seus `game.cci` e `update.cia`, clique em **Montar o NRO** e receba o `FallenLeaf.nro` pronto para copiar para o cartão. Há duas versões, e o resultado é o mesmo:

| Versão | Como usar |
|---|---|
| **[Navegador](https://defaultdotcfg.github.io/FallenLeaf/)** | Abra a página no Chrome ou no Edge, no computador. Não precisa instalar nada. |
| **[Windows](https://github.com/defaultdotcfg/FallenLeaf/releases/latest/download/FallenLeaf.zip)** | Baixe o `.zip`, extraia a pasta inteira e abra o `FallenLeaf.exe`. |

- **Os arquivos do jogo ficam no seu computador.** Nada deles é enviado para a internet.
- **Se fechar no meio, dá para continuar:** escolha os mesmos arquivos de novo.
- **O programa do Windows avisa quando há versão nova** e se atualiza sozinho pelo botão. A página está sempre na versão mais recente.

#### Requisitos mínimos e tempo estimado

| | Navegador | Programa do Windows |
|---|---|---|
| **Sistema** | Chrome ou Edge atualizado, no computador | Windows 10 ou 11 de 64 bits |
| **Processador** | 4 núcleos | 4 núcleos |
| **Memória** | 8 GB | 8 GB |
| **Espaço livre no disco** | 4 GB | 4 GB |
| **Download** | 37 MB, feito pela própria página | 71 MB |
| **Tempo com o mínimo** (estimativa) | 2 a 3 horas | 1 hora a 1 hora e meia |
| **Tempo em um PC de 8 núcleos** (medido) | Cerca de 35 minutos | Cerca de 20 minutos |

Os tempos medidos são de um PC com Ryzen 7 5700 e 40 GB de memória. Os do mínimo são uma estimativa calculada a partir deles, e podem variar com o processador e com o que mais estiver aberto.

> [!NOTE]
> O programa não tem assinatura digital, então o Windows pode mostrar um aviso na primeira vez que ele for aberto.

<details>
<summary><b>Montar pela linha de comando (avançado)</b></summary>

<br>

Você vai precisar do [Docker](https://www.docker.com/), do Python 3 e do [3dsrecomp](https://github.com/fearkov/3dsrecomp), no commit `df82e6e`. O devkitPro vem na imagem do Docker, e o Rust é instalado pelo primeiro script. Baixe este repositório e abra o terminal na pasta dele.

**1. Transforme o código do jogo em C.** Coloque `game.cci` e `update.cia` na pasta `game` e rode:

```
python tools/cxi.py game/update.cia game/update.cxi
3dsrecomp port game/update.cxi game/port
```

**2. Abra o container**, na pasta do projeto. Este comando é do PowerShell:

```
docker run -d --name fallenleaf -v "${PWD}:/repo" -v "${PWD}/game:/work/game" devkitpro/devkita64 sleep infinity
```

**3. Prepare, compile e monte:**

```
docker exec fallenleaf bash /repo/scripts/1-prepare.sh
docker exec fallenleaf bash /repo/scripts/2-game.sh /work/game/port/code
docker exec fallenleaf bash /repo/scripts/3-build.sh
```

No fim, o resultado precisa mostrar `rc=0` e `game functions linked: 79100`. O segundo script é o mais demorado.

**4. Ajuste o tamanho dos balões, do logo e do saldo de Bells** e copie o resultado:

```
docker exec fallenleaf python3 /repo/tools/mkmod.py /repo/game 0.6 0.6
docker cp fallenleaf:/work/FallenLeaf.nro game/
```

O passo 4 cria a pasta `game/mods`, feita com arquivos da sua cópia. Não a compartilhe.

> **Montado só com este repositório, o launcher abre sem retratos e sem o assistente de cidade nova.** Os dois dependem de imagens e dados tirados do jogo (`looks.bin`, `wear.bin` e `town.bin`, na pasta `data`), que a página e o programa do Windows geram sozinhos. O código que faz isso está em `builder/portraits`. A cidade pode ser criada do jeito original, na viagem de trem. Sem o `setups.bin`, os efeitos de imagem são preparados na primeira vez que aparecem, o que pode causar pequenas travadas no começo.

Testado com `rustc 1.103.0-nightly (9431e4e32 2026-12-23)`. Outras versões do Rust podem exigir ajustes no `patches/libc-newlib.patch`.

</details>

### O que há em cada pasta

| Pasta | Conteúdo |
|---|---|
| `src` | Launcher, controles, segunda tela, câmeras, som e a parte em C que conversa com o Switch |
| `gl` | Renderizador em OpenGL e leitura do jogo pelo cartão |
| `patches` | Mudanças no zakuro e na libc do Rust |
| `scripts` | Montagem em três passos |
| `tools` | Extração da atualização e ajuste dos layouts |
| `builder` | A geração do NRO: página, programa do Windows, conversor e gerador de retratos |

### Instalando no Switch

1. Crie a pasta `/switch/acnl/` no cartão.
2. Copie para ela o `FallenLeaf.nro`, o `game.cci` e o `update.cia`. Se você montou pela linha de comando, copie também a pasta `mods`; o NRO feito pela página ou pelo programa do Windows a cria sozinho.
3. Abra o hbmenu **segurando R ao iniciar um jogo instalado**, ou use um atalho do Sphaira. Pelo Álbum não funciona, porque falta memória.
4. Escolha **FallenLeaf**, crie um perfil e aperte **Jogar**.

A primeira abertura demora mais, porque prepara os efeitos de imagem. As seguintes são mais rápidas.

---

## Desempenho

O jogo roda na velocidade original, sem aumentar o clock do processador.

| Modo | Escala | Placa de vídeo | FPS médio |
|---|---|---|---|
| Na base | 4x em 1080p | Velocidade padrão do sistema (768 MHz) | **59,7** |
| Na base | 3x | Velocidade padrão do sistema (768 MHz) | **60** |
| Portátil: Econômico | 2x | 307 MHz | **59,8** (pior trecho: 51,8) |
| Portátil: Equilibrado | 3x | 384 MHz | **57,4** |
| Portátil: Máximo | 3x | 460 MHz | **59,6** (pior trecho: 52,0) |

Os testes foram realizados no modelo **Nintendo Switch V2 (HAC-001(-01))**. Não sei dizer como será a performance no modelo V1.

O limite do jogo é de 60 fps. O Econômico foi medido em 20 minutos de jogo na v0.3.10, e o Máximo em quatro sessões de 8 a 13 minutos na v0.3.7, sem contar o primeiro minuto. O Equilibrado vem da v0.1, e os modos na base, de versões de teste anteriores.

Para trocar o perfil, use L/R no launcher. Durante o jogo, segure o analógico esquerdo e aperte o direcional.

---

## Controles

Os botões principais funcionam como no 3DS. Os atalhos do port são:

| Botão | Ação |
|---|---|
| X | Inventário |
| L / R, com o menu aberto | Troca entre inventário, designs e enciclopédia |
| − | Chat, com o teclado do Switch |
| Clique no analógico direito | Liga e desliga o minimapa |
| Analógico direito apertado por 1 segundo | Mapa em tela cheia |
| Direcional ← / → | Troca a ferramenta do cinto |
| Direcional ↑ (segurar, na vila) | Troca a câmera |
| Direcional ↑ (no acampamento e na rua das lojas) | Alterna entre original, livre e primeira pessoa |
| Direcional ↑ (em casas e lojas) | Liga e desliga a primeira pessoa |
| Analógico direito, dentro das casas ou fora da câmera original | Gira ou inclina a câmera |
| Y, no inventário | Pega e solta um item |
| ZL, com o mapa na tela | Abre a legenda, passa a página e fecha |
| X, na van do acampamento | Abre a lista de móveis para pedir |
| L + R | Tira uma foto |
| Analógico esquerdo apertado + direcional | Troca o perfil no portátil, ou 3x/4x na base |
| Analógico esquerdo apertado + L / R | Guarda o estado / volta a ele |
| + e − por 1 segundo | Volta ao launcher |

> [!CAUTION]
> Voltar ao launcher descarta o que não foi salvo **no jogo**. Salve antes.

---

## Tradução Português Brasileiro e Mods

A tradução do jogo ainda está em andamento. Textos em inglês podem surgir durante sua partida.
### Versão atual: v1 [baixe o arquivo aqui](https://github.com/user-attachments/files/36986518/ptbr.zip)

Abaixo você confere como instalar.

O FallenLeaf aceita mods que trocam arquivos do jogo, nas mesmas pastas `romfs` e `romfs_ext` usadas pelo Luma3DS e pelo Citra. Por padrão, o FallenLeaf não vem com nenhum mod.

### Instalando

1. No cartão, abra `switch/acnl/mods`. Se a pasta não existir, crie.
2. Copie o mod para uma pasta só dele, com qualquer nome:

```
switch/acnl/mods/
└── NomeDoMod/
    ├── mod.txt      (opcional)
    ├── romfs/       (arquivos que substituem os do jogo)
    └── romfs_ext/   (patches .ips ou .bps)
```

3. No launcher, aperte **Y** para abrir a aba **Mods**. Todo mod novo já entra ligado; **A** liga e desliga.

Se o mod foi feito para o Luma3DS, copie a pasta `romfs` de dentro de `luma/titles/<ID do jogo>`.

- **O caminho precisa ser o mesmo do jogo.** Um arquivo que fica em `Layout/Title` no jogo vai em `romfs/Layout/Title`.
- **Mods que mudam o código do jogo não funcionam** (`code.ips`, `code.bps` ou `code.bin`).
- **Estados salvos** só voltam com os mesmos mods ligados. O save normal do jogo não tem essa limitação.
- As pastas com nome `fallenleaf-` são do próprio port. Não apague.

### Criando

Para criar os patches, uma opção é o [Floating IPS (Flips)](https://github.com/Alcaro/Flips), que gera `.ips` e `.bps` só com as diferenças. O patch leva o nome do arquivo original mais a extensão: para `exemplo.arc`, use `exemplo.arc.bps`, no mesmo caminho dentro de `romfs_ext`.

O `mod.txt` dá o nome que aparece no launcher:

```
nome=Nome do mod
descricao=O que ele muda
autor=Quem fez
```

> [!NOTE]
> Prefira compartilhar patches. Os arquivos inteiros da pasta `romfs` podem conter conteúdo do jogo.

---

## Status da tradução

A tradução do jogo para o **português brasileiro** é um mod opcional, à parte. Ela **não vem no FallenLeaf**.

| Parte | Situação |
|---|---|
| Menus, itens e mensagens do sistema | Traduzidos |
| Personagens especiais (Isabelle, Tom Nook e outros) | Traduzidos |
| Moradores | Ainda em inglês |
| Cartas | Ainda em inglês |
| Mural, Puzzle League e parte da ilha | Ainda em inglês |

O FallenLeaf não oferece o download dela. Quem fizer uma tradução pode instalá-la como qualquer [mod](#mods).

---

## O que ainda falta

- Confirmar se a **sala local** no console funciona. A função foi escrita, mas ainda não foi testada.
- Medir a câmera livre em 4x por mais tempo.

---

## Problemas comuns

**O FallenLeaf fecha ao abrir ou avisa que falta memória.**
Ele foi aberto pelo Álbum. Abra o hbmenu segurando R ao iniciar um jogo.

**O launcher abriu sem retratos ou sem o assistente de cidade.**
Isso acontece na montagem pela linha de comando, quando faltam os arquivos da pasta `data`. Pela página ou pelo programa do Windows, eles já vêm no NRO. O jogo funciona normalmente sem eles.

**O jogo não carregou.**
Confira se os seus arquivos estão em [Arquivos compatíveis](#arquivos-compatíveis), os nomes `game.cci` e `update.cia`, a pasta `/switch/acnl/` e se os dois estão descriptografados.

**Ficou lento no portátil.**
Troque para o perfil Máximo, que usa mais placa de vídeo. Se quiser menos calor e mais bateria, use o Econômico.

**Como mudo o idioma?**
No alto do launcher, aperte o botão com o nome do idioma. A escolha fica guardada.

**O botão Atualizações diz que não há repositório.**
Crie o arquivo `atualizacoes.txt` em `/switch/acnl/` com uma única linha: `defaultdotcfg/FallenLeaf`.

**Onde estão meus saves?**
O perfil 1 fica em `/switch/acnl/user/`, os outros em `/switch/acnl/perfis/` e as cópias em `/switch/acnl/backups/`.

**Quero relatar um erro.**
Abra uma *issue* contando o que você fazia e anexe o `/switch/acnl/log.txt`. Se já tiver aberto o FallenLeaf de novo depois do erro, anexe o `log_anterior.txt`.

---

## Apoie o projeto

O FallenLeaf é gratuito e vai continuar sendo. Se quiser ajudar no desenvolvimento:

<a href="https://ko-fi.com/F5F12BF674"><img src="https://ko-fi.com/img/githubbutton_sm.svg" alt="Apoiar no Ko-fi"></a>

---

## Agradecimentos

- **[Lucas4411](https://github.com/Lucas4411)**, pelo [ACNL-Recomp](https://github.com/Lucas4411/ACNL-Recomp), que deu origem à ideia deste port
- **[fearkov](https://github.com/fearkov)**, pelo [3dsrecomp](https://github.com/fearkov/3dsrecomp) e pelo [zakuro](https://github.com/fearkov/zakuro)
- **[devkitPro](https://devkitpro.org/)** e **libnx**, pelas ferramentas de desenvolvimento para o Switch
- **Mesa e nouveau**, pelo driver de vídeo

---

## Licença

O código do FallenLeaf usa a [licença MIT](LICENSE). As partes que vêm do zakuro, em `gl` e `patches`, mantêm o aviso original em [`patches/LICENSE-zakuro.txt`](patches/LICENSE-zakuro.txt).

A página e o programa do Windows incluem ferramentas de outros projetos, cada uma com a sua licença: veja [`builder/web/page/LICENSES.txt`](builder/web/page/LICENSES.txt).

A licença cobre só o código deste repositório. Ela não vale para o jogo, para os arquivos extraídos dele nem para as marcas da Nintendo.

*Animal Crossing é marca da Nintendo. Este é um projeto de fãs, sem fins lucrativos e sem ligação com a Nintendo, e não inclui nenhum arquivo do jogo.*
