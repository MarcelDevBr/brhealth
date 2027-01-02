// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! Cada camada só depende das mais internas (AGENTS.md, seção 1).

use std::fs;
use std::path::{Path, PathBuf};

/// Camada e o que ela não pode usar.
const FORBIDDEN: [(&str, &[&str]); 4] = [
    (
        "domain",
        &[
            "crate::application",
            "crate::decoders",
            "crate::infrastructure",
            "crate::sources",
            // Montado em `sources`, com todas as fontes
            "SourceRegistry::standard",
            "tokio::",
            "reqwest::",
        ],
    ),
    (
        "decoders",
        &[
            "crate::application",
            "crate::infrastructure",
            "crate::sources",
            "reqwest::",
        ],
    ),
    // Uma fonte recebe o transporte pronto: não abre conexão nem conhece a aplicação
    (
        "sources",
        &["crate::application", "crate::infrastructure", "reqwest::"],
    ),
    ("infrastructure", &["crate::application", "crate::sources"]),
];

fn rust_files(dir: &Path) -> Vec<PathBuf> {
    fs::read_dir(dir)
        .unwrap()
        .flatten()
        .map(|entry| entry.path())
        .flat_map(|path| {
            if path.is_dir() {
                rust_files(&path)
            } else {
                vec![path]
            }
        })
        .collect()
}

#[test]
fn test_layers_depend_only_on_inner_ones() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut violations = Vec::new();
    for (layer, forbidden) in FORBIDDEN {
        let files = rust_files(&src.join(layer));
        assert!(!files.is_empty(), "camada '{layer}' não encontrada");
        for path in files {
            let content = fs::read_to_string(&path).unwrap();
            // Os testes de uma camada podem usar o transporte simulado
            let code = content.split("#[cfg(test)]").next().unwrap_or_default();
            for (number, line) in code.lines().enumerate() {
                let line = line.trim_start();
                let used = forbidden.iter().find(|name| line.contains(**name));
                if let Some(name) = used.filter(|_| !line.starts_with("//")) {
                    violations.push(format!("{}:{}: {name}", path.display(), number + 1));
                }
            }
        }
    }
    assert!(violations.is_empty(), "{violations:#?}");
}
