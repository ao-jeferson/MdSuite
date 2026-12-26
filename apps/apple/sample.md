# Leitor do MdSuite

Um parágrafo com **negrito**, *itálico*, ***os dois***, ~~riscado~~, `código` e um [link para a instalação](#instalação). Este texto é longo o bastante para quebrar em mais de uma linha e mostrar o espaçamento entre elas.

## Listas

- Primeiro item
  - Item interno com **negrito**
- Segundo item
- [x] Tarefa feita
- [ ] Tarefa pendente

1. Um
2. Dois

> Uma citação com `código` dentro.
>
> Segundo parágrafo.

## Tabela

| Sistema | Leitor | Impressora |
|:--|:-:|--:|
| macOS | **sim** | IPP |
| Windows | sim | [MSIX](https://example.com) |
| Linux | sim | IPP |

## Instalação

```rust
fn main() {
    println!("Olá, {}", 42);
}
```

## Cores

Texto com ==marca-texto==, <span style="color: crimson">vermelho</span>, <font color="#0a7">verde</font> e `código`.

> [!TIP]
> Os avisos do GitHub têm uma cor para cada tipo.

> [!CAUTION]
> Este é o mais forte.

```json
{ "nome": "MdSuite", "versão": 1.0, "nativo": true } 
```

```diff
- cor única
+ cores em tudo
```
