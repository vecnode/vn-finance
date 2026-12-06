<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/logo/vn-finance-white-512.png">
  <img src="assets/logo/vn-finance-512.png" alt="vn-finance" width="112">
</picture>

# vn-finance

**Um assistente fiscal local para quem trabalha por conta própria.**

[![Licença: AGPL-3.0-only](https://img.shields.io/badge/licen%C3%A7a-AGPL--3.0--only-3fb950.svg)](LICENSE)
[![Rust 1.95+](https://img.shields.io/badge/rust-1.95%2B-dea584.svg?logo=rust&logoColor=white)](#construir)
[![Edição 2024](https://img.shields.io/badge/edi%C3%A7%C3%A3o-2024-dea584.svg)](#construir)
[![egui 0.37](https://img.shields.io/badge/interface-egui%200.37-8b5cf6.svg)](https://github.com/emilk/egui)
[![Plataformas](https://img.shields.io/badge/plataformas-Windows%20%7C%20macOS%20%7C%20Linux-4c8dff.svg)](#instala%C3%A7%C3%A3o)

</div>

Focado no trabalhador independente em Portugal. 
Serve para quem emite *recibos verdes* em Portugal: monta o calendário das
obrigações do ano, calcula IVA, retenções e contribuições a partir do que
faturavas, lê as faturas em PDF, e diz-te quanto deves ter de lado para o IRS.

Não substitui um contabilista certificado e nunca entrega nada por ti.

## Instalação

Descarrega o ficheiro na página de
[releases](https://github.com/vecnode/vn-finance/releases), confirma o SHA-256 contra o
`SHA256SUMS.txt` que vem com ele, e executa-o. Não há instalador nem configuração:

| Sistema | Ficheiro |
| --- | --- |
| Windows 10/11, 64 bits | `vn-finance-<versão>-windows-x86_64.zip` |

O cofre fica em `~/.vn-finance` (`%USERPROFILE%\.vn-finance` no Windows) e é criado no
primeiro arranque.

Atualizar é substituir a pasta do programa: o cofre fica onde está — perfil, livro de
faturas, obrigações cumpridas, documentos arquivados — e a versão nova volta a lê-lo, sem
importar nada e sem tocar nos ficheiros. Só as pastas que faltarem são criadas. O pacote de
regras viaja dentro do arquivo, ao lado do executável, por isso a lei aplicada é a da
versão que abriste; o que é teu não é substituído.

O programa não é só para Windows: compila em Linux e em macOS a partir do código, na
secção seguinte, que dá exatamente o mesmo programa. A release traz o binário de Windows
porque é esse que é testado antes de cada etiqueta, e um arquivo que ninguém corre é um
arquivo que ninguém sabe se funciona.

## Construir

O espaço de trabalho usa um único conjunto de comandos:

```bash
cargo run --release              # compilar e abrir a janela
cargo build --release            # compilar sem abrir  ->  target/release/vnfin.exe

cargo xtask ci                   # formatação, lints e testes: exatamente o que a CI corre
cargo xtask fmt-fix              # aplicar a formatação
cargo xtask lint                 # clippy sobre todo o espaço de trabalho, avisos como erros
cargo xtask test                 # a bateria de testes
```

A aplicação é o membro por omissão do espaço de trabalho: os dois primeiros comandos
constroem `apps/vnfin` e não o `xtask`, que é a ferramenta do portão e só corre quando é
chamado por nome. Também podes construir a partir da pasta da própria aplicação — o
`target/` fica sempre na raiz do repositório, e não uma pasta de compilação por crate:

```bash
cd apps/vnfin
cargo build --release            #  ->  ../../target/release/vnfin.exe
```

Para testar a versão de distribuição no Windows, sem instalador nenhum:

```powershell
cargo build --release
.\target\release\vnfin.exe
```


## Segurança e licença

- **AGPL-3.0-only**, Copyright (C) 2026 vecnode — ver [`LICENSE`](LICENSE), que é o texto
  da licença e nada mais, e [`NOTICE`](NOTICE), com o aviso de copyright e a aplicação
  «versão 3 ou posterior». O vn-finance é *copyleft*: podes
  executá-lo, estudá-lo, alterá-lo e partilhá-lo, e uma versão que distribuías ou
  serves por rede tem de levar o código-fonte com a mesma licença.
- A promessa de "sem rede" é verificável em dois sítios: uma varredura ao código das
  crates que entram no binário, e uma varredura ao `Cargo.lock` às crates que lhe
  dariam uma ligação. Ambas correm em `cargo xtask ci`.
- [`SECURITY.md`](SECURITY.md): o modelo de ameaças, o que um atacante teria de fazer,
  o que fica deliberadamente por proteger, e como reportar uma vulnerabilidade em
  privado.
- A fundação partilhada (`vn-core`, `vn-platform`, `vn-ui`, `vn-shell`) está fixada por
  etiqueta em **vn-core v0.3.5**; o registo da portagem, com a tabela do que foi
  apagado, está em [`docs/PORT-NOTES.md`](docs/PORT-NOTES.md).
- [`THIRD-PARTY-NOTICES.md`](THIRD-PARTY-NOTICES.md) é gerado a partir de
  `cargo metadata` e a CI falha se ficar desatualizado. Todas as crates são Rust puro:
  a única dependência em C que a versão JavaScript tinha (o zlib, para os fluxos dos
  PDFs) foi substituída por `miniz_oxide`.
