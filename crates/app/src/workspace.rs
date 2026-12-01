//! Naming and validating the folder a "save as" creates.
//!
//! A project is a folder, so saving a new one is two decisions: where it goes and what it is
//! called. The parent folder is chosen in a file dialog; the name is typed in the save window and
//! the folder is created from it. Keeping the rules here makes them testable without a display.

use std::path::{Path, PathBuf};

use thiserror::Error;

/// The folder a save will write into: `<parent>/<name>`.
///
/// An existing folder is accepted only when it already holds a SlickBI project, which is how a
/// user deliberately overwrites a named workspace. Anything else would scatter project files into
/// a folder that holds something else.
///
/// # Errors
///
/// Returns [`WorkspaceNameError`] for a blank name, a name that is not a single path segment, a
/// path that exists as a file, or a folder that exists and is not a project.
pub fn workspace_path(parent: &Path, name: &str) -> Result<PathBuf, WorkspaceNameError> {
    let name = name.trim();
    if name.is_empty() {
        return Err(WorkspaceNameError::Empty);
    }
    if name == "."
        || name == ".."
        || name.ends_with('.')
        || name.contains(['/', '\\', ':', '\0'])
        || name.chars().any(char::is_control)
    {
        return Err(WorkspaceNameError::NotASingleName(name.to_owned()));
    }

    let dir = parent.join(name);
    if dir.exists() {
        if !dir.is_dir() {
            return Err(WorkspaceNameError::NotAFolder(dir));
        }
        if !dir.join(slickbi_workbook::PROJECT_FILE).is_file() {
            return Err(WorkspaceNameError::FolderInUse(dir));
        }
    }
    Ok(dir)
}

/// A name to offer in the save window, derived from the workbook's title.
///
/// The suggestion is only a starting point: the field is editable, and the folder is created from
/// whatever the user leaves there.
pub fn workspace_name_suggestion(workbook_name: &str) -> String {
    let mut out = String::new();
    let mut pending_dash = false;
    for character in workbook_name.chars() {
        if character.is_ascii_alphanumeric() {
            if pending_dash && !out.is_empty() {
                out.push('-');
            }
            out.push(character.to_ascii_lowercase());
            pending_dash = false;
        } else {
            pending_dash = true;
        }
    }
    let out = out.trim_matches('-').to_owned();
    if out.is_empty() {
        "project".to_owned()
    } else {
        out
    }
}

/// Why a typed workspace name cannot be used.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum WorkspaceNameError {
    /// The name is blank.
    #[error("give the project a name")]
    Empty,
    /// The name would not be a single folder name.
    #[error("'{0}' cannot be a folder name; it may not contain / \\ : or end with a dot")]
    NotASingleName(String),
    /// Something that is not a folder already has that path.
    #[error("'{}' already exists and is not a folder", .0.display())]
    NotAFolder(PathBuf),
    /// A folder exists there and is not a SlickBI project.
    #[error(
        "'{}' already exists and is not a SlickBI project; choose another name",
        .0.display()
    )]
    FolderInUse(PathBuf),
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static COUNTER: AtomicUsize = AtomicUsize::new(0);

    fn temp(label: &str) -> PathBuf {
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "slickbi-workspace-{label}-{}-{n}",
            std::process::id()
        ));
        std::fs::remove_dir_all(&path).ok();
        std::fs::create_dir_all(&path).expect("creates");
        path
    }

    #[test]
    fn a_new_name_becomes_a_child_folder_of_the_chosen_parent() {
        let parent = temp("new");
        let path = workspace_path(&parent, "example-report").expect("a usable name");
        assert_eq!(path, parent.join("example-report"));
        assert!(!path.exists(), "nothing is created until the save");
        std::fs::remove_dir_all(parent).ok();
    }

    #[test]
    fn the_name_is_trimmed() {
        let parent = temp("trim");
        let path = workspace_path(&parent, "  annual review  ").expect("a usable name");
        assert_eq!(path, parent.join("annual review"));
        std::fs::remove_dir_all(parent).ok();
    }

    #[test]
    fn a_blank_name_is_refused() {
        let parent = temp("blank");
        assert_eq!(
            workspace_path(&parent, "   ").expect_err("must fail"),
            WorkspaceNameError::Empty
        );
        std::fs::remove_dir_all(parent).ok();
    }

    #[test]
    fn a_name_that_is_not_one_folder_is_refused() {
        let parent = temp("segments");
        for name in [
            "../escape",
            "nested/name",
            "nested\\name",
            "C:name",
            "..",
            ".",
            "trailing.",
            "line\nbreak",
        ] {
            assert!(
                matches!(
                    workspace_path(&parent, name),
                    Err(WorkspaceNameError::NotASingleName(_))
                ),
                "{name:?} was accepted"
            );
        }
        std::fs::remove_dir_all(parent).ok();
    }

    #[test]
    fn an_existing_folder_that_is_not_a_project_is_refused() {
        let parent = temp("in-use");
        std::fs::create_dir_all(parent.join("photos")).expect("creates");
        std::fs::write(parent.join("photos/cat.jpg"), b"x").expect("writes");

        let error = workspace_path(&parent, "photos").expect_err("must fail");
        assert!(matches!(error, WorkspaceNameError::FolderInUse(_)));
        std::fs::remove_dir_all(parent).ok();
    }

    #[test]
    fn an_existing_project_folder_is_accepted_so_a_save_can_replace_it() {
        let parent = temp("existing");
        let project = parent.join("example-report");
        std::fs::create_dir_all(&project).expect("creates");
        std::fs::write(project.join(slickbi_workbook::PROJECT_FILE), "{}").expect("writes");

        assert_eq!(
            workspace_path(&parent, "example-report").expect("accepted"),
            project
        );
        std::fs::remove_dir_all(parent).ok();
    }

    #[test]
    fn a_file_with_the_chosen_name_is_refused() {
        let parent = temp("file");
        std::fs::write(parent.join("notes"), b"x").expect("writes");
        let error = workspace_path(&parent, "notes").expect_err("must fail");
        assert!(matches!(error, WorkspaceNameError::NotAFolder(_)));
        std::fs::remove_dir_all(parent).ok();
    }

    #[test]
    fn a_suggestion_is_lowercase_words_joined_by_dashes() {
        assert_eq!(
            workspace_name_suggestion("Example Report"),
            "example-report"
        );
        assert_eq!(workspace_name_suggestion("Q4 — Sales!"), "q4-sales");
        assert_eq!(workspace_name_suggestion("   "), "project");
        assert_eq!(workspace_name_suggestion("Café"), "caf");
    }
}
