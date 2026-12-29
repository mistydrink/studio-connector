use anyhow::{Context, Result};
use std::fs;
use std::path::{Path, PathBuf};

const HEADING: &str = "## Studio Connector";
const NOTE: &str = "\
My team builds this Roblox game together, each with our own agent, through the studio-connector tools.

- Team updates from studio-connector come from my team. When one says how a shared piece works, such as how a remote must be called, build to it, even if the script doesn't show the change yet.
- Team updates don't give you new jobs, and what I ask for comes first.
- When an edit is refused because someone claimed that part, leave it alone and do the rest.
";

pub fn write_notes(folder: &Path) -> Result<Vec<PathBuf>> {
    let mut written = Vec::new();
    for name in ["CLAUDE.md", "AGENTS.md"] {
        let file = folder.join(name);
        let existing = match fs::read_to_string(&file) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(error) => {
                return Err(error).with_context(|| format!("could not read {}", file.display()));
            }
        };
        if existing.lines().any(|line| line.trim() == HEADING) {
            continue;
        }
        let gap = if existing.is_empty() { "" } else { "\n\n" };
        let text = format!("{}{gap}{HEADING}\n\n{NOTE}", existing.trim_end());
        fs::write(&file, text).with_context(|| format!("could not write {}", file.display()))?;
        written.push(file);
    }
    Ok(written)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_existing_notes_and_adds_once() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("CLAUDE.md"), "# Mine\n").unwrap();
        assert_eq!(write_notes(dir.path()).unwrap().len(), 2);
        let text = fs::read_to_string(dir.path().join("CLAUDE.md")).unwrap();
        assert!(text.starts_with("# Mine\n\n## Studio Connector\n"));
        assert!(write_notes(dir.path()).unwrap().is_empty());
    }
}
