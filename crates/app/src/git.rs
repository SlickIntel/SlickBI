//! The application's side of git: what the project's repository is, what the user chose, and the
//! result of the command that is running.
//!
//! Every git command runs on its own thread, because a push or a fetch can take seconds and the
//! window must stay responsive. The state machine here is independent of egui, so the flows are
//! tested without a display.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use slickbi_git::{Commit, GitError, Repository, Status};

/// What the user chose about git. Stored with the UI settings, not in the project, so a project
/// stays portable and its format never depends on a local preference.
/// The defaults are all off: nothing is committed, pushed or fetched until the user asks, and the
/// application makes no network request it did not initiate.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct GitPreferences {
    /// Open the commit dialog after a save, instead of only showing the changed-file count.
    pub commit_on_save: bool,
    /// Open the push dialog after a successful commit.
    pub push_after_commit: bool,
    /// Fetch the remote every this many minutes while a project is open. `0` is off.
    pub fetch_minutes: u32,
}

/// The outcome of a background git command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GitOutcome {
    /// A repository was initialised.
    Initialised,
    /// A commit was created.
    Committed(Commit),
    /// A branch reached the remote.
    Pushed(String),
    /// The remote was fetched.
    Fetched(String),
    /// The branch was fast-forwarded.
    Pulled(String),
}

/// One command running on a worker thread.
struct Task {
    label: &'static str,
    receiver: Receiver<Result<GitOutcome, GitError>>,
}

/// The project's git repository, its last known state and the command in flight.
#[derive(Default)]
pub struct GitState {
    path: Option<PathBuf>,
    repo: Option<Repository>,
    status: Option<Status>,
    remote: Option<String>,
    task: Option<Task>,
    error: Option<String>,
    message: Option<String>,
    last_fetch: Option<Instant>,
    /// The preferences the user set in the git window.
    pub preferences: GitPreferences,
}

impl GitState {
    /// Points the state at a project directory, detecting whether it is a repository.
    ///
    /// Call this after opening or saving a project. A directory that is not a repository leaves
    /// the state empty, which is what makes the window offer to initialise one.
    pub fn attach(&mut self, path: &Path) {
        self.path = Some(path.to_path_buf());
        self.repo = None;
        self.status = None;
        self.remote = None;
        self.error = None;
        self.message = None;
        self.last_fetch = Some(Instant::now());

        if !path.is_dir() {
            return;
        }
        match Repository::open(path) {
            Ok(repo) => {
                self.repo = Some(repo);
                self.refresh();
            }
            Err(GitError::NotARepository(_)) => {}
            Err(error) => self.error = Some(error.to_string()),
        }
    }

    /// Whether git is installed, so a save can offer to initialise a repository.
    pub fn available() -> bool {
        slickbi_git::Repository::version().is_ok()
    }

    /// The project directory being tracked, if a project is open.
    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    /// Whether the open project is a repository.
    pub fn is_repository(&self) -> bool {
        self.repo.is_some()
    }

    /// The last known status, while the project is a repository.
    pub fn status(&self) -> Option<&Status> {
        self.status.as_ref()
    }

    /// The configured remote, when there is one.
    pub fn remote(&self) -> Option<&str> {
        self.remote.as_deref()
    }

    /// The last error, until another command clears it.
    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    /// The last success message, until another command clears it.
    pub fn message(&self) -> Option<&str> {
        self.message.as_deref()
    }

    /// What the running command is doing, if one is running.
    pub fn busy(&self) -> Option<&'static str> {
        self.task.as_ref().map(|task| task.label)
    }

    /// Clears the message and error after the window has shown them.
    pub fn clear_notices(&mut self) {
        self.error = None;
        self.message = None;
    }

    /// Re-reads the branch, upstream, ahead/behind counts and changed files.
    ///
    /// Local and fast; the window calls it after every operation and every save.
    pub fn refresh(&mut self) {
        let Some(repo) = &self.repo else {
            return;
        };
        match repo.status() {
            Ok(status) => self.status = Some(status),
            Err(error) => self.error = Some(error.to_string()),
        }
        match repo.remote() {
            Ok(remote) => self.remote = remote,
            Err(error) => self.error = Some(error.to_string()),
        }
    }

    /// The local branch names, for a push prompt; empty when there is no repository.
    pub fn branches(&self) -> Option<Vec<String>> {
        self.repo.as_ref()?.branches().ok()
    }

    /// Initialises a repository in the project directory.
    ///
    /// # Errors
    ///
    /// Returns the message to show when the directory is missing or git refuses.
    pub fn init(&mut self) -> Result<(), String> {
        let Some(path) = self.path.clone() else {
            return Err("open a project before initialising a repository".to_owned());
        };
        let repo = Repository::init(&path).map_err(|error| error.to_string())?;
        self.repo = Some(repo);
        self.error = None;
        self.message = Some("Initialised a git repository.".to_owned());
        self.refresh();
        Ok(())
    }

    /// Sets the `origin` remote.
    ///
    /// # Errors
    ///
    /// Returns the message to show when git refuses the URL.
    pub fn set_remote(&mut self, url: &str) -> Result<(), String> {
        let Some(repo) = &self.repo else {
            return Err("this project is not a git repository yet".to_owned());
        };
        repo.set_remote(url).map_err(|error| error.to_string())?;
        self.error = None;
        self.message = Some(format!("Remote set to {}.", url.trim()));
        self.refresh();
        Ok(())
    }

    /// Starts a commit on a worker thread.
    ///
    /// # Errors
    ///
    /// Returns the message to show when no repository is open or a command is already running.
    pub fn begin_commit(&mut self, title: &str, description: &str) -> Result<(), String> {
        let repo = self.repository_for_task()?;
        let title = title.to_owned();
        let description = description.to_owned();
        self.spawn("committing", move || {
            repo.commit(&title, &description).map(GitOutcome::Committed)
        });
        Ok(())
    }

    /// Starts a push on a worker thread.
    ///
    /// # Errors
    ///
    /// Returns the message to show when no repository is open or a command is already running.
    pub fn begin_push(&mut self, branch: &str) -> Result<(), String> {
        let repo = self.repository_for_task()?;
        let branch = branch.to_owned();
        self.spawn("pushing", move || {
            repo.push(&branch).map(|_| GitOutcome::Pushed(branch))
        });
        Ok(())
    }

    /// Starts a fetch on a worker thread.
    ///
    /// # Errors
    ///
    /// Returns the message to show when no repository is open or a command is already running.
    pub fn begin_fetch(&mut self) -> Result<(), String> {
        let repo = self.repository_for_task()?;
        self.last_fetch = Some(Instant::now());
        self.spawn("fetching", move || repo.fetch().map(GitOutcome::Fetched));
        Ok(())
    }

    /// Starts a fast-forward pull on a worker thread.
    ///
    /// # Errors
    ///
    /// Returns the message to show when no repository is open or a command is already running.
    pub fn begin_pull(&mut self) -> Result<(), String> {
        let repo = self.repository_for_task()?;
        self.spawn("pulling", move || repo.pull().map(GitOutcome::Pulled));
        Ok(())
    }

    /// Whether the periodic fetch is due: a remote exists, the user set an interval, and nothing
    /// else is running.
    pub fn fetch_due(&self) -> bool {
        if self.preferences.fetch_minutes == 0
            || self.task.is_some()
            || self.repo.is_none()
            || self.remote.is_none()
        {
            return false;
        }
        let interval = Duration::from_secs(u64::from(self.preferences.fetch_minutes) * 60);
        self.last_fetch
            .map(|last| last.elapsed() >= interval)
            .unwrap_or(true)
    }

    /// Collects the result of the running command, if it has finished.
    ///
    /// Call this once per frame; it never blocks. A finished command refreshes the status, so the
    /// branch, ahead/behind counts and changed files are current.
    pub fn poll(&mut self) -> Option<Result<GitOutcome, String>> {
        let task = self.task.as_ref()?;
        match task.receiver.try_recv() {
            Ok(result) => {
                self.task = None;
                match result {
                    Ok(outcome) => {
                        self.error = None;
                        self.message = Some(describe(&outcome));
                        self.refresh();
                        Some(Ok(outcome))
                    }
                    Err(error) => {
                        self.error = Some(error.to_string());
                        self.refresh();
                        Some(Err(error.to_string()))
                    }
                }
            }
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => {
                self.task = None;
                self.error = Some("the git command ended unexpectedly".to_owned());
                None
            }
        }
    }

    /// Blocks until the running command finishes, for tests and for the CLI-style flows.
    ///
    /// The window never calls this: it polls instead, so it keeps drawing.
    pub fn wait(&mut self) -> Option<Result<GitOutcome, String>> {
        let deadline = Instant::now() + Duration::from_secs(120);
        while self.task.is_some() && Instant::now() < deadline {
            if let Some(result) = self.poll() {
                return Some(result);
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        None
    }

    fn repository_for_task(&mut self) -> Result<Repository, String> {
        if let Some(label) = self.busy() {
            return Err(format!("still {label}; wait for it to finish"));
        }
        self.repo
            .clone()
            .ok_or_else(|| "this project is not a git repository yet".to_owned())
    }

    fn spawn<F>(&mut self, label: &'static str, work: F)
    where
        F: FnOnce() -> Result<GitOutcome, GitError> + Send + 'static,
    {
        let (sender, receiver) = channel();
        std::thread::spawn(move || {
            // A send can only fail when the receiver is gone, which means the app closed.
            sender.send(work()).ok();
        });
        self.task = Some(Task { label, receiver });
        self.error = None;
    }
}

/// The sentence shown in the window after a command succeeds.
fn describe(outcome: &GitOutcome) -> String {
    match outcome {
        GitOutcome::Initialised => "Initialised a git repository.".to_owned(),
        GitOutcome::Committed(commit) => format!("Committed {}.", commit.id),
        GitOutcome::Pushed(branch) => format!("Pushed {branch}."),
        GitOutcome::Fetched(text) => {
            if text.trim().is_empty() {
                "Fetched; already up to date.".to_owned()
            } else {
                format!("Fetched: {}", text.trim())
            }
        }
        GitOutcome::Pulled(text) => {
            if text.trim().is_empty() {
                "Pulled; already up to date.".to_owned()
            } else {
                format!("Pulled: {}", text.trim())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project(label: &str) -> PathBuf {
        let path =
            std::env::temp_dir().join(format!("slickbi-gitstate-{label}-{}", std::process::id()));
        std::fs::remove_dir_all(&path).ok();
        std::fs::create_dir_all(&path).expect("creates");
        std::fs::write(path.join("project.json"), "{}\n").expect("writes");
        path
    }

    fn identify(state: &GitState) {
        let repo = state.repo.as_ref().expect("a repository");
        let config = |args: &[&str]| {
            std::process::Command::new("git")
                .args(args)
                .current_dir(repo.path())
                .status()
                .expect("runs git");
        };
        config(&["config", "user.name", "Test"]);
        config(&["config", "user.email", "test@example.invalid"]);
        config(&["config", "commit.gpgsign", "false"]);
    }

    #[test]
    fn a_plain_folder_has_no_repository_until_it_is_initialised() {
        let path = project("attach");
        let mut state = GitState::default();
        state.attach(&path);
        assert!(!state.is_repository());
        assert!(state.status().is_none());

        state.init().expect("initialises");
        assert!(state.is_repository());
        let status = state.status().expect("status");
        assert!(!status.branch.is_empty(), "the unborn branch has a name");
        assert_eq!(status.changed.len(), 1, "project.json is untracked");
        std::fs::remove_dir_all(path).ok();
    }

    #[test]
    fn attaching_to_an_existing_repository_reads_its_branch() {
        let path = project("existing");
        Repository::init(&path).expect("initialises");
        let mut state = GitState::default();
        state.attach(&path);

        assert!(state.is_repository());
        let status = state.status().expect("status");
        assert!(!status.branch.is_empty());
        assert_ne!(status.branch, "HEAD", "a fresh repository is on a branch");
        assert!(state.remote().is_none(), "no remote yet");
        std::fs::remove_dir_all(path).ok();
    }

    #[test]
    fn commit_runs_on_a_worker_and_refreshes_the_status() {
        let path = project("commit");
        let mut state = GitState::default();
        state.attach(&path);
        state.init().expect("initialises");
        identify(&state);

        state
            .begin_commit("First", "The first save.")
            .expect("starts");
        assert!(state.busy().is_some(), "the command is in flight");
        let result = state.wait().expect("finishes");
        let outcome = result.expect("commits");
        assert!(matches!(outcome, GitOutcome::Committed(_)));
        assert!(state.busy().is_none());
        assert!(!state.status().expect("status").is_dirty());
        assert!(state.message().expect("message").starts_with("Committed"));
        std::fs::remove_dir_all(path).ok();
    }

    #[test]
    fn a_failed_command_leaves_an_error_and_no_message() {
        let path = project("failure");
        let mut state = GitState::default();
        state.attach(&path);
        state.init().expect("initialises");
        identify(&state);
        state.begin_commit("First", "").expect("starts");
        state.wait().expect("finishes").expect("commits");

        // Nothing changed, so the second commit has nothing to record.
        state.begin_commit("Second", "").expect("starts");
        let error = state.wait().expect("finishes").expect_err("fails");
        assert!(error.contains("no changes"), "got {error}");
        assert!(state.error().is_some());
        std::fs::remove_dir_all(path).ok();
    }

    #[test]
    fn a_second_command_is_refused_while_one_is_running() {
        let path = project("busy");
        let mut state = GitState::default();
        state.attach(&path);
        state.init().expect("initialises");
        identify(&state);

        state.begin_commit("First", "").expect("starts");
        assert!(state.begin_commit("Second", "").is_err());
        state.wait();
        std::fs::remove_dir_all(path).ok();
    }

    #[test]
    fn the_periodic_fetch_needs_a_remote_an_interval_and_an_idle_state() {
        let path = project("due");
        let mut state = GitState::default();
        state.attach(&path);
        assert!(!state.fetch_due(), "not a repository yet");

        state.init().expect("initialises");
        state.preferences.fetch_minutes = 10;
        assert!(!state.fetch_due(), "no remote is configured");

        state
            .set_remote("https://example.invalid/x.git")
            .expect("remote");
        assert!(
            !state.fetch_due(),
            "attaching counts as a fetch, so the first one waits for the interval"
        );

        state.last_fetch = Some(Instant::now() - Duration::from_secs(11 * 60));
        assert!(state.fetch_due(), "the interval has passed");
        std::fs::remove_dir_all(path).ok();
    }

    #[test]
    fn preferences_default_to_everything_off() {
        let preferences = GitPreferences::default();
        assert!(!preferences.commit_on_save);
        assert!(!preferences.push_after_commit);
        assert_eq!(preferences.fetch_minutes, 0);
    }
}
