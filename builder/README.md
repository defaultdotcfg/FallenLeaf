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

## O que fica guardado entre versões

Depois da primeira montagem, o programa do Windows (`%LOCALAPPDATA%/FallenLeaf/guardado`) e a página (IndexedDB) guardam o que foi feito a partir da cópia da pessoa, comprimido. Uma versão nova refaz só o que mudou:

| Guardado | É refeito quando muda |
|---|---|
| Código compilado | o compilador, o conversor, as opções de compilação (`FLAGS`, `EASED`) ou a atualização do jogo |
| Retratos e cidade | o número em `portraits/engine.txt` ou um dos dois arquivos do jogo |

Quem mexer em `portraits` precisa tirar todos os retratos de novo e comparar: `engine.py same` se saíram iguais, `engine.py new` se mudaram. Sem isso `package.py` e `web/parts.py` se recusam a montar o pacote.

A página publicada sai de `web/parts.py PASTA SAIDA`.
