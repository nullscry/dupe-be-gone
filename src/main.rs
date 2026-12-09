use clap::Parser;
use rayon::prelude::*;
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    error::Error,
    fs,
    io::{self, BufRead, Read},
    path::{Path, PathBuf},
};

/// A simple CLI to recursively find and remove duplicate files.
#[derive(Parser, Debug)]
#[command(name = "dupe-be-gone", author = "nullscry", version, about, long_about = None)]
struct Args {
    /// Directory to search recursively for duplicate files.
    #[arg(value_name = "DIR")]
    directory: PathBuf,

    /// Also treat files in different directories as duplicates of each other.
    /// By default, only files within the same directory are compared.
    #[arg(short, long)]
    combined: bool,

    /// Don't print progress messages.
    #[arg(short, long)]
    silent: bool,

    /// Number of threads to use for hashing. Higher values can speed up the
    /// search, but also use more resources.
    #[arg(short, long, default_value_t = 128)]
    threads: usize,
}

type Hash = [u8; 32];

/// Recursively collect every regular file under `dir`.
///
/// Symlinks are skipped, never followed: following them could report a link
/// and its own target as duplicates (deleting the real file), and a symlink
/// loop would recurse forever. Other special files (FIFOs, sockets, devices)
/// are skipped too, since reading them can block or never end.
/// Subdirectories that can't be read are reported and skipped.
fn collect_files(dir: &Path, files: &mut Vec<PathBuf>) -> io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        let file_type = entry.file_type()?;
        if file_type.is_dir() {
            if let Err(e) = collect_files(&path, files) {
                eprintln!("Skipping directory {}: {}", path.display(), e);
            }
        } else if file_type.is_file() {
            files.push(path);
        }
    }
    Ok(())
}

/// SHA-256 of a file's contents.
fn hash_file(path: &Path) -> io::Result<Hash> {
    let mut file = fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0; 64 * 1024];
    loop {
        match file.read(&mut buffer) {
            Ok(0) => break,
            Ok(n) => hasher.update(&buffer[..n]),
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        }
    }
    Ok(hasher.finalize().into())
}

/// Group files with identical contents. Unless `combined` is set, only files
/// in the same directory are grouped together. Files that can't be read are
/// reported and left out. Returns only groups with more than one file, sorted
/// so the output is stable between runs.
fn find_duplicates(
    files: Vec<PathBuf>,
    combined: bool,
    num_threads: usize,
) -> Result<Vec<Vec<PathBuf>>, rayon::ThreadPoolBuildError> {
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(num_threads)
        .build()?;

    let hashed: Vec<(PathBuf, io::Result<Hash>)> = pool.install(|| {
        files
            .into_par_iter()
            .map(|path| {
                let hash = hash_file(&path);
                (path, hash)
            })
            .collect()
    });

    // The directory is part of the grouping key, not mixed into the hash, so
    // contents and paths can never run together and collide.
    let mut groups: HashMap<(Option<PathBuf>, Hash), Vec<PathBuf>> = HashMap::new();
    for (path, hash) in hashed {
        match hash {
            Ok(hash) => {
                let dir = if combined {
                    None
                } else {
                    path.parent().map(Path::to_path_buf)
                };
                groups.entry((dir, hash)).or_default().push(path);
            }
            Err(e) => eprintln!("Skipping {}: {}", path.display(), e),
        }
    }

    let mut duplicates: Vec<Vec<PathBuf>> = groups
        .into_values()
        .filter(|group| group.len() > 1)
        .map(|mut group| {
            group.sort();
            group
        })
        .collect();
    duplicates.sort();
    Ok(duplicates)
}

/// Ask which of `count` files to keep, re-asking until the answer is a number
/// from 0 (keep all) to `count`. Returns `None` if input ends first.
fn ask_which_to_keep(input: &mut impl BufRead, count: usize) -> io::Result<Option<usize>> {
    let mut line = String::new();
    loop {
        line.clear();
        if input.read_line(&mut line)? == 0 {
            return Ok(None);
        }
        match line.trim().parse::<usize>() {
            Ok(n) if n <= count => return Ok(Some(n)),
            _ => eprintln!("Please enter a number from 0 to {}.", count),
        }
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    let args = Args::parse();
    let target_dir = args.directory.as_path();

    if !target_dir.is_dir() {
        eprintln!("{} is not a directory.", target_dir.display());
        std::process::exit(1);
    }

    if !args.silent {
        println!("Gathering all files...");
    }
    let mut all_files = Vec::new();
    collect_files(target_dir, &mut all_files)?;

    if !args.silent {
        println!("Finding duplicates...");
    }
    let duplicates = find_duplicates(all_files, args.combined, args.threads)?;

    if duplicates.is_empty() {
        if !args.silent {
            println!("No duplicates found!");
        }
        return Ok(());
    }

    if !args.silent {
        println!("Starting duplicate cleaning procedure!");
    }

    let mut marked_files = Vec::new();
    let mut stdin = io::stdin().lock();

    for files in &duplicates {
        println!("0: <TO KEEP ALL>");
        for (i, file) in files.iter().enumerate() {
            println!("{}: {}", i + 1, file.display());
        }
        println!("Enter the number of the file you'd like TO KEEP: ");

        let Some(choice) = ask_which_to_keep(&mut stdin, files.len())? else {
            println!("Input ended. Exiting without deleting anything.");
            return Ok(());
        };

        if choice != 0 {
            for (i, file) in files.iter().enumerate() {
                if i + 1 != choice {
                    if !args.silent {
                        println!("Marking file for deletion: {}", file.display());
                    }
                    marked_files.push(file);
                }
            }
        }
        println!();
    }

    for file in marked_files {
        match fs::remove_file(file) {
            Ok(()) => {
                if !args.silent {
                    println!("Deleted file {}", file.display());
                }
            }
            Err(e) => eprintln!("Could not delete {}: {}", file.display(), e),
        }
    }

    if !args.silent {
        println!("Finished cleaning dupes!");
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;
    use tempfile::TempDir;

    fn write(dir: &Path, rel: &str, contents: &str) -> PathBuf {
        let path = dir.join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, contents).unwrap();
        path
    }

    fn duplicates_in(dir: &Path, combined: bool) -> Vec<Vec<PathBuf>> {
        let mut files = Vec::new();
        collect_files(dir, &mut files).unwrap();
        find_duplicates(files, combined, 2).unwrap()
    }

    #[test]
    fn finds_duplicates_in_same_directory() {
        let tmp = TempDir::new().unwrap();
        let a = write(tmp.path(), "a.txt", "same");
        let b = write(tmp.path(), "b.txt", "same");
        write(tmp.path(), "c.txt", "different");

        assert_eq!(duplicates_in(tmp.path(), false), vec![vec![a, b]]);
    }

    #[test]
    fn default_mode_only_compares_within_a_directory() {
        let tmp = TempDir::new().unwrap();
        let a = write(tmp.path(), "x/a.txt", "same");
        let b = write(tmp.path(), "y/b.txt", "same");

        assert!(duplicates_in(tmp.path(), false).is_empty());
        assert_eq!(duplicates_in(tmp.path(), true), vec![vec![a, b]]);
    }

    #[test]
    fn hash_matches_sha256_of_contents() {
        let tmp = TempDir::new().unwrap();
        let small = tmp.path().join("small");
        fs::write(&small, "hello\n").unwrap();
        assert_eq!(
            hex(&hash_file(&small).unwrap()),
            "5891b5b522d5df086d0ff0b110fbd9d21bb4fc7163af34d08286a2e846f6be03"
        );
        // Larger than the read buffer, so it is hashed in several chunks.
        let large = tmp.path().join("large");
        fs::write(&large, vec![b'a'; 200_000]).unwrap();
        assert_eq!(
            hex(&hash_file(&large).unwrap()),
            "2287d207f24a941ff3b56c04c8a25ad56b63e3023207b3bb5b4ac0c9869d74be"
        );
    }

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().map(|b| format!("{b:02x}")).collect()
    }

    #[test]
    fn hash_depends_only_on_contents() {
        // Regression: the directory path used to be appended to the hashed
        // contents, so different files in different directories could hash
        // the same (e.g. "hello" in c/c/b and "helloc/" in c/b).
        let tmp = TempDir::new().unwrap();
        let a = write(tmp.path(), "c/c/b/f1", "hello");
        let b = write(tmp.path(), "c/b/f2", "helloc/");
        let c = write(tmp.path(), "other/f3", "hello");

        assert_ne!(hash_file(&a).unwrap(), hash_file(&b).unwrap());
        assert_eq!(hash_file(&a).unwrap(), hash_file(&c).unwrap());
        assert_eq!(duplicates_in(tmp.path(), true), vec![vec![a, c]]);
    }

    #[cfg(unix)]
    #[test]
    fn symlinks_are_skipped() {
        // Regression: a symlink and its target were reported as duplicates,
        // so keeping the link deleted the real file.
        let tmp = TempDir::new().unwrap();
        write(tmp.path(), "real.txt", "precious");
        std::os::unix::fs::symlink("real.txt", tmp.path().join("link.txt")).unwrap();
        // A symlink loop must not cause infinite recursion either.
        std::os::unix::fs::symlink(".", tmp.path().join("loop")).unwrap();

        assert!(duplicates_in(tmp.path(), true).is_empty());
    }

    #[cfg(unix)]
    #[test]
    fn unreadable_files_are_skipped() {
        use std::os::unix::fs::PermissionsExt;

        let tmp = TempDir::new().unwrap();
        let a = write(tmp.path(), "a.txt", "same");
        let b = write(tmp.path(), "b.txt", "same");
        let locked = write(tmp.path(), "c.txt", "same");
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
        if fs::File::open(&locked).is_ok() {
            return; // Running as root: permissions aren't enforced.
        }

        assert_eq!(duplicates_in(tmp.path(), false), vec![vec![a, b]]);
    }

    #[test]
    fn prompt_retries_until_valid_choice() {
        let mut input = Cursor::new("abc\n5\n\n2\n");
        assert_eq!(ask_which_to_keep(&mut input, 3).unwrap(), Some(2));
    }

    #[test]
    fn prompt_accepts_zero_to_keep_all() {
        let mut input = Cursor::new("0\n");
        assert_eq!(ask_which_to_keep(&mut input, 3).unwrap(), Some(0));
    }

    #[test]
    fn prompt_returns_none_when_input_ends() {
        // Regression: end of input used to loop forever.
        let mut input = Cursor::new("not a number\n");
        assert_eq!(ask_which_to_keep(&mut input, 3).unwrap(), None);
    }
}
