#![forbid(unsafe_code)]
#![deny(missing_docs)]

//! Git integration for a project directory, through the user's own `git`.
//!
//! SlickBI never handles a credential. Every command is the system `git`, run in the project
//! directory, so the user's SSH agent, credential helper, hooks and configuration all apply, and
//! no token is ever read, stored or logged. `GIT_TERMINAL_PROMPT` is turned off so a command that
//! needs input fails with a message instead of waiting forever behind the window.
//!
//! The scope is the common flow the product promises: initialise a repository, set a remote,
//! commit, push, fetch and a fast-forward-only pull. Anything else — resolving a conflict,
//! rebasing, rewriting history — belongs in the user's own git tooling.
//!
//! # Example
//!
//! ```no_run
//! use slickbi_git::Repository;
//! # fn main() -> Result<(), slickbi_git::GitError> {
//! let repo = Repository::init(std::path::PathBuf::from("/tmp/MyProject"))?;
//! let status = repo.status()?;
//! println!("on {} with {} change(s)", status.branch, status.changed.len());
//! # Ok(())
//! # }
//! ```

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use thiserror::Error;

/// How long a command may run before it is killed.
///
/// A fetch or push over a slow link is allowed to take a while; a command that hangs must not
/// leave the window saying "working" forever.
const TIMEOUT: Duration = Duration::from_secs(120);

/// The remote SlickBI pushes to and fetches from.
const REMOTE: &str = "origin";

/// A project directory, used as a git repository.
#[derive(Debug, Clone)]
pub struct Repository {
    path: PathBuf,
}

/// What `git status` says about a project, scoped to the project directory.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Status {
    /// The branch name, or `HEAD` when the checkout is detached.
    pub branch: String,
    /// Whether the checkout is detached, in which case a push needs an explicit branch.
    pub detached: bool,
    /// The remote branch this branch tracks, when it tracks one.
    pub upstream: Option<String>,
    /// Commits this branch has that its upstream does not.
    pub ahead: usize,
    /// Commits the upstream has that this branch does not.
    pub behind: usize,
    /// Changed and untracked paths, as `git status` reports them, relative to the project.
    pub changed: Vec<String>,
}

impl Status {
    /// Whether the working tree has anything to commit.
    pub fn is_dirty(&self) -> bool {
        !self.changed.is_empty()
    }
}

/// The result of a commit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Commit {
    /// The new commit's abbreviated id.
    pub id: String,
}

impl Repository {
    /// Opens an existing repository, without requiring the project to be its root.
    ///
    /// A project inside a larger repository (a monorepo) is supported: operations are scoped to
    /// the project's directory and a commit refuses to include changes staged elsewhere.
    ///
    /// # Errors
    ///
    /// Returns [`GitError::NotARepository`] when the directory is not inside a repository, and
    /// [`GitError::NotFound`] when git is not installed.
    pub fn open(path: impl Into<PathBuf>) -> Result<Self, GitError> {
        let path = path.into();
        let repo = Repository { path };
        if repo.run(&["rev-parse", "--git-dir"]).is_err() {
            return Err(GitError::NotARepository(repo.path));
        }
        Ok(repo)
    }

    /// Reports whether the directory is inside a git repository, without failing when it is not.
    pub fn is_repository(path: &Path) -> bool {
        Repository {
            path: path.to_path_buf(),
        }
        .run(&["rev-parse", "--git-dir"])
        .is_ok()
    }

    /// Initialises a repository in the project directory.
    ///
    /// The branch name is git's own default, taken from the user's configuration.
    ///
    /// # Errors
    ///
    /// Returns [`GitError`] when git is missing or the command fails.
    pub fn init(path: impl Into<PathBuf>) -> Result<Self, GitError> {
        let path = path.into();
        if !path.is_dir() {
            return Err(GitError::NotAProject(path));
        }
        let repo = Repository { path };
        repo.run(&["init"])?;
        Ok(repo)
    }

    /// The project directory.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The installed git's version line, for a diagnostics view.
    ///
    /// # Errors
    ///
    /// Returns [`GitError::NotFound`] when git is not installed.
    pub fn version() -> Result<String, GitError> {
        let output = Command::new("git")
            .arg("--version")
            .stdin(Stdio::null())
            .output()
            .map_err(|error| match error.kind() {
                std::io::ErrorKind::NotFound => GitError::NotFound,
                _ => GitError::Io(error),
            })?;
        if !output.status.success() {
            return Err(GitError::NotFound);
        }
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
    }

    /// The branch, upstream, ahead/behind counts and changed paths.
    ///
    /// # Errors
    ///
    /// Returns [`GitError`] when git cannot report the status.
    pub fn status(&self) -> Result<Status, GitError> {
        // `rev-parse --abbrev-ref HEAD` fails in a repository with no commits yet, which is
        // exactly the state a project is in the moment it is initialised. `symbolic-ref` names
        // the unborn branch; when it fails the checkout is detached and `rev-parse` says so.
        let branch = self
            .run(&["symbolic-ref", "--short", "HEAD"])
            .or_else(|_| self.run(&["rev-parse", "--abbrev-ref", "HEAD"]))?;
        let branch = branch.trim().to_owned();
        let detached = branch == "HEAD";

        let upstream = self
            .run(&[
                "rev-parse",
                "--abbrev-ref",
                "--symbolic-full-name",
                "@{upstream}",
            ])
            .ok()
            .map(|name| name.trim().to_owned())
            .filter(|name| !name.is_empty());

        let (mut ahead, mut behind) = (0, 0);
        if upstream.is_some()
            && let Ok(counts) =
                self.run(&["rev-list", "--left-right", "--count", "@{upstream}...HEAD"])
        {
            let mut parts = counts.split_whitespace();
            behind = parts.next().and_then(|n| n.parse().ok()).unwrap_or(0);
            ahead = parts.next().and_then(|n| n.parse().ok()).unwrap_or(0);
        }

        // `--untracked-files=all` lists an untracked folder file by file, so the window can show
        // what a commit would include rather than a collapsed directory name.
        let listing = self.run(&["status", "--porcelain", "--untracked-files=all", "--", "."])?;
        let prefix = self.project_prefix()?;
        let changed = listing
            .lines()
            .filter(|line| !line.trim().is_empty())
            .map(|line| strip_project_prefix(line, prefix.as_deref()))
            .collect();

        Ok(Status {
            branch,
            detached,
            upstream,
            ahead,
            behind,
            changed,
        })
    }

    /// The configured remote's URL, when one is set.
    ///
    /// # Errors
    ///
    /// Returns [`GitError`] when git cannot be run.
    pub fn remote(&self) -> Result<Option<String>, GitError> {
        match self.run(&["remote", "get-url", REMOTE]) {
            Ok(url) => {
                let url = url.trim().to_owned();
                Ok((!url.is_empty()).then_some(url))
            }
            // `git remote get-url` exits non-zero when the remote is not configured. Asking for the
            // remote list distinguishes "absent" from a real failure without reading the message.
            Err(_) => {
                let remotes = self.run(&["remote"])?;
                Ok(remotes
                    .lines()
                    .find(|name| name.trim() == REMOTE)
                    .map(|_| String::new()))
            }
        }
    }

    /// Sets the `origin` remote, adding it or replacing its URL.
    ///
    /// # Errors
    ///
    /// Returns [`GitError::EmptyRemoteUrl`] or [`GitError::InvalidRemoteUrl`] for a URL that is
    /// blank, starts with a dash (which git would read as an option) or contains a newline.
    pub fn set_remote(&self, url: &str) -> Result<(), GitError> {
        let url = url.trim();
        if url.is_empty() {
            return Err(GitError::EmptyRemoteUrl);
        }
        if url.starts_with('-') || url.contains(['\n', '\r']) {
            return Err(GitError::InvalidRemoteUrl(url.to_owned()));
        }
        if self.remote()?.is_some() {
            self.run(&["remote", "set-url", REMOTE, url])?;
        } else {
            self.run(&["remote", "add", REMOTE, url])?;
        }
        Ok(())
    }

    /// Stages the project's changes and commits them.
    ///
    /// Only files under the project directory are staged. A commit in a repository that also has
    /// changes staged elsewhere is refused, so SlickBI never commits work it was not asked to
    /// commit.
    ///
    /// # Errors
    ///
    /// Returns [`GitError::NothingToCommit`] when the project has no changes, and
    /// [`GitError::StagedOutsideProject`] when other staged paths would ride along.
    pub fn commit(&self, title: &str, description: &str) -> Result<Commit, GitError> {
        let title = title.trim();
        if title.is_empty() {
            return Err(GitError::EmptyCommitTitle);
        }

        self.run(&["add", "-A", "--", "."])?;

        let staged = self.run(&["diff", "--cached", "--name-only", "-z"])?;
        let staged: Vec<&str> = staged.split('\0').filter(|p| !p.is_empty()).collect();
        if staged.is_empty() {
            return Err(GitError::NothingToCommit);
        }

        let outside = self.staged_outside_project(&staged)?;
        if !outside.is_empty() {
            return Err(GitError::StagedOutsideProject(outside));
        }

        let mut args = vec!["commit", "--no-gpg-sign", "-m", title];
        let description = description.trim();
        if !description.is_empty() {
            args.extend(["-m", description]);
        }
        self.run(&args)?;

        let id = self.run(&["rev-parse", "--short", "HEAD"])?;
        Ok(Commit {
            id: id.trim().to_owned(),
        })
    }

    /// The local branch names, in git's order.
    ///
    /// # Errors
    ///
    /// Returns [`GitError`] when git cannot list them.
    pub fn branches(&self) -> Result<Vec<String>, GitError> {
        let listing = self.run(&["for-each-ref", "--format=%(refname:short)", "refs/heads"])?;
        Ok(listing
            .lines()
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .map(str::to_owned)
            .collect())
    }

    /// Pushes a branch to the remote and makes it the upstream on the first push.
    ///
    /// # Errors
    ///
    /// Returns [`GitError::NoRemote`] when no remote is set and [`GitError::InvalidBranch`] for a
    /// name git would not accept.
    pub fn push(&self, branch: &str) -> Result<String, GitError> {
        if self.remote()?.is_none() {
            return Err(GitError::NoRemote);
        }
        self.check_branch(branch)?;
        self.run(&["push", "-u", REMOTE, branch])
    }

    /// Fetches the remote's branches, pruning deleted ones.
    ///
    /// # Errors
    ///
    /// Returns [`GitError::NoRemote`] when no remote is set.
    pub fn fetch(&self) -> Result<String, GitError> {
        if self.remote()?.is_none() {
            return Err(GitError::NoRemote);
        }
        self.run(&["fetch", "--prune", REMOTE])
    }

    /// Fast-forwards the current branch from its upstream.
    ///
    /// A diverged branch is refused before git runs, with the ahead/behind counts, so the user is
    /// told to resolve it in their own tooling instead of meeting a merge inside SlickBI. A dirty
    /// working tree is refused too: a pull that rewrites a file the author has edited would lose
    /// that edit, and the caller reloads the project afterwards.
    ///
    /// # Errors
    ///
    /// Returns [`GitError::NoUpstream`], [`GitError::DetachedHead`],
    /// [`GitError::WorkingTreeDirty`] or [`GitError::Diverged`].
    pub fn pull(&self) -> Result<String, GitError> {
        let status = self.status()?;
        if status.detached {
            return Err(GitError::DetachedHead);
        }
        if status.upstream.is_none() {
            return Err(GitError::NoUpstream);
        }
        if status.is_dirty() {
            return Err(GitError::WorkingTreeDirty(status.changed));
        }
        if status.ahead > 0 && status.behind > 0 {
            return Err(GitError::Diverged {
                ahead: status.ahead,
                behind: status.behind,
            });
        }
        self.run(&["pull", "--ff-only"])
    }

    /// The project's path inside the repository, with a trailing slash, when it is not the root.
    ///
    /// Git reports paths relative to the repository root even when it runs in a subdirectory, so
    /// this is what turns `MyProject/worksheets/a.json` into `worksheets/a.json`.
    fn project_prefix(&self) -> Result<Option<String>, GitError> {
        let root = self.run(&["rev-parse", "--show-toplevel"])?;
        let root = Path::new(root.trim());
        let project = self
            .path
            .canonicalize()
            .unwrap_or_else(|_| self.path.clone());
        let Ok(relative) = project.strip_prefix(root) else {
            return Ok(None);
        };
        let prefix = relative.to_string_lossy().replace('\\', "/");
        Ok((!prefix.is_empty()).then(|| format!("{prefix}/")))
    }

    /// Lists staged paths that fall outside the project directory.
    fn staged_outside_project(&self, staged: &[&str]) -> Result<Vec<String>, GitError> {
        let Some(prefix) = self.project_prefix()? else {
            // The project is the repository root, so every staged path is inside it.
            return Ok(Vec::new());
        };
        Ok(staged
            .iter()
            .filter(|path| !path.starts_with(&prefix))
            .map(|path| (*path).to_owned())
            .collect())
    }

    /// Rejects a branch name git would not accept, without running a mutating command.
    fn check_branch(&self, branch: &str) -> Result<(), GitError> {
        let branch = branch.trim();
        if branch.is_empty() || branch.starts_with('-') {
            return Err(GitError::InvalidBranch(branch.to_owned()));
        }
        self.run(&["check-ref-format", "--branch", branch])
            .map(|_| ())
            .map_err(|_| GitError::InvalidBranch(branch.to_owned()))
    }

    /// Runs git in the project directory and returns its standard output.
    ///
    /// The command is killed when it outlives [`TIMEOUT`], so a stalled network operation cannot
    /// leave the caller waiting forever.
    fn run(&self, args: &[&str]) -> Result<String, GitError> {
        let mut child = Command::new("git")
            .args(args)
            .current_dir(&self.path)
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("LC_ALL", "C")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|error| match error.kind() {
                std::io::ErrorKind::NotFound => GitError::NotFound,
                _ => GitError::Io(error),
            })?;

        let deadline = Instant::now() + TIMEOUT;
        loop {
            match child.try_wait() {
                Ok(Some(_)) => break,
                Ok(None) if Instant::now() >= deadline => {
                    child.kill().ok();
                    child.wait().ok();
                    return Err(GitError::Timeout {
                        args: args.join(" "),
                    });
                }
                Ok(None) => std::thread::sleep(Duration::from_millis(20)),
                Err(error) => return Err(GitError::Io(error)),
            }
        }

        let output = child.wait_with_output().map_err(GitError::Io)?;
        if output.status.success() {
            return Ok(String::from_utf8_lossy(&output.stdout).into_owned());
        }
        Err(GitError::Command {
            args: args.join(" "),
            code: output.status.code(),
            stderr: String::from_utf8_lossy(&output.stderr).trim().to_owned(),
        })
    }
}

/// Removes the repository-root prefix from a porcelain line such as `?? MyProject/a.json`.
fn strip_project_prefix(line: &str, prefix: Option<&str>) -> String {
    let Some(prefix) = prefix else {
        return line.to_owned();
    };
    // The first three characters are the status and a space; renamed entries carry a second path
    // after " -> ".
    let mut out = line.replacen(prefix, "", 1);
    out = out.replace(&format!(" -> {prefix}"), " -> ");
    out
}

/// Anything that can go wrong while talking to git.
#[derive(Debug, Error)]
pub enum GitError {
    /// Git is not installed, or is not the program it claims to be.
    #[error("git is not installed or not on PATH")]
    NotFound,
    /// The directory does not exist, so it cannot be a project.
    #[error("'{}' is not a project directory", .0.display())]
    NotAProject(PathBuf),
    /// The directory is not inside a git repository.
    #[error("'{}' is not a git repository", .0.display())]
    NotARepository(PathBuf),
    /// Git ran and reported a failure.
    #[error("git {args} failed{code}: {stderr}", code = .code.map(|c| format!(" (exit {c})")).unwrap_or_default())]
    Command {
        /// The arguments, for the message.
        args: String,
        /// The exit code, when there was one.
        code: Option<i32>,
        /// Git's own explanation.
        stderr: String,
    },
    /// The command did not finish in time and was killed.
    #[error("git {args} did not finish within {TIMEOUT:?}")]
    Timeout {
        /// The arguments, for the message.
        args: String,
    },
    /// The process could not be started or read.
    #[error("git could not be run: {0}")]
    Io(#[from] std::io::Error),
    /// A remote URL was blank.
    #[error("the remote URL cannot be empty")]
    EmptyRemoteUrl,
    /// A remote URL would be read as an option or spans lines.
    #[error("'{0}' is not a usable remote URL")]
    InvalidRemoteUrl(String),
    /// A branch name git would not accept.
    #[error("'{0}' is not a valid branch name")]
    InvalidBranch(String),
    /// No remote is configured.
    #[error("no remote is configured for this project")]
    NoRemote,
    /// The branch has no upstream to pull from.
    #[error("this branch does not track a remote branch")]
    NoUpstream,
    /// The checkout is detached, so there is no current branch.
    #[error("the repository is on a detached HEAD; check out a branch first")]
    DetachedHead,
    /// There is nothing to commit.
    #[error("the project has no changes to commit")]
    NothingToCommit,
    /// A commit needs a title.
    #[error("a commit needs a title")]
    EmptyCommitTitle,
    /// The local branch and its upstream have both moved on.
    #[error(
        "the branch has diverged: {ahead} local commit(s) and {behind} remote commit(s); \
         resolve it with your own git tooling"
    )]
    Diverged {
        /// Commits only the local branch has.
        ahead: usize,
        /// Commits only the remote branch has.
        behind: usize,
    },
    /// The project has uncommitted changes, which a pull could overwrite.
    #[error(
        "the project has uncommitted changes ({count}); commit them before pulling",
        count = .0.len()
    )]
    WorkingTreeDirty(Vec<String>),
    /// The repository has changes staged outside the project.
    #[error(
        "other files are staged outside this project ({first}); commit or unstage them in your own git tooling first",
        first = .0.first().cloned().unwrap_or_default()
    )]
    StagedOutsideProject(Vec<String>),
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static COUNTER: AtomicUsize = AtomicUsize::new(0);

    /// A unique temp directory, removed by the test that made it.
    fn temp(label: &str) -> PathBuf {
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("slickbi-git-{label}-{}-{n}", std::process::id()));
        std::fs::remove_dir_all(&path).ok();
        std::fs::create_dir_all(&path).expect("creates the directory");
        path
    }

    /// A project directory with a file, so a first commit has something to record.
    fn project(label: &str) -> PathBuf {
        let path = temp(label);
        std::fs::write(path.join("project.json"), "{\"format_version\": 2}\n").expect("writes");
        path
    }

    /// Configures a repository-local identity, so tests never depend on the user's git config.
    fn identify(repo: &Repository) {
        repo.run(&["config", "user.name", "SlickBI Test"])
            .expect("name");
        repo.run(&["config", "user.email", "test@example.invalid"])
            .expect("email");
        repo.run(&["config", "commit.gpgsign", "false"])
            .expect("gpg");
    }

    /// A bare repository to push to and fetch from, standing in for a remote.
    fn bare_remote(label: &str) -> PathBuf {
        let path = temp(label);
        let status = Command::new("git")
            .args(["init", "--bare", "--quiet"])
            .arg(&path)
            .status()
            .expect("runs git");
        assert!(status.success(), "bare repository created");
        path
    }

    #[test]
    fn git_is_available_in_the_test_environment() {
        let version = Repository::version().expect("git is installed");
        assert!(version.starts_with("git version"), "got {version}");
    }

    #[test]
    fn init_creates_a_repository_and_open_finds_it() {
        let path = project("init");
        assert!(!Repository::is_repository(&path));

        let repo = Repository::init(&path).expect("initialises");
        assert!(Repository::is_repository(&path));
        assert!(path.join(".git").is_dir());
        assert_eq!(Repository::open(&path).expect("opens").path(), path);

        let status = repo.status().expect("status");
        assert!(!status.detached);
        assert_eq!(status.changed.len(), 1, "project.json is untracked");
        assert!(status.is_dirty());
        std::fs::remove_dir_all(path).ok();
    }

    #[test]
    fn opening_a_directory_that_is_not_a_repository_is_refused_by_name() {
        let path = temp("not-a-repo");
        let error = Repository::open(&path).expect_err("must fail");
        assert!(matches!(error, GitError::NotARepository(_)));
        std::fs::remove_dir_all(path).ok();
    }

    #[test]
    fn a_commit_records_the_title_and_description_and_clears_the_status() {
        let path = project("commit");
        let repo = Repository::init(&path).expect("initialises");
        identify(&repo);

        let commit = repo
            .commit("Add the annual review", "Charts for every region.")
            .expect("commits");
        assert!(!commit.id.is_empty());

        let status = repo.status().expect("status");
        assert!(!status.is_dirty(), "the tree is clean after a commit");

        let message = repo.run(&["log", "-1", "--pretty=%s%n%b"]).expect("log");
        assert!(message.starts_with("Add the annual review"));
        assert!(message.contains("Charts for every region."));
        std::fs::remove_dir_all(path).ok();
    }

    #[test]
    fn a_commit_without_a_title_is_refused_before_git_runs() {
        let path = project("empty-title");
        let repo = Repository::init(&path).expect("initialises");
        identify(&repo);
        let error = repo.commit("   ", "").expect_err("must fail");
        assert!(matches!(error, GitError::EmptyCommitTitle));
        assert!(
            repo.status().expect("status").is_dirty(),
            "nothing was staged away"
        );
        std::fs::remove_dir_all(path).ok();
    }

    #[test]
    fn a_commit_with_no_changes_is_refused() {
        let path = project("nothing");
        let repo = Repository::init(&path).expect("initialises");
        identify(&repo);
        repo.commit("First", "").expect("commits");

        let error = repo.commit("Second", "").expect_err("must fail");
        assert!(matches!(error, GitError::NothingToCommit));
        std::fs::remove_dir_all(path).ok();
    }

    #[test]
    fn the_remote_is_added_then_replaced() {
        let path = project("remote");
        let repo = Repository::init(&path).expect("initialises");
        assert_eq!(repo.remote().expect("remote"), None);

        repo.set_remote("https://example.invalid/first.git")
            .expect("adds");
        assert_eq!(
            repo.remote().expect("remote").as_deref(),
            Some("https://example.invalid/first.git")
        );
        repo.set_remote("git@example.invalid:second.git")
            .expect("replaces");
        assert_eq!(
            repo.remote().expect("remote").as_deref(),
            Some("git@example.invalid:second.git")
        );
        std::fs::remove_dir_all(path).ok();
    }

    #[test]
    fn an_empty_or_option_like_remote_is_refused() {
        let path = project("bad-remote");
        let repo = Repository::init(&path).expect("initialises");

        assert!(matches!(
            repo.set_remote("   ").expect_err("must fail"),
            GitError::EmptyRemoteUrl
        ));
        assert!(matches!(
            repo.set_remote("--upload-pack=evil")
                .expect_err("must fail"),
            GitError::InvalidRemoteUrl(_)
        ));
        assert_eq!(
            repo.remote().expect("remote"),
            None,
            "nothing was configured"
        );
        std::fs::remove_dir_all(path).ok();
    }

    #[test]
    fn a_push_reaches_the_remote_and_sets_the_upstream() {
        let path = project("push");
        let remote = bare_remote("push-remote");
        let repo = Repository::init(&path).expect("initialises");
        identify(&repo);
        repo.set_remote(remote.to_str().expect("utf-8"))
            .expect("remote");
        repo.commit("First", "").expect("commits");

        let branch = repo.status().expect("status").branch;
        repo.push(&branch).expect("pushes");

        let pushed = Command::new("git")
            .args(["rev-parse", "--verify", &format!("refs/heads/{branch}")])
            .current_dir(&remote)
            .output()
            .expect("runs git");
        assert!(pushed.status.success(), "the branch exists on the remote");

        let status = repo.status().expect("status");
        assert_eq!(status.ahead, 0);
        assert_eq!(
            status.upstream.as_deref(),
            Some(format!("origin/{branch}").as_str())
        );
        std::fs::remove_dir_all(path).ok();
        std::fs::remove_dir_all(remote).ok();
    }

    #[test]
    fn push_refuses_a_branch_name_git_would_not_accept() {
        let path = project("bad-branch");
        let repo = Repository::init(&path).expect("initialises");
        repo.set_remote("https://example.invalid/x.git")
            .expect("remote");

        for name in ["", "  ", "-x", "has space", "a..b", "a~b"] {
            let error = repo.push(name).expect_err("must fail");
            assert!(
                matches!(error, GitError::InvalidBranch(_)),
                "{name:?} gave {error:?}"
            );
        }
        std::fs::remove_dir_all(path).ok();
    }

    #[test]
    fn fetch_and_a_fast_forward_pull_bring_in_a_remote_commit() {
        let remote = bare_remote("pull-remote");
        let first = project("pull-first");
        let repo = Repository::init(&first).expect("initialises");
        identify(&repo);
        repo.set_remote(remote.to_str().expect("utf-8"))
            .expect("remote");
        repo.commit("First", "").expect("commits");
        let branch = repo.status().expect("status").branch;
        repo.push(&branch).expect("pushes");

        // A second clone adds a commit the first does not have.
        let second = temp("pull-second");
        let status = Command::new("git")
            .arg("clone")
            .arg(&remote)
            .arg(&second)
            .status()
            .expect("runs git");
        assert!(status.success(), "clones");
        let other = Repository::open(&second).expect("opens the clone");
        identify(&other);
        std::fs::write(second.join("report.json"), "{}\n").expect("writes");
        other.commit("Add a report", "").expect("commits");
        other.push(&branch).expect("pushes");

        repo.fetch().expect("fetches");
        let status = repo.status().expect("status");
        assert_eq!(status.behind, 1, "the remote commit is known");
        assert_eq!(status.ahead, 0);

        repo.pull().expect("fast-forwards");
        assert!(first.join("report.json").is_file(), "the commit arrived");
        assert_eq!(repo.status().expect("status").behind, 0);
        std::fs::remove_dir_all(first).ok();
        std::fs::remove_dir_all(second).ok();
        std::fs::remove_dir_all(remote).ok();
    }

    #[test]
    fn a_diverged_branch_is_refused_with_the_counts_and_left_alone() {
        let remote = bare_remote("diverge-remote");
        let first = project("diverge-first");
        let repo = Repository::init(&first).expect("initialises");
        identify(&repo);
        repo.set_remote(remote.to_str().expect("utf-8"))
            .expect("remote");
        repo.commit("First", "").expect("commits");
        let branch = repo.status().expect("status").branch;
        repo.push(&branch).expect("pushes");

        let second = temp("diverge-second");
        assert!(
            Command::new("git")
                .arg("clone")
                .arg(&remote)
                .arg(&second)
                .status()
                .expect("runs git")
                .success()
        );
        let other = Repository::open(&second).expect("opens");
        identify(&other);
        std::fs::write(second.join("theirs.json"), "{}\n").expect("writes");
        other.commit("Theirs", "").expect("commits");
        other.push(&branch).expect("pushes");

        std::fs::write(first.join("mine.json"), "{}\n").expect("writes");
        repo.commit("Mine", "").expect("commits");
        repo.fetch().expect("fetches");

        let error = repo.pull().expect_err("must refuse");
        match error {
            GitError::Diverged { ahead, behind } => {
                assert_eq!(ahead, 1);
                assert_eq!(behind, 1);
            }
            other => panic!("expected a divergence error, got {other:?}"),
        }
        assert!(!first.join("theirs.json").exists(), "nothing was merged");
        std::fs::remove_dir_all(first).ok();
        std::fs::remove_dir_all(second).ok();
        std::fs::remove_dir_all(remote).ok();
    }

    #[test]
    fn a_pull_refuses_a_dirty_working_tree_and_leaves_the_file_alone() {
        let remote = bare_remote("dirty-remote");
        let first = project("dirty-first");
        let repo = Repository::init(&first).expect("initialises");
        identify(&repo);
        repo.set_remote(remote.to_str().expect("utf-8"))
            .expect("remote");
        repo.commit("First", "").expect("commits");
        let branch = repo.status().expect("status").branch;
        repo.push(&branch).expect("pushes");

        let second = temp("dirty-second");
        assert!(
            Command::new("git")
                .arg("clone")
                .arg(&remote)
                .arg(&second)
                .status()
                .expect("runs git")
                .success()
        );
        let other = Repository::open(&second).expect("opens");
        identify(&other);
        std::fs::write(
            second.join("project.json"),
            "{\"format_version\": 2, \"remote\": true}\n",
        )
        .expect("writes");
        other.commit("Remote edit", "").expect("commits");
        other.push(&branch).expect("pushes");

        // The author has an uncommitted edit; a pull would overwrite it.
        std::fs::write(
            first.join("project.json"),
            "{\"format_version\": 2, \"local\": true}\n",
        )
        .expect("writes");
        repo.fetch().expect("fetches");

        let error = repo.pull().expect_err("must refuse");
        match &error {
            GitError::WorkingTreeDirty(paths) => assert_eq!(paths.len(), 1, "got {paths:?}"),
            other => panic!("expected a dirty-tree error, got {other:?}"),
        }
        let text = std::fs::read_to_string(first.join("project.json")).expect("reads");
        assert!(text.contains("local"), "the local edit survived: {text}");

        std::fs::remove_dir_all(first).ok();
        std::fs::remove_dir_all(second).ok();
        std::fs::remove_dir_all(remote).ok();
    }

    #[test]
    fn a_pull_without_an_upstream_says_so() {
        let path = project("no-upstream");
        let repo = Repository::init(&path).expect("initialises");
        identify(&repo);
        repo.commit("First", "").expect("commits");
        let error = repo.pull().expect_err("must fail");
        assert!(matches!(error, GitError::NoUpstream));
        std::fs::remove_dir_all(path).ok();
    }

    #[test]
    fn push_and_fetch_without_a_remote_say_so() {
        let path = project("no-remote");
        let repo = Repository::init(&path).expect("init");
        assert!(matches!(
            repo.fetch().expect_err("must fail"),
            GitError::NoRemote
        ));
        assert!(matches!(
            repo.push("main").expect_err("must fail"),
            GitError::NoRemote
        ));
        std::fs::remove_dir_all(path).ok();
    }

    #[test]
    fn a_project_inside_a_larger_repository_commits_only_its_own_files() {
        let root = temp("monorepo");
        let outer = Repository::init(&root).expect("initialises");
        identify(&outer);
        std::fs::write(root.join("elsewhere.txt"), "x\n").expect("writes");

        let inner = root.join("MyProject");
        std::fs::create_dir_all(&inner).expect("creates");
        std::fs::write(inner.join("project.json"), "{}\n").expect("writes");
        let repo = Repository::open(&inner).expect("opens the inner project");

        // Staged work outside the project must stop the commit rather than ride along.
        outer.run(&["add", "elsewhere.txt"]).expect("stages");
        let error = repo.commit("Inner", "").expect_err("must refuse");
        match error {
            GitError::StagedOutsideProject(paths) => {
                assert_eq!(paths, vec!["elsewhere.txt".to_owned()]);
            }
            other => panic!("expected a staged-outside error, got {other:?}"),
        }

        outer
            .run(&["reset", "--", "elsewhere.txt"])
            .expect("unstages");
        repo.commit("Inner", "").expect("commits");
        let log = outer
            .run(&["log", "-1", "--name-only", "--pretty=%s"])
            .expect("log");
        assert!(log.contains("MyProject/project.json"), "got {log}");
        assert!(
            !log.contains("elsewhere.txt"),
            "nothing outside was committed"
        );
        std::fs::remove_dir_all(root).ok();
    }

    #[test]
    fn status_reports_only_the_projects_own_changes() {
        let root = temp("scoped");
        let outer = Repository::init(&root).expect("init");
        identify(&outer);
        std::fs::write(root.join("elsewhere.txt"), "x\n").expect("writes");
        outer.commit("Outer", "").expect("commits");

        let inner = root.join("MyProject");
        std::fs::create_dir_all(&inner).expect("creates");
        let repo = Repository::open(&inner).expect("opens");
        std::fs::write(inner.join("a.json"), "{}\n").expect("writes");
        std::fs::write(root.join("elsewhere.txt"), "y\n").expect("writes");

        let status = repo.status().expect("status");
        assert_eq!(status.changed.len(), 1, "got {:?}", status.changed);
        assert!(status.changed[0].ends_with("a.json"));
        std::fs::remove_dir_all(root).ok();
    }

    #[test]
    fn branches_lists_the_local_branch() {
        let path = project("branches");
        let repo = Repository::init(&path).expect("init");
        identify(&repo);
        repo.commit("First", "").expect("commits");
        let status = repo.status().expect("status");
        let branches = repo.branches().expect("branches");
        assert_eq!(branches, vec![status.branch]);
        std::fs::remove_dir_all(path).ok();
    }
}
