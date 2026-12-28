# Geração do NRO

| Pasta | Conteúdo |
|---|---|
| `web` | A página. `serve.py` a abre no próprio computador, para testes. |
| `windows` | A junção do port num objeto só (`port.sh`) e, em `app`, o programa do Windows. |
| `converter` | O 3dsrecomp como biblioteca, para a página e para o Windows. |
| `portraits` | Roda o jogo sem mostrar nada para tirar os retratos, os dados da cidade e os layouts da cópia de cada pessoa. |

As peças compiladas (`port.o`, os `.wasm` e os `.exe`) não ficam no repositório: estão no [release](https://github.com/defaultdotcfg/FallenLeaf/releases/latest) e no ramo `gh-pages`.

Cada release leva um arquivo só, o `FallenLeaf.zip`, feito por `windows/app/package.py`. É por ele que o programa do Windows se atualiza: a tag precisa ter um número maior que o da versão instalada.

`portraits/data/model.z` guarda só as diferenças numéricas entre um save novo e um já começado, usadas como ponto de partida pelo assistente de cidade.
