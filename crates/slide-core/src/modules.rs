//! Multi-file Typst module graph discovery, entrypoint resolution, and dependency hashing.

use sha2::Digest;
use sha2::Sha256;
use std::collections::BTreeSet;
use std::collections::HashSet;
use std::collections::VecDeque;
use std::path::Component;
use std::path::Path;
use std::path::PathBuf;

/// Directory names excluded when scanning Typst presentation projects.
pub const IGNORED_DIR_NAMES: &[&str] = &[
    "target",
    ".git",
    ".build_tmp",
    ".slide_cache",
    "node_modules",
];

/// Priority order of standard presentation entrypoint filenames.
pub const STANDARD_ENTRYPOINT_NAMES: &[&str] = &[
    "slides.typ",
    "presentation.typ",
    "main.typ",
    "index.typ",
    "deck.typ",
];

/// Returns `true` if `path` contains an ignored/internal build or cache directory component.
#[must_use]
pub fn is_ignored_path(path: &Path) -> bool {
    path.components().any(|comp| {
        if let Component::Normal(os_str) = comp {
            let name = os_str.to_string_lossy();
            IGNORED_DIR_NAMES.contains(&name.as_ref()) || name.starts_with(".slide_preview_tmp_")
        } else {
            false
        }
    })
}

/// Normalize `.` and `..` path components lexically without requiring the path to exist on disk.
#[must_use]
pub fn normalize_lexical_path(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for comp in path.components() {
        match comp {
            | Component::Prefix(_) | Component::RootDir => out.push(comp.as_os_str()),
            | Component::CurDir => {},
            | Component::ParentDir => {
                if !out.pop() {
                    out.push(comp.as_os_str());
                }
            },
            | Component::Normal(part) => out.push(part),
        }
    }
    out
}

fn canonical_or_normalized(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| normalize_lexical_path(path))
}

/// Resolve a Typst `#import`/`#include` reference string relative to `referencing_file` and `root_dir`.
#[must_use]
pub fn resolve_typst_ref(
    referencing_file: &Path,
    root_dir: &Path,
    ref_str: &str,
) -> PathBuf {
    let trimmed = ref_str.trim();
    if let Some(rel) = trimmed.strip_prefix('/') {
        normalize_lexical_path(&root_dir.join(rel))
    } else {
        let base_dir = referencing_file.parent().unwrap_or(root_dir);
        normalize_lexical_path(&base_dir.join(trimmed))
    }
}

/// Strip `//` line comments and `/* ... */` block comments while preserving string literals.
fn strip_typst_comments(source: &str) -> String {
    let mut out = String::with_capacity(source.len());
    let chars: Vec<char> = source.chars().collect();
    let len = chars.len();
    let mut i = 0usize;
    let mut in_string = false;
    let mut block_depth = 0usize;

    while i < len {
        let ch = chars[i];
        if block_depth > 0 {
            if ch == '/' && i + 1 < len && chars[i + 1] == '*' {
                block_depth += 1;
                i += 2;
                continue;
            }
            if ch == '*' && i + 1 < len && chars[i + 1] == '/' {
                block_depth -= 1;
                i += 2;
                continue;
            }
            if ch == '\n' {
                out.push('\n');
            }
            i += 1;
            continue;
        }

        if in_string {
            out.push(ch);
            if ch == '\\' && i + 1 < len {
                out.push(chars[i + 1]);
                i += 2;
                continue;
            }
            if ch == '"' {
                in_string = false;
            }
            i += 1;
            continue;
        }

        if ch == '"' {
            in_string = true;
            out.push(ch);
            i += 1;
            continue;
        }

        if ch == '/' && i + 1 < len && chars[i + 1] == '/' {
            while i < len && chars[i] != '\n' {
                i += 1;
            }
            continue;
        }

        if ch == '/' && i + 1 < len && chars[i + 1] == '*' {
            block_depth = 1;
            i += 2;
            continue;
        }

        out.push(ch);
        i += 1;
    }

    out
}

/// Extract local `.typ` file references from `#import "..."` and `#include "..."` statements.
///
/// Ignores package imports starting with `@` (e.g. `@preview/...`) and comments.
#[must_use]
pub fn extract_local_typst_refs(source: &str) -> Vec<String> {
    let cleaned = strip_typst_comments(source);
    let mut refs = Vec::new();
    let mut seen = HashSet::new();

    let bytes = cleaned.as_bytes();
    let len = bytes.len();
    let mut i = 0usize;

    while i < len {
        // Check for word boundary before `import` or `include` using byte slices (safe for UTF-8)
        let is_import = bytes[i..].starts_with(b"import");
        let is_include = bytes[i..].starts_with(b"include");
        if is_import || is_include {
            let kw_len = if is_import { 6 } else { 7 };
            let prev_ok = if i == 0 {
                true
            } else {
                let prev = bytes[i - 1];
                !prev.is_ascii_alphanumeric() && prev != b'_' && prev != b'-'
            };
            let next_ok = if i + kw_len < len {
                let next = bytes[i + kw_len];
                next.is_ascii_whitespace() || next == b'"'
            } else {
                false
            };

            if prev_ok && next_ok {
                let mut j = i + kw_len;
                while j < len && bytes[j].is_ascii_whitespace() {
                    j += 1;
                }
                if j < len && bytes[j] == b'"' {
                    j += 1;
                    let start = j;
                    while j < len && bytes[j] != b'"' && bytes[j] != b'\n' {
                        if bytes[j] == b'\\' && j + 1 < len {
                            j += 2;
                            continue;
                        }
                        j += 1;
                    }
                    if j < len && bytes[j] == b'"' {
                        let candidate = cleaned[start..j].trim();
                        if !candidate.is_empty()
                            && !candidate.starts_with('@')
                            && candidate.ends_with(".typ")
                            && seen.insert(candidate.to_string())
                        {
                            refs.push(candidate.to_string());
                        }
                        i = j + 1;
                        continue;
                    }
                }
            }
        }
        i += 1;
    }

    refs
}

/// Transitive dependency graph of a multi-file Typst presentation.
#[derive(Debug, Clone)]
pub struct ModuleGraph {
    /// Root `.typ` file passed to the compiler.
    pub entrypoint: PathBuf,
    /// Project root directory (`entrypoint.parent()`).
    pub root_dir: PathBuf,
    /// Ordered, deduplicated transitive local `.typ` dependencies (excluding `entrypoint`).
    pub modules: Vec<PathBuf>,
    /// Local `.typ` paths referenced by `#import`/`#include` that were not found on disk.
    pub missing: Vec<PathBuf>,
}

impl ModuleGraph {
    /// Discover all transitive local `.typ` modules starting from `entrypoint`.
    #[must_use]
    pub fn discover(entrypoint: &Path) -> Self {
        let entry_norm = normalize_lexical_path(entrypoint);
        let root_dir = entry_norm
            .parent()
            .map_or_else(|| PathBuf::from("."), Path::to_path_buf);

        let mut modules = Vec::new();
        let mut missing = Vec::new();
        let mut visited_canon = HashSet::new();
        let mut missing_seen = HashSet::new();
        let mut queue = VecDeque::new();

        let entry_canon = canonical_or_normalized(&entry_norm);
        visited_canon.insert(entry_canon);
        queue.push_back(entry_norm.clone());

        while let Some(current) = queue.pop_front() {
            let Ok(content) = std::fs::read_to_string(&current) else {
                continue;
            };
            for rel_ref in extract_local_typst_refs(&content) {
                let resolved = resolve_typst_ref(&current, &root_dir, &rel_ref);
                if resolved.is_file() {
                    let canon = canonical_or_normalized(&resolved);
                    if visited_canon.insert(canon) {
                        modules.push(resolved.clone());
                        queue.push_back(resolved);
                    }
                } else {
                    let norm = normalize_lexical_path(&resolved);
                    if missing_seen.insert(norm.clone()) {
                        missing.push(norm);
                    }
                }
            }
        }

        Self {
            entrypoint: entry_norm,
            root_dir,
            modules,
            missing,
        }
    }

    /// Returns `[entrypoint]` followed by all discovered `modules`.
    #[must_use]
    pub fn all_files(&self) -> Vec<PathBuf> {
        let mut out = Vec::with_capacity(1 + self.modules.len());
        out.push(self.entrypoint.clone());
        out.extend(self.modules.iter().cloned());
        out
    }

    /// Compute a deterministic SHA-256 hash over the entrypoint and every transitive module.
    ///
    /// Editing any imported or included `.typ` file changes this hash and invalidates caches.
    pub fn combined_source_hash(&self) -> std::io::Result<String> {
        let mut hasher = Sha256::new();
        for file in self.all_files() {
            let rel = file
                .strip_prefix(&self.root_dir)
                .unwrap_or(&file)
                .to_string_lossy()
                .replace('\\', "/");
            hasher.update(rel.as_bytes());
            hasher.update([0u8]);
            let bytes = std::fs::read(&file)?;
            hasher.update((bytes.len() as u64).to_le_bytes());
            hasher.update(&bytes);
            hasher.update([0xffu8]);
        }
        let digest = hasher.finalize();
        Ok(digest.iter().fold(String::with_capacity(64), |mut acc, b| {
            use std::fmt::Write;
            let _ = write!(acc, "{b:02x}");
            acc
        }))
    }

    /// Build a combined source string by expanding local `#include`s and `#import`s in order.
    ///
    /// Used by static analyzers (e.g. speaker-note extraction) so notes in included/imported
    /// modules are discovered in presentation order.
    #[must_use]
    pub fn combined_source_for_analysis(&self) -> String {
        let mut visited = HashSet::new();
        self.expand_file_for_analysis(&self.entrypoint, &mut visited)
    }

    fn expand_file_for_analysis(
        &self,
        file: &Path,
        visited: &mut HashSet<PathBuf>,
    ) -> String {
        let canon = canonical_or_normalized(file);
        if !visited.insert(canon) {
            return String::new();
        }
        let Ok(content) = std::fs::read_to_string(file) else {
            return String::new();
        };

        let mut out = String::with_capacity(content.len());
        for line in content.lines() {
            out.push_str(line);
            out.push('\n');

            // Expand any local `#include` / `#import` referenced on this line immediately after it
            // so slide order and speaker-note alignment stay intact.
            let line_refs = extract_local_typst_refs(line);
            for r in line_refs {
                let resolved = resolve_typst_ref(file, &self.root_dir, &r);
                if resolved.is_file() {
                    let expanded = self.expand_file_for_analysis(&resolved, visited);
                    if !expanded.is_empty() {
                        out.push_str(&expanded);
                        out.push('\n');
                    }
                }
            }
        }
        out
    }
}

/// Resolve a user-supplied path (`.typ` file, `.slide` package, or project directory)
/// into the concrete entrypoint file path.
pub fn resolve_presentation_entrypoint(requested: &Path) -> crate::error::Result<PathBuf> {
    if requested.is_file() {
        return Ok(requested.to_path_buf());
    }
    if !requested.exists() {
        return Err(crate::error::SlideError::NotFound(format!(
            "Presentation path does not exist: {}",
            requested.display()
        )));
    }
    if !requested.is_dir() {
        return Err(crate::error::SlideError::NotFound(format!(
            "Unsupported presentation path: {}",
            requested.display()
        )));
    }

    // 1. Standard priority entrypoint names directly in the directory
    for name in STANDARD_ENTRYPOINT_NAMES {
        let candidate = requested.join(name);
        if candidate.is_file() {
            return Ok(candidate);
        }
    }

    // 2. Direct `.typ` files in `requested`
    let mut direct_typ_files: Vec<PathBuf> = std::fs::read_dir(requested)?
        .filter_map(std::result::Result::ok)
        .map(|e| e.path())
        .filter(|p| p.is_file() && p.extension().and_then(|e| e.to_str()) == Some("typ"))
        .collect();
    direct_typ_files.sort();

    if direct_typ_files.len() == 1 {
        return Ok(direct_typ_files.into_iter().next().unwrap());
    }

    if direct_typ_files.len() > 1 {
        // Filter out leaf `.typ` files that are imported/included by another `.typ` file in the project
        let mut referenced: BTreeSet<PathBuf> = BTreeSet::new();
        for entry in walkdir::WalkDir::new(requested)
            .max_depth(4)
            .into_iter()
            .filter_entry(|e| !is_ignored_path(e.path()))
            .filter_map(std::result::Result::ok)
        {
            let p = entry.path();
            if p.is_file()
                && p.extension().and_then(|e| e.to_str()) == Some("typ")
                && let Ok(src) = std::fs::read_to_string(p)
            {
                for r in extract_local_typst_refs(&src) {
                    let resolved = resolve_typst_ref(p, requested, &r);
                    referenced.insert(canonical_or_normalized(&resolved));
                }
            }
        }

        let root_candidates: Vec<PathBuf> = direct_typ_files
            .iter()
            .filter(|p| !referenced.contains(&canonical_or_normalized(p)))
            .cloned()
            .collect();

        if root_candidates.len() == 1 {
            return Ok(root_candidates.into_iter().next().unwrap());
        }

        let listed: Vec<String> = direct_typ_files
            .iter()
            .filter_map(|p| p.file_name().and_then(|n| n.to_str()).map(String::from))
            .collect();
        return Err(crate::error::SlideError::Compilation(format!(
            "Multiple Typst files found in {} ({}); please specify the entrypoint file explicitly.",
            requested.display(),
            listed.join(", ")
        )));
    }

    // 3. Fallback: check `.slide` packages directly in `requested`
    for slide_name in ["slides.slide", "presentation.slide"] {
        let candidate = requested.join(slide_name);
        if candidate.is_file() {
            return Ok(candidate);
        }
    }
    let mut slide_files: Vec<PathBuf> = std::fs::read_dir(requested)?
        .filter_map(std::result::Result::ok)
        .map(|e| e.path())
        .filter(|p| p.is_file() && p.extension().and_then(|e| e.to_str()) == Some("slide"))
        .collect();
    slide_files.sort();
    if slide_files.len() == 1 {
        return Ok(slide_files.into_iter().next().unwrap());
    }

    Err(crate::error::SlideError::NotFound(format!(
        "No Typst (.typ) or Slide (.slide) presentation found in directory: {}",
        requested.display()
    )))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn test_extract_local_typst_refs_ignores_packages_and_comments() {
        let src = r#"
// #import "commented.typ": *
/*
  #include "block_comment.typ"
*/
#import "@preview/cetz:0.2.2": canvas
#import "theme/layout.typ": *
#include "chapters/intro.typ"
#{
  import "utils/helpers.typ": badge
}
"#;
        let refs = extract_local_typst_refs(src);
        assert_eq!(
            refs,
            vec![
                "theme/layout.typ".to_string(),
                "chapters/intro.typ".to_string(),
                "utils/helpers.typ".to_string(),
            ]
        );
    }

    #[test]
    fn test_module_graph_discover_hash_and_analysis() {
        let tmp = TempDir::new().unwrap();
        let root = tmp.path();
        std::fs::create_dir_all(root.join("chapters")).unwrap();
        std::fs::create_dir_all(root.join("components")).unwrap();

        std::fs::write(
            root.join("deck.typ"),
            r#"#import "components/box.typ": callout
#include "chapters/ch1.typ"
"#,
        )
        .unwrap();
        std::fs::write(
            root.join("chapters/ch1.typ"),
            r#"#import "../components/box.typ": callout
= Chapter 1
#speaker-note[Hello from chapter 1]
"#,
        )
        .unwrap();
        std::fs::write(
            root.join("components/box.typ"),
            "#let callout(body) = block(body)\n",
        )
        .unwrap();

        let graph = ModuleGraph::discover(&root.join("deck.typ"));
        assert!(graph.missing.is_empty());
        assert_eq!(graph.modules.len(), 2);

        let h1 = graph.combined_source_hash().unwrap();
        std::fs::write(
            root.join("components/box.typ"),
            "#let callout(body) = block(fill: blue, body)\n",
        )
        .unwrap();
        let h2 = graph.combined_source_hash().unwrap();
        assert_ne!(h1, h2, "editing a sub-module must invalidate combined hash");

        let combined = graph.combined_source_for_analysis();
        assert!(combined.contains("Hello from chapter 1"));
    }

    #[test]
    fn test_resolve_presentation_entrypoint_filters_imported_leaves() {
        let tmp = TempDir::new().unwrap();
        let root = tmp.path();
        std::fs::write(
            root.join("deck.typ"),
            "#include \"ch1.typ\"\n#include \"ch2.typ\"\n",
        )
        .unwrap();
        std::fs::write(root.join("ch1.typ"), "= Ch1\n").unwrap();
        std::fs::write(root.join("ch2.typ"), "= Ch2\n").unwrap();

        let resolved = resolve_presentation_entrypoint(root).unwrap();
        assert_eq!(resolved.file_name().unwrap(), "deck.typ");
    }

    #[test]
    fn test_resolve_presentation_entrypoint_prefers_main_typ() {
        let tmp = TempDir::new().unwrap();
        let root = tmp.path();
        std::fs::write(root.join("main.typ"), "= Main\n").unwrap();
        std::fs::write(root.join("other.typ"), "= Other\n").unwrap();

        let resolved = resolve_presentation_entrypoint(root).unwrap();
        assert_eq!(resolved.file_name().unwrap(), "main.typ");
    }

    #[test]
    fn test_multifile_unencrypted_and_encrypted_pack_unpack_preserves_submodules() {
        let tmp = TempDir::new().unwrap();
        let proj = tmp.path().join("proj");
        std::fs::create_dir_all(proj.join("chapters")).unwrap();
        std::fs::write(proj.join("deck.typ"), "#include \"chapters/ch1.typ\"\n").unwrap();
        std::fs::write(
            proj.join("chapters/ch1.typ"),
            "= Chapter One\nHello submodule!\n",
        )
        .unwrap();

        let deck = crate::model::SlideDeck {
            title: "Multi-File Deck".to_string(),
            slides: vec![],
            default_animation: "fade".to_string(),
            default_theme: None,
        };

        // 1. Unencrypted .slide
        let unenc_slide = tmp.path().join("deck.slide");
        crate::package::pack_deck_with_source_and_assets(
            &deck,
            Some(&proj),
            &unenc_slide,
            true,
            Some(&proj.join("deck.typ")),
        )
        .unwrap();

        let unpack_dir = tmp.path().join("unpacked_unenc");
        let entry = crate::package::unpack_package_to_dir(&unenc_slide, &unpack_dir).unwrap();
        assert_eq!(entry.file_name().unwrap(), "deck.typ");
        assert!(unpack_dir.join("chapters/ch1.typ").is_file());

        // 2. Encrypted .slide
        let (enc_bytes, _mnemonic) =
            crate::security::EncryptedSlideContainer::pack_software_with_source(
                &deck,
                Some(&proj),
                "test-pass-123",
                crate::security::AuthMode::Passphrase,
                None,
                true,
            )
            .unwrap();

        let container = crate::security::EncryptedSlideContainer::parse(&enc_bytes).unwrap();
        let (_dec_deck, asset_store) = container.decrypt_with_secret("test-pass-123").unwrap();
        assert!(asset_store.contains("deck.typ"));
        assert!(asset_store.contains("chapters/ch1.typ"));
    }
}
