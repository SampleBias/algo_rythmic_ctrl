use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct SetFile {
    pub filename: String,
    pub contents: String,
}

#[derive(Debug, Clone)]
pub struct KnowledgeBase {
    pub files: Vec<SetFile>,
}

const VALID_EXTENSIONS: &[&str] = &["js", "strudel", "txt", "tidal"];
const SKIP_DIRECTORIES: &[&str] = &[".git", "node_modules", "target", ".algo_rythmic_ctrl"];
const MAX_FILE_BYTES: u64 = 65536;
const MAX_CONTEXT_BYTES: usize = 262144;

impl KnowledgeBase {
    pub fn new() -> Self {
        Self { files: Vec::new() }
    }

    pub fn load_directory(&mut self, dir: &Path) -> Result<usize, Box<dyn std::error::Error>> {
        let mut loaded = 0;
        self.scan_recursive(dir, &mut loaded)?;
        Ok(loaded)
    }

    fn scan_recursive(
        &mut self,
        dir: &Path,
        count: &mut usize,
    ) -> Result<(), Box<dyn std::error::Error>> {
        if !dir.is_dir() {
            return Err(format!("'{}' is not a directory", dir.display()).into());
        }

        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let path = entry.path();
            if entry.file_type()?.is_symlink() {
                continue;
            }
            if path.is_dir() {
                if path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| SKIP_DIRECTORIES.contains(&n))
                {
                    continue;
                }
                self.scan_recursive(&path, count)?;
            } else if is_valid_file(&path) {
                self.load_file(&path)?;
                *count += 1;
            }
        }
        Ok(())
    }

    pub fn load_file(&mut self, path: &Path) -> Result<(), Box<dyn std::error::Error>> {
        if !path.is_file() {
            return Err(format!("'{}' is not a file", path.display()).into());
        }
        if fs::metadata(path)?.len() > MAX_FILE_BYTES {
            return Err(format!(
                "Reference '{}' is over 64 KiB; choose a smaller set file.",
                path.display()
            )
            .into());
        }
        let contents = fs::read_to_string(path)?;
        if contents.len() + self.files.iter().map(|f| f.contents.len()).sum::<usize>()
            > MAX_CONTEXT_BYTES
        {
            return Err("Set references exceed 256 KiB. Load only the relevant tracks.".into());
        }
        self.files.push(SetFile {
            filename: path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
            contents,
        });
        Ok(())
    }

    pub fn file_count(&self) -> usize {
        self.files.len()
    }

    pub fn file_list(&self) -> Vec<&str> {
        self.files.iter().map(|f| f.filename.as_str()).collect()
    }

    pub fn to_context_string(&self) -> String {
        if self.files.is_empty() {
            return String::new();
        }

        let mut ctx = String::from("\n\n--- PERFORMER'S SET FILES ---\n");
        for f in &self.files {
            ctx.push_str(&format!("\n### {}\n```\n{}\n```\n", f.filename, f.contents));
        }
        ctx.push_str("--- END SET FILES ---\n");
        ctx
    }
}

fn is_valid_file(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| VALID_EXTENSIONS.contains(&ext))
}

pub fn resolve_set_path(path: &PathBuf) -> PathBuf {
    if path.is_absolute() {
        path.clone()
    } else {
        std::env::current_dir()
            .unwrap_or_else(|_| PathBuf::from("."))
            .join(path)
    }
}
