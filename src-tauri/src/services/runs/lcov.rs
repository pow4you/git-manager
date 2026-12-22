//! Reading the LCOV files most test tools can write (vitest, jest, pytest-cov, cargo-llvm-cov)
//! after a command ran: which definitions it ran, by file.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};

use crate::core::store::repo_key;
use super::coverage::Ran;
use crate::services::changes::symbols;

/// Where the tools put their LCOV file, below the folder they ran in.
const FILES: [&str; 5] = [
    "coverage/lcov.info",
    "lcov.info",
    "coverage.lcov",
    "target/lcov.info",
    "target/llvm-cov/lcov.info",
];

/// What an LCOV file says about one source file.
#[derive(Default, Debug, PartialEq)]
struct Lines {
    /// First lines of the functions that ran; None when the file lists no functions.
    functions: Option<BTreeSet<u32>>,
    /// Lines that ran.
    lines: BTreeSet<u32>,
}

/// Read an LCOV file: what ran, by the source path as written there.
fn parse(text: &str) -> BTreeMap<String, Lines> {
    let mut out: BTreeMap<String, Lines> = BTreeMap::new();
    let mut file = String::new();
    // Where each function of the current file starts, by name.
    let mut starts: HashMap<&str, u32> = HashMap::new();
    for line in text.lines() {
        let Some((what, value)) = line.trim().split_once(':') else { continue };
        let mut parts = value.split(',');
        let (first, last) = (parts.next().unwrap_or_default(), value.rsplit(',').next().unwrap_or_default());
        match what {
            "SF" => {
                file = value.replace('\\', "/");
                starts.clear();
                out.entry(file.clone()).or_default();
            }
            // `FN:line,name` or `FN:line,end,name`; a name may hold commas itself.
            "FN" => {
                if let Ok(at) = first.parse() {
                    starts.insert(last, at);
                    out.entry(file.clone()).or_default().functions.get_or_insert_default();
                }
            }
            "FNDA" if first != "0" => {
                if let Some(&at) = starts.get(last) {
                    out.entry(file.clone()).or_default().functions.get_or_insert_default().insert(at);
                }
            }
            "DA" => {
                let hits = parts.next().unwrap_or_default();
                if let (Ok(at), false) = (first.parse(), hits == "0") {
                    out.entry(file.clone()).or_default().lines.insert(at);
                }
            }
            _ => {}
        }
    }
    out
}

/// The definitions of a file that ran. A function's first line runs when the file is loaded, so
/// without a list of functions that line alone does not count.
fn definitions(path: &str, text: &str, ran: &Lines) -> BTreeSet<String> {
    let all = symbols::symbols(path, text);
    let around = |line: u32| all.iter().filter(move |s| s.start <= line && line <= s.end).min_by_key(|s| s.end - s.start);
    match &ran.functions {
        Some(starts) => starts.iter().filter_map(|&l| around(l)).map(|s| s.name.clone()).collect(),
        None => ran
            .lines
            .iter()
            .filter_map(|&l| around(l).filter(|s| s.start < l))
            .map(|s| s.name.clone())
            .collect(),
    }
}

/// The tracked file an LCOV path means: absolute, or relative to the folder the tool ran in.
fn tracked<'a>(source: &str, folder: &str, files: &'a [String]) -> Option<&'a String> {
    let key = repo_key(Path::new(source));
    let own = key.strip_prefix(&format!("{folder}/")).unwrap_or(&key).trim_start_matches("./");
    let same = |f: &&String| repo_key(Path::new(f)) == own;
    files.iter().find(same).or_else(|| {
        // Below a folder of the repository, when only one file ends that way.
        let end = format!("/{own}");
        let mut found = files.iter().filter(|f| repo_key(Path::new(f)).ends_with(&end));
        found.next().filter(|_| found.next().is_none())
    })
}

/// The LCOV files below `folder` and its folders `inside`.
fn places(folder: &Path, inside: &[String]) -> Vec<PathBuf> {
    std::iter::once("")
        .chain(inside.iter().map(String::as_str))
        .flat_map(|d| FILES.iter().map(move |f| folder.join(d).join(f)))
        .filter(|p| p.is_file())
        .collect()
}

/// Folders a tool may have run in: the ones that hold a manifest.
fn projects(files: &[String]) -> Vec<String> {
    let manifest = |f: &&String| {
        let name = f.rsplit('/').next().unwrap_or(f);
        ["package.json", "Cargo.toml", "pyproject.toml", "go.mod"].contains(&name)
    };
    files.iter().filter(manifest).filter_map(|f| Some(f.rsplit_once('/')?.0.to_string())).collect()
}

/// Remove the LCOV files of an earlier run, so that they are not read as this one's.
pub(super) fn clear(folder: &Path, files: &[String]) {
    for p in places(folder, &projects(files)) {
        let _ = std::fs::remove_file(p);
    }
}

/// What the command that just ran in `folder` covered, if it wrote an LCOV file. `files` are the
/// tracked ones.
pub(super) fn read(folder: &Path, files: &[String]) -> Option<Ran> {
    let base = repo_key(folder);
    let found = places(folder, &projects(files));
    if found.is_empty() {
        return None;
    }
    let mut out = Ran::new();
    for text in found.iter().filter_map(|p| std::fs::read_to_string(p).ok()) {
        for (source, ran) in parse(&text) {
            let Some(path) = tracked(&source, &base, files) else { continue };
            let code = std::fs::read_to_string(folder.join(path)).unwrap_or_default();
            let names = definitions(path, &code, &ran);
            if !names.is_empty() {
                out.entry(path.clone()).or_default().extend(names);
            }
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lcov_tells_which_definitions_ran() {
        let code = "export function used() {\n  return 1;\n}\nexport function idle() {\n  return 2;\n}\n";
        let ran = |lcov: &str| definitions("src/a.ts", code, &parse(lcov)["src/a.ts"]);
        let used = BTreeSet::from(["used".to_string()]);
        // With functions listed, their counts decide.
        assert_eq!(ran("SF:src/a.ts\nFN:1,used\nFN:4,6,idle\nFNDA:3,used\nFNDA:0,idle\nDA:1,1\nDA:4,1\nend_of_record\n"), used);
        // Without, a first line that ran only means the file was loaded.
        assert_eq!(ran("SF:src/a.ts\nDA:1,1\nDA:2,3\nDA:4,1\nDA:5,0\nend_of_record\n"), used);
    }

    #[test]
    fn a_covered_path_is_found_absolute_or_below_a_folder() {
        let files: Vec<String> = ["web/src/a.ts", "web/src/b.ts", "api/src/b.ts"].map(String::from).to_vec();
        let at = |p: &str| tracked(p, "c:/runs/x", &files).map(String::as_str);
        assert_eq!(at("c:/runs/x/web/src/a.ts"), Some("web/src/a.ts"));
        assert_eq!(at("src/a.ts"), Some("web/src/a.ts"));
        assert_eq!(at("src/b.ts"), None);
    }
}
