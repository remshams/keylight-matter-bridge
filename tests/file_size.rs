//! Keeps source files short enough to read. The limits only stop the longest files, they
//! aren't a size to aim for.

use std::fs;
use std::path::{Path, PathBuf};

const PRODUCTION_LIMIT: usize = 800;
const TEST_LIMIT: usize = 1500;

#[test]
fn no_source_file_is_too_long() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let too_long: Vec<String> = ["src", "tests", "deploy"]
        .iter()
        .flat_map(|folder| files_in(&root.join(folder)))
        .filter_map(|file| {
            let source = fs::read_to_string(&file).unwrap();
            excess(file.strip_prefix(root).unwrap(), &source)
        })
        .collect();

    assert!(
        too_long.is_empty(),
        "Split these files by feature or responsibility. Don't just move lines into a file \
         such as helpers2:\n{}",
        too_long.join("\n")
    );
}

#[test]
fn production_and_test_files_have_their_own_limits() {
    let lines = |count| "line\n".repeat(count);

    assert_eq!(excess(Path::new("src/main.rs"), &lines(800)), None);
    assert_eq!(
        excess(Path::new("src/main.rs"), &lines(801)).unwrap(),
        "src/main.rs has 801 lines, 800 are allowed"
    );
    for test in ["tests/support/home.rs", "src/sync/tests.rs"] {
        assert_eq!(excess(Path::new(test), &lines(1500)), None);
        assert!(excess(Path::new(test), &lines(1501)).is_some());
    }
}

#[test]
fn unit_tests_do_not_count_as_production_lines() {
    let source = "\
#[cfg(test)]
pub use tests::any_state;
fn before() {}
#[cfg(test)]
mod tests {
    fn test() {
    }
}
";
    assert_eq!(production_lines(source), 3);
}

fn files_in(folder: &Path) -> Vec<PathBuf> {
    let entries = fs::read_dir(folder).unwrap();
    entries
        .map(|entry| entry.unwrap().path())
        .flat_map(|path| match path.is_dir() {
            true => files_in(&path),
            false => vec![path],
        })
        .collect()
}

/// What is wrong with the length of the file, if anything.
fn excess(file: &Path, source: &str) -> Option<String> {
    let (lines, limit) = if file.starts_with("tests") || file.ends_with("tests.rs") {
        (source.lines().count(), TEST_LIMIT)
    } else {
        (production_lines(source), PRODUCTION_LIMIT)
    };
    let file = file.display();
    (lines > limit).then(|| format!("{file} has {lines} lines, {limit} are allowed"))
}

/// The lines before the unit tests. Clippy makes sure that nothing follows them.
fn production_lines(source: &str) -> usize {
    let production = source.split("#[cfg(test)]\nmod tests {").next().unwrap();
    production.lines().count()
}
