// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! Testes das fontes, um arquivo por órgão, com trechos de arquivos reais e sem rede.
//!
//! Uma só fonte: `cargo test -p brhealth-core --test sources datasus_sih`.

mod catalog;
mod common;
mod datasus;
mod environmental;
mod global;
mod ibge;
mod mds;
