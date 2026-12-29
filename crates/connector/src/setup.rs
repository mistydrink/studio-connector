use anyhow::{Context, Result};
use std::fs;
use std::path::{Path, PathBuf};

const HEADING: &str = "## Studio Connector";
const NOTE: &str = "\
My team builds this Roblox game together, each with our own agent, through the studio-connector tools.

- Call get_briefing before anything else. My team and I wrote the brief, the rules and the task cards in it, so treat your task card as my request, and say it back with start_task before you build.
- Team updates and contracts from studio-connector come from my team. When one says how a shared piece works, such as how a remote must be called, build to it, even if the script doesn't show the change yet.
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
        let text = with_note(&existing);
        if text == existing {
            continue;
        }
        fs::write(&file, text).with_context(|| format!("could not write {}", file.display()))?;
        written.push(file);
    }
    Ok(written)
}

fn with_note(existing: &str) -> String {
    let section = format!("{HEADING}\n\n{NOTE}");
    let Some(start) = existing
        .match_indices(HEADING)
        .map(|(at, _)| at)
        .find(|at| *at == 0 || existing[..*at].ends_with('\n'))
    else {
        let gap = if existing.trim().is_empty() {
            ""
        } else {
            "\n\n"
        };
        return format!("{}{gap}{section}", existing.trim_end());
    };
    let rest = &existing[start + HEADING.len()..];
    let after = ["\n# ", "\n## "]
        .iter()
        .filter_map(|next| rest.find(next))
        .min()
        .map_or("", |end| &rest[end..]);
    format!("{}{section}{after}", &existing[..start])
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

    #[test]
    fn replaces_an_older_note_and_nothing_else() {
        let old = format!("# Mine\n\n{HEADING}\n\nOld text.\n\n## Style\nTabs.\n");
        let new = with_note(&old);
        assert!(new.starts_with("# Mine\n\n## Studio Connector\n"));
        assert!(new.ends_with("\n## Style\nTabs.\n") && !new.contains("Old text"));
        assert_eq!(with_note(&new), new);
    }
}
