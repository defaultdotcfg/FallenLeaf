# Montador

| Pasta | Conteúdo |
|---|---|
| `web` | A página. `servir.py` a abre no próprio computador, para testes. |
| `windows` | A junção do port num objeto só (`port.sh`) e, em `programa`, o programa do Windows. |
| `conversor` | O 3dsrecomp como biblioteca, para a página e para o Windows. |
| `retratos` | Roda o jogo sem mostrar nada para tirar os retratos, os dados da cidade e os layouts da cópia de cada pessoa. |

As peças compiladas (`port.o`, os `.wasm` e os `.exe`) não ficam no repositório: estão no [release](https://github.com/defaultdotcfg/FallenLeaf/releases/latest) e no ramo `gh-pages`.

Cada release leva o `FallenLeaf-Montador.zip` e os arquivos de `partes`, feitos por `windows/programa/pacote.py`. É por eles que o programa do Windows se atualiza.

`retratos/dados/modelo.z` guarda só as diferenças numéricas entre um save novo e um já começado, usadas como ponto de partida pelo assistente de cidade.
