// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! O domínio não pode depender das camadas externas (AGENTS.md, seção 1).

use std::fs;
use std::path::Path;

fn check(dir: &Path, violations: &mut Vec<String>) {
    for entry in fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            check(&path, violations);
            continue;
        }
        let content = fs::read_to_string(&path).unwrap();
        for (number, line) in content.lines().enumerate() {
            let code = line.trim_start();
            if code.starts_with("//") {
                continue;
            }
            for outer in [
                "crate::infrastructure",
                "crate::application",
                "crate::sources",
                "tokio::",
                "reqwest::",
            ] {
                if code.contains(outer) {
                    violations.push(format!("{}:{}: {outer}", path.display(), number + 1));
                }
            }
        }
    }
}

#[test]
fn test_domain_does_not_depend_on_outer_layers() {
    let domain = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/domain");
    let mut violations = Vec::new();
    check(&domain, &mut violations);
    assert!(violations.is_empty(), "{violations:#?}");
}
