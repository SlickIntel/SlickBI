//! The SlickBI desktop window and the entry point that also serves the CLI.

#![forbid(unsafe_code)]

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;

use eframe::egui;
use slickbi_app::{
    Appearance, CleanOp, FieldInfo, GitOutcome, GitState, RecentFiles, Session, Shelf,
    TablePreview, UiSettings, load_ui_settings, save_ui_settings, workspace_name_suggestion,
    workspace_path,
};
use slickbi_connectors::DatabaseKind;
use slickbi_scene::{Bar, LEGEND_HEIGHT, Scene, SeriesKind, TITLE_SPACE};
use slickbi_spec::{
    Agg, Channel, DataModelId, DataType, FieldId, FilterOp, Margins, Mark, Orientation, PageSetup,
    PageSize, ParamId, QueryId, ReportTarget, Role, Scalar,
};

/// One binary: no arguments opens the window, a command runs the CLI, and MCP will be a command
/// here too. The installer puts this binary in the app bundle and on `PATH`, so there is one
/// installation and one version to report.
fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    if !slickbi_cli::is_gui_launch(&arguments) {
        return slickbi_cli::run_main(&arguments);
    }

    match run_window() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run_window() -> eframe::Result {
    std::panic::set_hook(Box::new(|info| {
        let payload = info.payload();
        let message = payload
            .downcast_ref::<&str>()
            .map(|message| (*message).to_owned())
            .or_else(|| payload.downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "non-string panic payload".to_owned());
        let location = info
            .location()
            .map(|location| format!("{}:{}", location.file(), location.line()))
            .unwrap_or_else(|| "unknown location".to_owned());
        let line = format!("panic at {location}: {message}");
        slickbi_app::append_log(&line);
        eprintln!("{line}");
    }));
    slickbi_app::append_log(&format!(
        "start SlickBI {} on {} {} ({})",
        env!("CARGO_PKG_VERSION"),
        std::env::consts::OS,
        std::env::consts::ARCH,
        if cfg!(debug_assertions) {
            "debug"
        } else {
            "release"
        }
    ));
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1320.0, 860.0])
            .with_min_inner_size([820.0, 560.0])
            .with_title("SlickBI"),
        ..Default::default()
    };
    eframe::run_native(
        "SlickBI",
        options,
        Box::new(|cc| Ok(Box::new(SlickBiApp::new(cc)))),
    )
}

/// The payload carried when dragging a field from the data pane onto a shelf.
struct DragField {
    field: FieldId,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Data,
    Charts,
    Reports,
}

/// Whether a report is being shown or composed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum ReportMode {
    #[default]
    Present,
    Edit,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ResizeHandle {
    Left,
    Right,
    Top,
    Bottom,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

#[derive(Clone, Copy)]
struct ElementDrag {
    index: usize,
    origin: egui::Pos2,
    frame: slickbi_spec::Rect,
    handle: Option<ResizeHandle>,
}

#[derive(Default)]
struct ReportEditState {
    selected: Option<usize>,
    drag: Option<ElementDrag>,
    text_edit: Option<(usize, String)>,
    guides: Vec<(bool, f64)>,
}

/// An action requested by the tab strip, applied after the strip is drawn.
enum TabAction {
    Activate(usize),
    StartRename(usize, String),
    CommitRename(usize, String),
    CancelRename,
    Duplicate(usize),
    Close(usize),
    Move(usize, isize),
    Add,
}

/// An action requested by the report element list, applied after the list is drawn.
enum ElementAction {
    Remove(usize),
    Reorder(usize, isize),
    Front(usize),
    Back(usize),
    Move(usize, f64, f64),
    Resize(usize, f64, f64),
}

/// A spreadsheet waiting for the user to choose one of its sheets.
/// The "save as" prompt: where the project goes, what it is called, and whether to keep it in git.
struct SaveDialog {
    /// The folder the project's own folder is created in.
    parent: PathBuf,
    /// The typed name of the project folder.
    name: String,
    /// Whether to run `git init` in the new folder.
    initialise_git: bool,
    /// Whether git is installed, so the checkbox can be shown or explained.
    git_available: bool,
    /// Why the last attempt did not save.
    error: Option<String>,
}

struct SheetPick {
    path: PathBuf,
    kind: slickbi_connectors::SpreadsheetKind,
    sheets: Vec<String>,
}

struct SlickBiApp {
    session: Session,
    mode: Mode,
    path_input: String,
    sheet_pick: Option<SheetPick>,
    show_start: bool,
    start_error: Option<String>,
    notice: Option<String>,
    known_issues_open: bool,
    examples_open: bool,
    settings_open: bool,
    appearance: Appearance,
    report_mode: ReportMode,
    report_fit_window: bool,
    report_fullscreen: bool,
    report_zoom: f32,
    report_edit: ReportEditState,
    recent: RecentFiles,
    current_workbook: Option<PathBuf>,

    calc_open: bool,
    calc_name: String,
    calc_expr: String,
    calc_error: Option<String>,
    calc_span: Option<(usize, usize)>,

    filter_open: bool,
    filter_field: Option<FieldId>,
    filter_op: FilterOp,
    filter_value: String,
    filter_parameter: Option<ParamId>,

    renaming: Option<(usize, String)>,
    pending_delete: Option<(usize, Vec<String>)>,

    format_field: Option<FieldId>,
    format_decimals: u8,
    format_thousands: bool,
    format_currency: String,
    format_pattern: String,

    connect_open: bool,
    connect_kind: DatabaseKind,
    connect_location: String,
    connect_user: String,
    connect_password: String,
    connect_table: String,
    connect_tables: Vec<String>,
    connect_error: Option<String>,
    connect_live: bool,
    dark: bool,

    description_field: Option<FieldId>,
    description_text: String,

    rename_field: Option<FieldId>,
    rename_text: String,
    rename_error: Option<String>,
    folder_field: Option<FieldId>,
    folder_text: String,
    show_hidden: bool,

    git: GitState,
    git_open: bool,
    git_commit_open: bool,
    git_commit_title: String,
    git_commit_description: String,
    git_push_open: bool,
    git_push_branch: String,
    git_remote_input: String,
    save_dialog: Option<SaveDialog>,

    data_selected: Option<(DataModelId, String)>,
    data_page: usize,
    data_page_size: usize,
    data_preview: Option<TablePreview>,
    data_error: Option<String>,
    data_calc_name: String,
    data_calc_expr: String,
    data_calc_error: Option<String>,

    queries_open: bool,
    query_selected: Option<QueryId>,
    query_name: String,
    query_sql: String,
    query_error: Option<String>,

    parameters_open: bool,
    parameter_editing: Option<ParamId>,
    parameter_name: String,
    parameter_type: DataType,
    parameter_value: String,
    parameter_error: Option<String>,
}

impl SlickBiApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        install_fonts(&cc.egui_ctx);
        let settings = load_ui_settings();
        let appearance = settings.appearance;
        let mut git = GitState::default();
        git.preferences = settings.git;
        let dark = resolve_dark(&cc.egui_ctx, appearance);
        cc.egui_ctx.set_theme(theme_preference(appearance));
        install_style(&cc.egui_ctx, dark);

        SlickBiApp {
            session: Session::new(),
            mode: Mode::Charts,
            path_input: String::new(),
            sheet_pick: None,
            show_start: true,
            start_error: None,
            notice: None,
            known_issues_open: false,
            examples_open: false,
            settings_open: false,
            appearance,
            report_mode: ReportMode::Present,
            report_fit_window: true,
            report_fullscreen: false,
            report_zoom: 1.0,
            report_edit: ReportEditState::default(),
            recent: RecentFiles::load(),
            current_workbook: None,
            calc_open: false,
            calc_name: String::new(),
            calc_expr: String::new(),
            calc_error: None,
            calc_span: None,
            filter_open: false,
            filter_field: None,
            filter_op: FilterOp::Equal,
            filter_value: String::new(),
            filter_parameter: None,
            renaming: None,
            pending_delete: None,
            format_field: None,
            format_decimals: 0,
            format_thousands: false,
            format_currency: String::new(),
            format_pattern: String::new(),
            connect_open: false,
            connect_kind: DatabaseKind::Sqlite,
            connect_location: String::new(),
            connect_user: String::new(),
            connect_password: String::new(),
            connect_table: String::new(),
            connect_tables: Vec::new(),
            connect_error: None,
            connect_live: true,
            dark,
            description_field: None,
            description_text: String::new(),
            rename_field: None,
            rename_text: String::new(),
            rename_error: None,
            folder_field: None,
            folder_text: String::new(),
            show_hidden: false,
            git,
            git_open: false,
            git_commit_open: false,
            git_commit_title: String::new(),
            git_commit_description: String::new(),
            git_push_open: false,
            git_push_branch: String::new(),
            git_remote_input: String::new(),
            save_dialog: None,
            data_selected: None,
            data_page: 0,
            data_page_size: 100,
            data_preview: None,
            data_error: None,
            data_calc_name: String::new(),
            data_calc_expr: String::new(),
            data_calc_error: None,
            queries_open: false,
            query_selected: None,
            query_name: String::new(),
            query_sql: String::new(),
            query_error: None,
            parameters_open: false,
            parameter_editing: None,
            parameter_name: String::new(),
            parameter_type: DataType::Number,
            parameter_value: String::new(),
            parameter_error: None,
        }
    }

    fn open_path(&mut self, path: PathBuf) {
        if path.is_dir() {
            self.open_workbook(path);
            return;
        }
        if path
            .extension()
            .and_then(|extension| extension.to_str())
            .is_some_and(|extension| extension.eq_ignore_ascii_case("scz"))
        {
            self.open_workbook(path);
            return;
        }
        if let Some(kind) = slickbi_connectors::SpreadsheetKind::from_path(&path) {
            match self.session.spreadsheet_sheets(&path, kind) {
                Ok(sheets) if sheets.len() > 1 => {
                    self.sheet_pick = Some(SheetPick { path, kind, sheets });
                }
                Ok(_) => match self.session.load_spreadsheet(&path, kind) {
                    Ok(()) => self.opened_source(),
                    Err(error) => {
                        self.report_error(format!("Could not load {}: {error}", path.display()))
                    }
                },
                Err(error) => {
                    self.report_error(format!("Could not read {}: {error}", path.display()))
                }
            }
            return;
        }
        match self.session.load_path(&path) {
            Ok(()) => self.opened_source(),
            Err(error) => self.report_error(format!("Could not load {}: {error}", path.display())),
        }
    }

    /// A data source was added; there is no workbook file yet. Show it in the Data workspace.
    fn opened_source(&mut self) {
        self.show_start = false;
        self.current_workbook = None;
        self.start_error = None;
        self.notice = None;
        self.mode = Mode::Data;
        self.data_selected = None;
        self.select_first_table();
    }

    fn report_error(&mut self, message: String) {
        slickbi_app::append_log(&message);
        if self.show_start {
            self.start_error = Some(message);
        } else {
            self.notice = Some(message);
        }
    }

    /// The text testers can copy into a bug report.
    fn diagnostics(&self) -> String {
        format!(
            "SlickBI {}\nOS: {} {}\nProfile: {}\nWorkbook: {}\nWorksheets: {}\nSource: {}\nRecent file: {}\nLog: {}",
            env!("CARGO_PKG_VERSION"),
            std::env::consts::OS,
            std::env::consts::ARCH,
            if cfg!(debug_assertions) {
                "debug"
            } else {
                "release"
            },
            self.current_workbook
                .as_ref()
                .map(|path| path.display().to_string())
                .unwrap_or_else(|| "(unsaved)".to_owned()),
            self.session.worksheet_count(),
            if self.session.is_live() {
                "live database"
            } else {
                "file or snapshot"
            },
            slickbi_app::recent_files_path()
                .map(|path| path.display().to_string())
                .unwrap_or_else(|| "(none)".to_owned()),
            slickbi_app::log_path()
                .map(|path| path.display().to_string())
                .unwrap_or_else(|| "(none)".to_owned()),
        )
    }

    fn open_log_folder(&self) {
        let Some(log) = slickbi_app::log_path() else {
            return;
        };
        let folder = log.parent().unwrap_or(&log);
        #[cfg(target_os = "macos")]
        let _ = std::process::Command::new("open").arg(folder).spawn();
        #[cfg(target_os = "windows")]
        let _ = std::process::Command::new("explorer").arg(folder).spawn();
        #[cfg(all(unix, not(target_os = "macos")))]
        let _ = std::process::Command::new("xdg-open").arg(folder).spawn();
    }

    /// Opens a saved project and records it in the recent list.
    fn open_workbook(&mut self, path: PathBuf) {
        match self.session.open(&path) {
            Ok(()) => {
                self.recent.remember(&path);
                self.current_workbook = Some(path.clone());
                self.attach_git(&path);
                self.data_selected = None;
                self.data_preview = None;
                self.show_start = false;
                self.start_error = None;
                self.notice = None;
                self.mode = Mode::Charts;
                self.report_mode = ReportMode::Present;
                self.report_fullscreen = false;
            }
            Err(error) => {
                self.report_error(format!("Could not open {}: {error}", path.display()));
                self.recent.prune();
            }
        }
    }

    /// Saves the workbook into its project folder and remembers it.
    fn save_project(&mut self, path: PathBuf) {
        match self.session.save(&path) {
            Ok(()) => {
                self.recent.remember(&path);
                self.current_workbook = Some(path.clone());
                self.notice = Some("Saved the project.".to_owned());
                self.attach_git(&path);

                if self.git.is_repository() && self.git.preferences.commit_on_save {
                    self.open_commit_dialog();
                }
            }
            Err(error) => {
                self.report_error(format!("Could not save {}: {error}", path.display()));
            }
        }
    }

    /// Asks where a new project folder goes, then for its name.
    fn begin_save(&mut self) {
        let Some(parent) = rfd::FileDialog::new()
            .set_title("Choose the folder the project folder goes in")
            .pick_folder()
        else {
            return;
        };
        self.save_dialog = Some(SaveDialog {
            parent,
            name: workspace_name_suggestion(&self.session.workbook().meta.name),
            initialise_git: true,
            git_available: GitState::available(),
            error: None,
        });
    }

    /// Reopens the current project from disk, after a pull changed its files.
    fn reload_project(&mut self) {
        let Some(path) = self.current_workbook.clone() else {
            return;
        };
        match self.session.open(&path) {
            Ok(()) => {
                self.attach_git(&path);
                self.notice = Some("Pulled; the project was reloaded from disk.".to_owned());
            }
            Err(error) => {
                self.report_error(format!("Pulled, but the project did not reopen: {error}"))
            }
        }
    }

    /// Points the git state at the project, keeping the remote field in step.
    fn attach_git(&mut self, path: &Path) {
        self.git.attach(path);
        self.git_remote_input = self.git.remote().unwrap_or_default().to_owned();
        if let Some(status) = self.git.status() {
            self.git_push_branch = status.branch.clone();
        }
    }

    /// The fetch interval label for the combo box.
    fn fetch_interval_label(minutes: u32) -> String {
        match minutes {
            0 => "Never".to_owned(),
            1 => "minute".to_owned(),
            other => format!("{other} minutes"),
        }
    }

    /// The top-bar label: the branch and whether the working tree has changes.
    fn git_button_label(&self) -> String {
        match self.git.status() {
            Some(status) => {
                let dirty = if status.is_dirty() { " ●" } else { "" };
                format!("Git ⎇ {}{dirty}", status.branch)
            }
            None => "Git".to_owned(),
        }
    }

    /// Shows the commit dialog, proposing a title for this save.
    fn open_commit_dialog(&mut self) {
        let name = self.session.workbook().meta.name.clone();
        self.git_commit_title = format!("Update {name}");
        self.git_commit_description.clear();
        self.git_commit_open = true;
    }

    /// Shows the push dialog on the current branch.
    fn open_push_dialog(&mut self) {
        self.git_push_branch = self
            .git
            .status()
            .map(|status| status.branch.clone())
            .unwrap_or_else(|| "main".to_owned());
        self.git_push_open = true;
    }

    /// Writes the appearance and git preferences to the settings file.
    fn persist_settings(&self) {
        save_ui_settings(&UiSettings {
            appearance: self.appearance,
            git: self.git.preferences.clone(),
        });
    }

    /// The launch screen: start a new report, open one, try the sample, or resume a recent file.
    fn start_screen(&mut self, ui: &mut egui::Ui) {
        self.recent.prune();
        let recents = self.recent.paths().to_vec();
        egui::CentralPanel::default().show(ui, |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(54.0);
                ui.label(
                    egui::RichText::new("SlickBI")
                        .heading()
                        .strong()
                        .size(38.0),
                );
                ui.add_space(2.0);
                ui.label(
                    egui::RichText::new(
                        "Your data, your charts, your reports — on your machine.",
                    )
                    .weak(),
                );
                ui.add_space(26.0);

                if ui
                    .add_sized([320.0, 36.0], egui::Button::new("New report"))
                    .clicked()
                {
                    self.session.new_workbook();
                    self.current_workbook = None;
                    self.show_start = false;
                    self.start_error = None;
                    self.notice = None;
                    self.mode = Mode::Charts;
                }
                ui.add_space(6.0);
                if ui
                    .add_sized([320.0, 36.0], egui::Button::new("Open project…"))
                    .on_hover_text("A project folder of JSON, SQL and data files")
                    .clicked()
                    && let Some(path) = rfd::FileDialog::new().pick_folder()
                {
                    self.open_workbook(path);
                }
                ui.add_space(6.0);
                if ui
                    .add_sized([320.0, 36.0], egui::Button::new("Open a .scz workbook…"))
                    .on_hover_text("A single-file workbook made by an older build")
                    .clicked()
                    && let Some(path) = rfd::FileDialog::new()
                        .add_filter("SlickBI workbook", &["scz"])
                        .pick_file()
                {
                    self.open_workbook(path);
                }
                ui.add_space(6.0);
                if ui
                    .add_sized([320.0, 36.0], egui::Button::new("Open a data file…"))
                    .clicked()
                    && let Some(path) = rfd::FileDialog::new()
                        .add_filter(
                            "Data files",
                            &[
                                "csv", "tsv", "tab", "parquet", "json", "xlsx", "xlsm", "xlsb",
                                "xls", "ods", "numbers",
                            ],
                        )
                        .pick_file()
                {
                    self.open_path(path);
                }
                ui.add_space(6.0);
                if ui
                    .add_sized([320.0, 36.0], egui::Button::new("Browse 15 examples…"))
                    .clicked()
                {
                    self.examples_open = true;
                }
                ui.add_space(6.0);
                if ui
                    .add_sized([320.0, 36.0], egui::Button::new("Open the sample report"))
                    .clicked()
                {
                    match self.session.load_sample() {
                        Ok(()) => {
                            self.current_workbook = None;
                            self.show_start = false;
                            self.start_error = None;
                            self.notice = None;
                            self.mode = Mode::Charts;
                        }
                        Err(error) => self.start_error = Some(error.to_string()),
                    }
                }

                ui.add_space(26.0);
                ui.label(egui::RichText::new("RECENT").weak().small().strong());
                ui.add_space(4.0);
                if recents.is_empty() {
                    ui.label(
                        egui::RichText::new("No recent reports yet.")
                            .weak()
                            .small(),
                    );
                } else {
                    for path in &recents {
                        let name = path
                            .file_name()
                            .map(|name| name.to_string_lossy().into_owned())
                            .unwrap_or_else(|| path.display().to_string());
                        let label = format!("{name}    {}", path.display());
                        if ui
                            .add_sized([560.0, 30.0], egui::Button::new(label))
                            .on_hover_text(path.display().to_string())
                            .clicked()
                        {
                            self.open_workbook(path.clone());
                        }
                    }
                    if ui.small_button("Clear recent list").clicked() {
                        self.recent.clear();
                    }
                }

                if let Some(error) = &self.start_error {
                    ui.add_space(10.0);
                    ui.colored_label(egui::Color32::from_rgb(0xB0, 0x30, 0x20), error);
                }

                ui.add_space(22.0);
                ui.label(
                    egui::RichText::new(
                        "Or drop a CSV, Excel, Parquet or JSON file anywhere in this window.",
                    )
                    .weak()
                    .small(),
                );
                ui.label(
                    egui::RichText::new(
                        "A report is saved as a .scz workbook; opening one restores its data and charts.",
                    )
                    .weak()
                    .small(),
                );
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.small_button("Settings").clicked() {
                        self.settings_open = true;
                    }
                    if ui
                        .small_button("Known issues & diagnostics")
                        .clicked()
                    {
                        self.known_issues_open = true;
                    }
                });
            });
        });
    }

    /// Follow the operating-system theme while the preference is System.
    fn sync_appearance(&mut self, ctx: &egui::Context) {
        if self.appearance != Appearance::System {
            return;
        }
        let dark = resolve_dark(ctx, Appearance::System);
        if dark != self.dark {
            self.dark = dark;
            install_style(ctx, dark);
            ctx.request_repaint();
        }
    }

    /// Applies and persists a new appearance preference.
    fn apply_appearance(&mut self, ctx: &egui::Context) {
        self.dark = resolve_dark(ctx, self.appearance);
        ctx.set_theme(theme_preference(self.appearance));
        install_style(ctx, self.dark);
        self.persist_settings();
        ctx.request_repaint();
    }

    /// The Settings window: appearance is the first setting.
    fn settings_window(&mut self, ctx: &egui::Context) {
        if !self.settings_open {
            return;
        }
        let mut open = self.settings_open;
        let mut changed = false;
        egui::Window::new("Settings")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(420.0)
            .show(ctx, |ui| {
                ui.label(egui::RichText::new("APPEARANCE").small().strong().weak());
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    changed |= ui
                        .selectable_value(&mut self.appearance, Appearance::Light, "Light")
                        .clicked();
                    changed |= ui
                        .selectable_value(&mut self.appearance, Appearance::Dark, "Dark")
                        .clicked();
                    changed |= ui
                        .selectable_value(&mut self.appearance, Appearance::System, "System")
                        .clicked();
                });
                ui.add_space(6.0);
                ui.label(
                    egui::RichText::new(match self.appearance {
                        Appearance::System => {
                            "System follows the operating-system appearance and updates when it changes."
                        }
                        Appearance::Light => "Always use the light interface and light charts.",
                        Appearance::Dark => "Always use the dark interface and dark charts.",
                    })
                    .small()
                    .weak(),
                );
                ui.add_space(8.0);
                ui.separator();
                ui.label(
                    egui::RichText::new(format!(
                        "Effective now: {}",
                        if self.dark { "Dark" } else { "Light" }
                    ))
                    .small(),
                );
                if let Some(path) = slickbi_app::settings_path() {
                    ui.label(
                        egui::RichText::new(format!("Saved to {}", path.display()))
                            .small()
                            .weak(),
                    );
                }
            });
        self.settings_open = open;
        if changed {
            self.apply_appearance(ctx);
        }
    }

    fn top_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.add_space(4.0);
            ui.label(egui::RichText::new("SlickBI").heading().strong());
            if ui
                .small_button("Start")
                .on_hover_text("Back to the start screen")
                .clicked()
            {
                self.show_start = true;
                self.start_error = None;
            }
            ui.add_space(8.0);
            if ui
                .selectable_label(self.mode == Mode::Data, "Data")
                .on_hover_text("Sources, columns and calculations")
                .clicked()
            {
                self.mode = Mode::Data;
            }
            if ui
                .selectable_label(self.mode == Mode::Charts, "Charts")
                .clicked()
            {
                self.mode = Mode::Charts;
            }
            if ui
                .selectable_label(self.mode == Mode::Reports, "Reports")
                .clicked()
            {
                self.mode = Mode::Reports;
                self.report_mode = ReportMode::Present;
                self.report_fullscreen = false;
            }
            ui.add_space(8.0);
            if let Some(path) = &self.current_workbook {
                ui.label(
                    egui::RichText::new(
                        path.file_name()
                            .map(|name| name.to_string_lossy().into_owned())
                            .unwrap_or_else(|| path.display().to_string()),
                    )
                    .weak()
                    .small(),
                );
            }
            ui.add_space(8.0);

            ui.menu_button("Open", |ui| {
                if ui
                    .button("Project folder…")
                    .on_hover_text("A project is a folder of JSON, SQL and data files")
                    .clicked()
                {
                    if let Some(path) = rfd::FileDialog::new().pick_folder() {
                        self.open_workbook(path);
                    }
                    ui.close();
                }
                if ui
                    .button("Data file or .scz…")
                    .on_hover_text(
                        "Open a CSV, Parquet, Excel, database file or a single-file workbook",
                    )
                    .clicked()
                {
                    if let Some(path) = rfd::FileDialog::new()
                        .add_filter(
                            "SlickBI workbooks and data",
                            &[
                                "scz", "csv", "tsv", "tab", "parquet", "json", "xlsx", "xlsm",
                                "xlsb", "xls", "ods", "numbers",
                            ],
                        )
                        .pick_file()
                    {
                        self.open_path(path);
                    }
                    ui.close();
                }
            });
            if ui
                .button(self.git_button_label())
                .on_hover_text(
                    "This project's repository: branch, changes, remote, commit and push",
                )
                .clicked()
            {
                self.git_open = true;
            }
            if ui
                .button("Save")
                .on_hover_text("Save the project")
                .clicked()
            {
                match self.current_workbook.clone() {
                    Some(path) => self.save_project(path),
                    None => self.begin_save(),
                }
            }
            if ui.button("Save as…").clicked() {
                self.begin_save();
            }

            ui.add_enabled_ui(self.session.has_source(), |ui| {
                ui.menu_button("Export", |ui| {
                    if ui
                        .button("Workbook (.scz)…")
                        .on_hover_text("One file with the charts and reports, and no data")
                        .clicked()
                    {
                        if let Some(path) = rfd::FileDialog::new()
                            .add_filter("SlickBI workbook", &["scz"])
                            .save_file()
                            && let Err(error) = self.session.export_scz(&path)
                        {
                            self.report_error(format!(
                                "Could not export {}: {error}",
                                path.display()
                            ));
                        }
                        ui.close();
                    }
                    if ui.button("CSV…").clicked() {
                        if let Some(path) = rfd::FileDialog::new()
                            .add_filter("CSV", &["csv"])
                            .save_file()
                            && let Err(error) = self.session.export_csv(&path)
                        {
                            self.report_error(format!("Could not export CSV: {error}"));
                        }
                        ui.close();
                    }
                    if ui.button("Parquet…").clicked() {
                        if let Some(path) = rfd::FileDialog::new()
                            .add_filter("Parquet", &["parquet"])
                            .save_file()
                            && let Err(error) = self.session.export_parquet(&path)
                        {
                            self.report_error(format!("Could not export Parquet: {error}"));
                        }
                        ui.close();
                    }
                    if ui.button("Extract (Parquet)…").clicked() {
                        if let Some(path) = rfd::FileDialog::new()
                            .add_filter("Parquet", &["parquet"])
                            .save_file()
                            && let Err(error) = self.session.export_extract(&path)
                        {
                            self.report_error(format!("Could not write the extract: {error}"));
                        }
                        ui.close();
                    }
                });
            });

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_space(4.0);
                ui.menu_button("Help", |ui| {
                    if ui.button("Copy diagnostics").clicked() {
                        let text = self.diagnostics();
                        ui.ctx().copy_text(text);
                        ui.close();
                    }
                    if ui.button("Open log folder").clicked() {
                        self.open_log_folder();
                        ui.close();
                    }
                    if ui.button("Known issues").clicked() {
                        self.known_issues_open = true;
                        ui.close();
                    }
                });
                if ui
                    .button("Settings")
                    .on_hover_text("Appearance and application settings")
                    .clicked()
                {
                    self.settings_open = true;
                }
            });
        });

        if let Some(notice) = self.notice.clone() {
            ui.horizontal(|ui| {
                ui.colored_label(
                    egui::Color32::from_rgb(0xB0, 0x30, 0x20),
                    format!("⚠ {notice}"),
                );
                if ui.small_button("×").clicked() {
                    self.notice = None;
                }
            });
        }
    }

    /// The Data workspace: the sources in the workbook, a bounded preview of a table, and the
    /// column edits — type, date format, cleaning and calculations.
    fn data_ui(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.add_space(4.0);
            ui.label(egui::RichText::new("Data").heading().strong());
            if ui
                .button("Open file…")
                .on_hover_text("Add a CSV, Parquet, JSON or spreadsheet as a source")
                .clicked()
                && let Some(path) = rfd::FileDialog::new()
                    .add_filter(
                        "Data files",
                        &[
                            "csv", "tsv", "tab", "parquet", "json", "xlsx", "xlsm", "xlsb", "xls",
                            "ods", "numbers",
                        ],
                    )
                    .pick_file()
            {
                self.open_path(path);
            }
            if ui
                .button("Connect…")
                .on_hover_text("Connect to a SQLite, PostgreSQL or MySQL table")
                .clicked()
            {
                self.open_connect();
            }
            if ui
                .button("Queries…")
                .on_hover_text("SQL kept with the project")
                .clicked()
            {
                self.queries_open = true;
            }
        });
        ui.separator();

        if self.data_selected.is_none() {
            self.select_first_table();
        }

        egui::Panel::left("data-sources")
            .resizable(true)
            .default_size(250.0)
            .show(ui, |ui| {
                ui.add_space(4.0);
                ui.label(egui::RichText::new("SOURCES").small().strong().weak());
                let sources = self.session.data_sources();
                if sources.is_empty() {
                    ui.label(
                        egui::RichText::new(
                            "No sources yet. Open a file or connect a database to begin.",
                        )
                        .weak()
                        .small(),
                    );
                }
                for source in &sources {
                    ui.add_space(6.0);
                    ui.label(egui::RichText::new(&source.name).strong());
                    for table in &source.tables {
                        let selected = self.data_selected.as_ref().is_some_and(|(model, name)| {
                            model == &table.model && name == &table.name
                        });
                        let label = format!("{}  ·  {} columns", table.name, table.columns);
                        if ui.selectable_label(selected, label).clicked() {
                            self.data_selected = Some((table.model.clone(), table.name.clone()));
                            self.data_page = 0;
                            self.data_preview = None;
                            self.data_error = None;
                        }
                    }
                }
            });

        egui::Panel::right("data-columns")
            .resizable(true)
            .default_size(330.0)
            .show(ui, |ui| self.data_columns_ui(ui));

        egui::CentralPanel::default().show(ui, |ui| self.data_preview_ui(ui));
    }

    /// The columns of the selected table, with the edits this slice offers.
    fn data_columns_ui(&mut self, ui: &mut egui::Ui) {
        let Some((model, _)) = self.data_selected.clone() else {
            ui.label(
                egui::RichText::new("Select a table to edit its columns.")
                    .weak()
                    .small(),
            );
            return;
        };
        ui.add_space(4.0);
        ui.label(egui::RichText::new("COLUMNS").small().strong().weak());
        let mut changed = false;
        let fields = self.session.model_fields(&model);

        egui::ScrollArea::vertical()
            .max_height(340.0)
            .show(ui, |ui| {
                for field in &fields {
                    let current = self
                        .session
                        .model_field_type(&model, &field.id)
                        .unwrap_or(DataType::Text);
                    ui.horizontal(|ui| {
                        ui.label(&field.name);
                        let mut chosen = current;
                        egui::ComboBox::from_id_salt(("data-type", field.id.as_str()))
                            .selected_text(data_type_label(current))
                            .width(96.0)
                            .show_ui(ui, |ui| {
                                for candidate in [
                                    DataType::Integer,
                                    DataType::Number,
                                    DataType::Text,
                                    DataType::Boolean,
                                    DataType::Date,
                                    DataType::Timestamp,
                                ] {
                                    ui.selectable_value(
                                        &mut chosen,
                                        candidate,
                                        data_type_label(candidate),
                                    );
                                }
                            });
                        if chosen != current {
                            match self.session.set_model_field_type(&model, &field.id, chosen) {
                                Ok(()) => changed = true,
                                Err(error) => self.data_error = Some(error.to_string()),
                            }
                        }
                        if matches!(current, DataType::Text) {
                            for (op, label, hover) in [
                                (CleanOp::Lowercase, "aA", "Copy the column in lowercase"),
                                (CleanOp::Uppercase, "AA", "Copy the column in uppercase"),
                                (
                                    CleanOp::Trim,
                                    "trim",
                                    "Copy the column without surrounding spaces",
                                ),
                            ] {
                                if ui.small_button(label).on_hover_text(hover).clicked() {
                                    match self.session.clean_field(&model, &field.id, op) {
                                        Ok(_) => changed = true,
                                        Err(error) => self.data_error = Some(error.to_string()),
                                    }
                                }
                            }
                        }
                    });
                }
            });

        ui.add_space(4.0);
        if ui
            .button("Format dates as YYYY-MM-DD")
            .on_hover_text("Set one display pattern on every date and timestamp column")
            .clicked()
        {
            match self.session.format_dates_in_model(&model, "%Y-%m-%d") {
                Ok(0) => self.data_error = Some("this source has no date columns".to_owned()),
                Ok(_) => changed = true,
                Err(error) => self.data_error = Some(error.to_string()),
            }
        }

        ui.separator();
        ui.label(egui::RichText::new("Add a calculation").small().weak());
        ui.add(
            egui::TextEdit::singleline(&mut self.data_calc_name)
                .hint_text("Name")
                .desired_width(f32::INFINITY),
        );
        ui.add(
            egui::TextEdit::multiline(&mut self.data_calc_expr)
                .desired_rows(2)
                .hint_text("[amount] * 2")
                .desired_width(f32::INFINITY),
        );
        if ui.button("Add calculation").clicked() {
            let name = self.data_calc_name.trim().to_owned();
            let expression = self.data_calc_expr.trim().to_owned();
            match self
                .session
                .add_calculated_field_to(&model, &name, &expression)
            {
                Ok(_) => {
                    self.data_calc_name.clear();
                    self.data_calc_expr.clear();
                    self.data_calc_error = None;
                    changed = true;
                }
                Err(error) => self.data_calc_error = Some(error.to_string()),
            }
        }
        if let Some(error) = &self.data_calc_error {
            ui.colored_label(egui::Color32::from_rgb(0xB0, 0x30, 0x20), error);
        }
        if let Some(error) = &self.data_error {
            ui.colored_label(egui::Color32::from_rgb(0xB0, 0x30, 0x20), error);
        }

        if changed {
            self.data_preview = None;
        }
    }

    /// A bounded preview of the selected table.
    fn data_preview_ui(&mut self, ui: &mut egui::Ui) {
        let Some((_, table)) = self.data_selected.clone() else {
            ui.centered_and_justified(|ui| {
                ui.label(egui::RichText::new("Select a table to preview it.").weak())
            });
            return;
        };

        if self.data_preview.is_none() && self.data_error.is_none() {
            let offset = self.data_page * self.data_page_size;
            match self.session.preview(&table, self.data_page_size, offset) {
                Ok(preview) => self.data_preview = Some(preview),
                Err(error) => self.data_error = Some(error.to_string()),
            }
        }
        let Some(preview) = self.data_preview.clone() else {
            if let Some(error) = &self.data_error {
                ui.colored_label(egui::Color32::from_rgb(0xB0, 0x30, 0x20), error);
            }
            return;
        };

        let pages = (preview.total as usize)
            .div_ceil(self.data_page_size.max(1))
            .max(1);
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(&table).strong());
            ui.label(
                egui::RichText::new(format!("{} rows", preview.total))
                    .weak()
                    .small(),
            );
            if ui
                .add_enabled(self.data_page > 0, egui::Button::new("<"))
                .clicked()
            {
                self.data_page -= 1;
                self.data_preview = None;
            }
            ui.label(format!("page {} of {pages}", self.data_page + 1));
            if ui
                .add_enabled(self.data_page + 1 < pages, egui::Button::new(">"))
                .clicked()
            {
                self.data_page += 1;
                self.data_preview = None;
            }
            egui::ComboBox::from_id_salt("data-page-size")
                .selected_text(format!("{} rows", self.data_page_size))
                .show_ui(ui, |ui| {
                    for size in [50usize, 100, 250] {
                        if ui
                            .selectable_value(
                                &mut self.data_page_size,
                                size,
                                format!("{size} rows"),
                            )
                            .clicked()
                        {
                            self.data_page = 0;
                            self.data_preview = None;
                        }
                    }
                });
        });
        ui.separator();
        egui::ScrollArea::both().show(ui, |ui| {
            egui::Grid::new("data-preview")
                .striped(true)
                .show(ui, |ui| {
                    for column in &preview.columns {
                        ui.label(egui::RichText::new(column).strong().small());
                    }
                    ui.end_row();
                    for row in &preview.rows {
                        for cell in row {
                            ui.label(egui::RichText::new(cell).small().monospace());
                        }
                        ui.end_row();
                    }
                });
        });
    }

    /// Selects the first table of the first source, when nothing is selected.
    fn select_first_table(&mut self) {
        let Some(source) = self.session.data_sources().into_iter().next() else {
            return;
        };
        if let Some(table) = source.tables.into_iter().next() {
            self.data_selected = Some((table.model, table.name));
            self.data_page = 0;
            self.data_preview = None;
            self.data_error = None;
        }
    }

    fn charts_ui(&mut self, ui: &mut egui::Ui) {
        // The tab strip and the mark row sit above the panels, on the window background, which
        // eframe clears with a fixed colour. Paint them on the panel colour instead so the header
        // belongs to the application in both themes.
        egui::Frame::NONE
            .fill(ui.visuals().panel_fill)
            .inner_margin(egui::Margin::symmetric(8, 2))
            .show(ui, |ui| self.worksheet_tabs(ui));
        egui::Panel::left("data")
            .resizable(true)
            .default_size(280.0)
            .show(ui, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    self.data_pane(ui);
                    self.shelves(ui);
                    self.filters(ui);
                });
            });
        egui::CentralPanel::default().show(ui, |ui| {
            self.chart_panel(ui);
        });
    }

    fn worksheet_tabs(&mut self, ui: &mut egui::Ui) {
        let count = self.session.worksheet_count();
        let active = self.session.active();
        let names: Vec<String> = self
            .session
            .workbook()
            .worksheets
            .iter()
            .map(|w| w.name.clone())
            .collect();

        let dark = self.dark;
        let ink = if dark {
            egui::Color32::WHITE
        } else {
            egui::Color32::BLACK
        };
        let selected_fill = ui.visuals().selection.bg_fill;
        let strip_fill = ui.visuals().panel_fill;

        let mut action: Option<TabAction> = None;
        let strip = egui::Frame::NONE
            .fill(strip_fill)
            .inner_margin(egui::Margin::symmetric(8, 2));
        strip.show(ui, |ui| {
            rule(ui, ink);
            ui.add_space(3.0);
            ui.horizontal_wrapped(|ui| {
                // A little air between the tabs, and padding inside each one, so names read cleanly.
                ui.spacing_mut().item_spacing.x = 6.0;
                for (index, name) in names.iter().enumerate() {
                    if let Some((renaming, buffer)) = self.renaming.as_mut()
                        && *renaming == index
                    {
                        let response = ui.text_edit_singleline(buffer);
                        response.request_focus();
                        if ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                            action = Some(TabAction::CommitRename(index, buffer.clone()));
                        } else if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                            action = Some(TabAction::CancelRename);
                        }
                        continue;
                    }

                    let selected = index == active;
                    let button = egui::Button::new(egui::RichText::new(name).color(if selected {
                        egui::Color32::WHITE
                    } else {
                        ink
                    }))
                    .fill(if selected { selected_fill } else { strip_fill })
                    .stroke(egui::Stroke::new(1.0, ink))
                    .corner_radius(6.0);
                    let response = ui.add(button);
                    if response.clicked() {
                        action = Some(TabAction::Activate(index));
                    }
                    if response.double_clicked() {
                        action = Some(TabAction::StartRename(index, name.clone()));
                    }
                    response.context_menu(|ui| {
                        if ui.button("Rename").clicked() {
                            action = Some(TabAction::StartRename(index, name.clone()));
                            ui.close();
                        }
                        if ui.button("Duplicate").clicked() {
                            action = Some(TabAction::Duplicate(index));
                            ui.close();
                        }
                        if ui.button("Move left").clicked() {
                            action = Some(TabAction::Move(index, -1));
                            ui.close();
                        }
                        if ui.button("Move right").clicked() {
                            action = Some(TabAction::Move(index, 1));
                            ui.close();
                        }
                        if ui.button("Close").clicked() {
                            action = Some(TabAction::Close(index));
                            ui.close();
                        }
                    });
                }
                let add = egui::Button::new(egui::RichText::new("+").color(ink))
                    .fill(strip_fill)
                    .stroke(egui::Stroke::new(1.0, ink))
                    .corner_radius(6.0);
                if ui.add(add).clicked() {
                    action = Some(TabAction::Add);
                }
            });
            ui.add_space(3.0);
            rule(ui, ink);
        });

        ui.horizontal(|ui| {
            ui.add_space(2.0);
            ui.label(egui::RichText::new("Mark").weak().small());
            for (mark, label) in [
                (Mark::Bar, "Bar"),
                (Mark::Line, "Line"),
                (Mark::Area, "Area"),
                (Mark::Point, "Point"),
                (Mark::Arc, "Pie"),
                (Mark::Donut, "Donut"),
                (Mark::Text, "KPI"),
                (Mark::Table, "Table"),
                (Mark::Rect, "Heatmap"),
            ] {
                let selected = self
                    .session
                    .active_worksheet()
                    .is_some_and(|w| w.mark == mark);
                // Same treatment as a tab, so the selected mark is as readable as the selected
                // chart: white on the selection colour, the theme's ink otherwise.
                let button = egui::Button::new(egui::RichText::new(label).color(if selected {
                    egui::Color32::WHITE
                } else {
                    ink
                }))
                .fill(if selected { selected_fill } else { strip_fill })
                .stroke(egui::Stroke::new(1.0, ink))
                .corner_radius(6.0);
                if ui.add(button).clicked() {
                    self.session.set_mark(mark);
                }
            }
        });

        if let Some(suggested) = self.session.suggested_mark()
            && self
                .session
                .active_worksheet()
                .is_some_and(|worksheet| worksheet.mark != suggested)
            && ui
                .small_button(format!("Suggest {}", mark_label(suggested)))
                .clicked()
        {
            self.session.set_mark(suggested);
        }

        let _ = count;
        if let Some(action) = action {
            self.apply_tab_action(action);
        }
    }

    fn apply_tab_action(&mut self, action: TabAction) {
        match action {
            TabAction::Activate(index) => self.session.set_active(index),
            TabAction::StartRename(index, name) => self.renaming = Some((index, name)),
            TabAction::CommitRename(index, name) => {
                self.session.rename_worksheet(index, &name);
                self.renaming = None;
            }
            TabAction::CancelRename => self.renaming = None,
            TabAction::Duplicate(index) => self.session.duplicate_worksheet(index),
            TabAction::Move(index, delta) => self.session.move_worksheet(index, delta),
            TabAction::Close(index) => {
                let Some(worksheet) = self
                    .session
                    .workbook()
                    .worksheets
                    .get(index)
                    .map(|w| w.id.clone())
                else {
                    return;
                };
                let used = self.session.used_in(&worksheet);
                if used.is_empty() {
                    self.session.remove_worksheet(index);
                } else {
                    self.pending_delete = Some((index, used));
                }
            }
            TabAction::Add => self.session.add_worksheet(),
        }
    }

    fn data_pane(&mut self, ui: &mut egui::Ui) {
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("DATA").weak().small().strong());
            if self.session.is_live() {
                ui.label(
                    egui::RichText::new("live")
                        .small()
                        .color(egui::Color32::from_rgb(0x2E, 0x7D, 0x32)),
                );
            }
        });

        let (dimensions, measures) = self.session.field_groups();
        if dimensions.is_empty() && measures.is_empty() {
            ui.label("Drop a CSV, Parquet or JSON file onto the window.");
            if ui.button("Open the sample workbook").clicked() {
                let _ = self.session.load_sample();
            }
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label("Or path:");
                ui.text_edit_singleline(&mut self.path_input);
                if ui.button("Load").clicked() && !self.path_input.is_empty() {
                    self.open_path(PathBuf::from(self.path_input.trim().to_owned()));
                }
            });
            return;
        }

        ui.label(
            egui::RichText::new("Drag a field onto a shelf, or click it to place it.")
                .weak()
                .small(),
        );
        ui.add_space(4.0);
        ui.checkbox(&mut self.show_hidden, "Show hidden fields");
        self.field_section(ui, "Dimensions", &dimensions);
        ui.add_space(6.0);
        self.field_section(ui, "Measures", &measures);

        ui.add_space(10.0);
        ui.horizontal(|ui| {
            if ui.button("ƒ  New calculation").clicked() {
                self.calc_open = true;
                self.calc_error = None;
                self.calc_span = None;
            }
            if ui.button("Parameters…").clicked() {
                self.open_parameters();
            }
        });
    }

    /// One role's fields, with unfiled fields first and each folder as a collapsible section.
    fn field_section(&mut self, ui: &mut egui::Ui, title: &str, fields: &[FieldInfo]) {
        if fields.is_empty() {
            return;
        }
        ui.label(egui::RichText::new(title).weak().small());
        let mut folders: Vec<Option<String>> = vec![None];
        for field in fields {
            if let Some(folder) = &field.folder
                && !folders
                    .iter()
                    .any(|known| known.as_deref() == Some(folder.as_str()))
            {
                folders.push(Some(folder.clone()));
            }
        }
        for folder in folders {
            let members: Vec<&FieldInfo> = fields
                .iter()
                .filter(|field| field.folder == folder && (self.show_hidden || !field.hidden))
                .collect();
            if members.is_empty() {
                continue;
            }
            match folder {
                Some(name) => {
                    egui::CollapsingHeader::new(
                        egui::RichText::new(name.as_str()).small().strong(),
                    )
                    .id_salt(("field-folder", title, name.as_str()))
                    .default_open(true)
                    .show(ui, |ui| {
                        for field in members {
                            self.field_card(ui, field);
                        }
                    });
                }
                None => {
                    for field in members {
                        self.field_card(ui, field);
                    }
                }
            }
        }
    }

    fn field_card(&mut self, ui: &mut egui::Ui, field: &FieldInfo) {
        let id = field.id.clone();
        let payload = DragField { field: id.clone() };
        let inner = ui.dnd_drag_source(egui::Id::unique(("field", id.as_str())), payload, |ui| {
            let mut text = egui::RichText::new(field.name.clone());
            if field.hidden {
                text = text.weak().italics();
            }
            let button = egui::Button::new(text).min_size(egui::vec2(ui.available_width(), 26.0));
            ui.add(button)
        });
        let mut response = inner.inner;
        if let Some(description) = self.session.field_description(&id) {
            response = response.on_hover_text(description);
        }
        if response.clicked() {
            let shelf = if field.role == Role::Measure {
                Shelf::Y
            } else {
                Shelf::X
            };
            self.session.assign(shelf, &id);
        }
        response.context_menu(|ui| {
            if ui.button("Rename…").clicked() {
                self.open_rename(&id);
                ui.close();
            }
            if ui.button("Folder…").clicked() {
                self.open_folder(&id);
                ui.close();
            }
            if field.folder.is_some() && ui.button("Remove from folder").clicked() {
                self.session.set_field_folder(&id, None);
                ui.close();
            }
            if ui
                .button(if field.hidden { "Unhide" } else { "Hide" })
                .clicked()
            {
                self.session.set_field_hidden(&id, !field.hidden);
                ui.close();
            }
            if ui.button("Move up").clicked() {
                self.session.move_field(&id, -1);
                ui.close();
            }
            if ui.button("Move down").clicked() {
                self.session.move_field(&id, 1);
                ui.close();
            }
            ui.separator();
            if ui.button("Format…").clicked() {
                self.open_format(&id);
                ui.close();
            }
            if ui.button("Description…").clicked() {
                self.open_description(&id);
                ui.close();
            }
            ui.menu_button("Type", |ui| {
                let current = self.session.field_type(&id);
                for (data_type, label) in [
                    (DataType::Text, "Text"),
                    (DataType::Integer, "Integer"),
                    (DataType::Number, "Number"),
                    (DataType::Boolean, "Boolean"),
                    (DataType::Date, "Date"),
                    (DataType::Timestamp, "Timestamp"),
                ] {
                    if ui
                        .selectable_label(current == Some(data_type), label)
                        .clicked()
                    {
                        self.session.set_field_type(&id, data_type);
                        ui.close();
                    }
                }
            });
        });
    }

    /// Loads a field's name into the rename editor.
    fn open_rename(&mut self, id: &FieldId) {
        self.rename_text = self.field_name(id).unwrap_or_default();
        self.rename_error = None;
        self.rename_field = Some(id.clone());
    }

    /// Loads a field's folder into the folder editor.
    fn open_folder(&mut self, id: &FieldId) {
        self.folder_text = self.session.field_folder(id).unwrap_or_default();
        self.folder_field = Some(id.clone());
    }

    /// Loads a field's description into the editor and opens it.
    fn open_description(&mut self, id: &FieldId) {
        self.description_text = self.session.field_description(id).unwrap_or_default();
        self.description_field = Some(id.clone());
    }

    /// Loads a field's current format into the editor and opens it.
    fn open_format(&mut self, id: &FieldId) {
        self.format_pattern = match self.session.field_type(id) {
            Some(DataType::Date) => "%Y-%m-%d".to_owned(),
            Some(DataType::Timestamp) => "%Y-%m-%d %H:%M".to_owned(),
            _ => String::new(),
        };
        match self.session.field_format(id) {
            Some(slickbi_spec::FieldFormat::Number {
                decimals,
                thousands,
                currency,
            }) => {
                self.format_decimals = decimals;
                self.format_thousands = thousands;
                self.format_currency = currency.unwrap_or_default();
            }
            Some(slickbi_spec::FieldFormat::Date { pattern }) => {
                self.format_pattern = pattern;
                self.format_decimals = 0;
                self.format_thousands = false;
                self.format_currency.clear();
            }
            _ => {
                self.format_decimals = 0;
                self.format_thousands = false;
                self.format_currency.clear();
            }
        }
        self.format_field = Some(id.clone());
    }

    fn shelves(&mut self, ui: &mut egui::Ui) {
        ui.add_space(12.0);
        ui.label(egui::RichText::new("SHELVES").weak().small().strong());
        for (shelf, label, hint) in [
            (Shelf::X, "Columns", "Drop a dimension here"),
            (Shelf::Y, "Rows", "Drop a measure here"),
            (Shelf::Color, "Color", "Drop a dimension here to split"),
            (Shelf::Size, "Size", "Drop a measure to size points"),
            (Shelf::Text, "Text", "Drop a field to label marks"),
            (Shelf::Detail, "Detail", "Drop a field to split marks"),
            (Shelf::Tooltip, "Tooltip", "Drop a field for the tooltip"),
        ] {
            ui.label(egui::RichText::new(label).small());
            self.shelf_drop_zone(ui, shelf, hint);
            ui.add_space(4.0);
        }
    }

    fn shelf_drop_zone(&mut self, ui: &mut egui::Ui, shelf: Shelf, hint: &str) {
        let channel = self.shelf_channel(shelf);
        let name = channel
            .as_ref()
            .and_then(|c| self.field_name(&c.field))
            .unwrap_or_default();

        let (_, payload) = ui.dnd_drop_zone::<DragField, _>(shelf_frame(ui), |ui| {
            if let Some(channel) = &channel {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(&name).strong().monospace());
                    agg_combo(ui, shelf_id(shelf), channel.agg, |agg| {
                        self.session.set_agg(shelf, agg)
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("×").clicked() {
                            self.session.clear(shelf);
                        }
                    });
                });
            } else {
                ui.label(egui::RichText::new(hint).weak());
            }
        });
        if let Some(payload) = payload {
            self.session.assign(shelf, &payload.field);
        }
    }

    fn shelf_channel(&self, shelf: Shelf) -> Option<Channel> {
        let worksheet = self.session.active_worksheet()?;
        match shelf {
            Shelf::X => worksheet.encoding.x.clone(),
            Shelf::Y => worksheet.encoding.y.clone(),
            Shelf::Color => worksheet.encoding.color.clone(),
            Shelf::Size => worksheet.encoding.size.clone(),
            Shelf::Text => worksheet.encoding.text.clone(),
            Shelf::Detail => worksheet.encoding.detail.first().cloned(),
            Shelf::Tooltip => worksheet.encoding.tooltip.first().cloned(),
        }
    }

    fn field_name(&self, id: &FieldId) -> Option<String> {
        let worksheet = self.session.active_worksheet()?;
        let model = self
            .session
            .workbook()
            .models
            .iter()
            .find(|m| m.id == worksheet.model)?;
        model
            .fields
            .iter()
            .find(|f| &f.id == id)
            .map(|f| f.name.clone())
    }

    fn filters(&mut self, ui: &mut egui::Ui) {
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("FILTERS").weak().small().strong());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.small_button("+").clicked() {
                    self.filter_open = true;
                    self.filter_value.clear();
                    self.filter_parameter = None;
                    if self.filter_field.is_none() {
                        self.filter_field = self
                            .session
                            .field_groups()
                            .0
                            .first()
                            .map(|field| field.id.clone());
                    }
                }
            });
        });

        let Some(worksheet) = self.session.active_worksheet() else {
            return;
        };
        let filters = worksheet.filters.clone();
        if filters.is_empty() {
            ui.label(egui::RichText::new("No filters").weak().small());
        }
        for (index, filter) in filters.iter().enumerate() {
            ui.horizontal(|ui| {
                let name = self
                    .field_name(&filter.field)
                    .unwrap_or_else(|| filter.field.to_string());
                let detail = match &filter.parameter {
                    Some(id) => self
                        .session
                        .parameter_name(id)
                        .map(|name| format!("[{name}]"))
                        .unwrap_or_else(|| "[missing parameter]".to_owned()),
                    None => describe_filter(&filter.op, &filter.values),
                };
                ui.label(egui::RichText::new(format!("{name} {detail}")).small());
                if ui.small_button("×").clicked() {
                    self.session.remove_filter(index);
                }
            });
        }
    }

    fn chart_panel(&mut self, ui: &mut egui::Ui) {
        let dark = self.dark;
        let theme = chart_theme(dark);
        egui::Frame::NONE
            .inner_margin(egui::Margin::same(12))
            .show(ui, |ui| {
                self.chart_toolbar(ui);
                ui.add_space(6.0);

                if let Some(error) = self.session.error() {
                    ui.colored_label(
                        egui::Color32::from_rgb(0xB0, 0x30, 0x20),
                        format!("⚠ {error}"),
                    );
                    ui.add_space(4.0);
                }

                egui::Frame::NONE
                    .fill(theme.background)
                    .corner_radius(10.0)
                    .stroke(egui::Stroke::new(1.0, theme.separator))
                    .inner_margin(egui::Margin::same(10))
                    .show(ui, |ui| match self.session.scene() {
                        Some(scene) => draw_scene(ui, scene, dark, 1.0, None),
                        None => {
                            ui.allocate_ui_with_layout(
                                egui::vec2(ui.available_width(), 360.0),
                                egui::Layout::centered_and_justified(egui::Direction::TopDown),
                                |ui| {
                                    ui.label(
                                        egui::RichText::new(
                                            "Put a dimension on Columns and a measure on Rows \
                                             to draw a chart.",
                                        )
                                        .weak(),
                                    );
                                },
                            );
                        }
                    });
            });
    }

    fn chart_toolbar(&mut self, ui: &mut egui::Ui) {
        let sort = self.sort_state();
        let limit = self
            .session
            .active_worksheet()
            .and_then(|w| w.limit)
            .unwrap_or(0);
        let used_in = self
            .session
            .active_worksheet()
            .map(|w| self.session.used_in(&w.id))
            .unwrap_or_default();

        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Sort").small().weak());
            let label = match sort {
                None => "None",
                Some((Shelf::X, false)) => "Columns ↑",
                Some((Shelf::X, true)) => "Columns ↓",
                Some((Shelf::Y, false)) => "Rows ↑",
                Some((Shelf::Y, true)) => "Rows ↓",
                Some(_) => "None",
            };
            egui::ComboBox::from_id_salt("sort-combo")
                .selected_text(label)
                .show_ui(ui, |ui| {
                    if ui.selectable_label(sort.is_none(), "None").clicked() {
                        self.session.clear_sort();
                    }
                    for (shelf, label, descending) in [
                        (Shelf::X, "Columns ↑", false),
                        (Shelf::X, "Columns ↓", true),
                        (Shelf::Y, "Rows ↑", false),
                        (Shelf::Y, "Rows ↓", true),
                    ] {
                        if ui
                            .selectable_label(sort == Some((shelf, descending)), label)
                            .clicked()
                        {
                            self.session.set_sort(shelf, descending);
                        }
                    }
                });

            ui.add_space(10.0);
            ui.label(egui::RichText::new("Limit").small().weak());
            let mut value = limit;
            if ui
                .add(
                    egui::DragValue::new(&mut value)
                        .range(0..=1_000_000u32)
                        .speed(1.0),
                )
                .changed()
            {
                self.session
                    .set_limit(if value == 0 { None } else { Some(value) });
            }

            if !used_in.is_empty() {
                ui.add_space(10.0);
                ui.label(
                    egui::RichText::new(format!("Used in: {}", used_in.join(", ")))
                        .small()
                        .weak(),
                );
            }
        });
    }

    fn sort_state(&self) -> Option<(Shelf, bool)> {
        let worksheet = self.session.active_worksheet()?;
        let key = worksheet.sort.first()?;
        let x = worksheet.encoding.x.as_ref();
        let y = worksheet.encoding.y.as_ref();
        if x.is_some_and(|c| c.field == key.field) {
            Some((Shelf::X, key.descending))
        } else if y.is_some_and(|c| c.field == key.field) {
            Some((Shelf::Y, key.descending))
        } else {
            None
        }
    }

    fn reports_ui(&mut self, ui: &mut egui::Ui) {
        if self.session.worksheet_count() == 0 {
            ui.centered_and_justified(|ui| {
                ui.label(
                    egui::RichText::new(
                        "Open a data file to build charts, then compose them into a report.",
                    )
                    .weak(),
                );
            });
            return;
        }
        match self.report_mode {
            ReportMode::Present => self.present_reports_ui(ui),
            ReportMode::Edit => self.edit_reports_ui(ui),
        }
    }

    fn present_reports_ui(&mut self, ui: &mut egui::Ui) {
        if self.session.reports().is_empty() {
            ui.centered_and_justified(|ui| {
                ui.label(egui::RichText::new("No reports yet — create one in Edit mode.").weak());
            });
            return;
        }
        let count = self.session.reports().len();
        let active = self.session.active_report();
        let (previous, next) = ui.input(|input| {
            (
                input.key_pressed(egui::Key::ArrowLeft),
                input.key_pressed(egui::Key::ArrowRight),
            )
        });
        if previous && count > 0 {
            self.session.set_active_report((active + count - 1) % count);
        }
        if next && count > 0 {
            self.session.set_active_report((active + 1) % count);
        }
        let name = self
            .session
            .active_report_doc()
            .map(|report| report.name.clone())
            .unwrap_or_default();
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(format!("{name} · Present")).strong());
            if count > 1 {
                ui.label(
                    egui::RichText::new(format!("{} / {}", active + 1, count))
                        .small()
                        .weak(),
                );
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Full screen").clicked() {
                    self.report_fullscreen = true;
                    self.report_fit_window = true;
                    ui.ctx()
                        .send_viewport_cmd(egui::ViewportCommand::Fullscreen(true));
                }
                if ui
                    .selectable_label(self.report_fit_window, "Fit window")
                    .clicked()
                {
                    self.report_fit_window = true;
                }
                if ui.button("Edit").clicked() {
                    self.report_mode = ReportMode::Edit;
                    self.report_fit_window = true;
                }
                ui.label(egui::RichText::new("Zoom").small().weak());
                ui.add(
                    egui::DragValue::new(&mut self.report_zoom)
                        .range(0.25..=4.0)
                        .speed(0.05)
                        .suffix("×"),
                );
            });
        });
        ui.separator();
        egui::CentralPanel::default().show(ui, |ui| {
            if self.report_fit_window && (self.report_zoom - 1.0).abs() < 0.01 {
                self.report_canvas(ui, true);
            } else {
                egui::ScrollArea::both()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        self.report_canvas(ui, self.report_fit_window);
                    });
            }
        });
    }

    fn fullscreen_reports_ui(&mut self, ui: &mut egui::Ui) {
        if ui.input(|input| input.key_pressed(egui::Key::Escape)) {
            self.report_fullscreen = false;
            ui.ctx()
                .send_viewport_cmd(egui::ViewportCommand::Fullscreen(false));
            return;
        }
        let count = self.session.reports().len();
        if count > 1 {
            let active = self.session.active_report();
            if ui.input(|input| input.key_pressed(egui::Key::ArrowLeft)) {
                self.session.set_active_report((active + count - 1) % count);
            }
            if ui.input(|input| input.key_pressed(egui::Key::ArrowRight)) {
                self.session.set_active_report((active + 1) % count);
            }
        }
        egui::CentralPanel::default().show(ui, |ui| {
            if (self.report_zoom - 1.0).abs() < 0.01 {
                self.report_canvas(ui, true);
            } else {
                egui::ScrollArea::both()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        self.report_canvas(ui, true);
                    });
            }
        });
    }

    fn edit_reports_ui(&mut self, ui: &mut egui::Ui) {
        if self.session.worksheet_count() == 0 {
            ui.centered_and_justified(|ui| {
                ui.label(
                    egui::RichText::new(
                        "Open a data file to build charts, then compose them into a report.",
                    )
                    .weak(),
                );
            });
            return;
        }

        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Report · Edit").strong());
            ui.label(
                egui::RichText::new("Drag charts from the list; use handles to resize.")
                    .small()
                    .weak(),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Present").clicked() {
                    self.report_mode = ReportMode::Present;
                    self.report_fit_window = true;
                    self.report_fullscreen = false;
                }
                ui.label(egui::RichText::new("Zoom").small().weak());
                ui.add(
                    egui::DragValue::new(&mut self.report_zoom)
                        .range(0.25..=4.0)
                        .speed(0.05)
                        .suffix("×"),
                );
            });
        });
        ui.separator();

        egui::Panel::left("report-palette")
            .resizable(true)
            .default_size(300.0)
            .show(ui, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    self.report_palette(ui);
                });
            });

        egui::CentralPanel::default().show(ui, |ui| {
            // A report is a fixed-size canvas and can be much taller than the window. Keep the
            // canvas at its natural height inside a vertical scroll area instead of letting the
            // bottom elements fall outside the viewport with no way to reach them.
            egui::ScrollArea::both()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    self.report_canvas(ui, false);
                });
        });
    }

    fn report_palette(&mut self, ui: &mut egui::Ui) {
        ui.add_space(8.0);
        ui.label(egui::RichText::new("REPORT").weak().small().strong());

        let reports: Vec<(usize, String)> = self
            .session
            .reports()
            .iter()
            .enumerate()
            .map(|(i, r)| (i, r.name.clone()))
            .collect();
        let active = self.session.active_report();

        ui.horizontal(|ui| {
            egui::ComboBox::from_id_salt("report-combo")
                .selected_text(
                    reports
                        .iter()
                        .find(|(i, _)| *i == active)
                        .map(|(_, n)| n.clone())
                        .unwrap_or_else(|| "None".to_owned()),
                )
                .show_ui(ui, |ui| {
                    for (index, name) in &reports {
                        if ui.selectable_label(*index == active, name).clicked() {
                            self.session.set_active_report(*index);
                        }
                    }
                });
            if ui.button("+ New").clicked() {
                let name = format!("Report {}", self.session.reports().len() + 1);
                self.session.add_report(&name);
            }
        });

        if self.session.reports().is_empty() {
            ui.add_space(4.0);
            ui.label(
                egui::RichText::new("Create a report, then add charts and text to it.")
                    .weak()
                    .small(),
            );
            return;
        }

        let target = self
            .session
            .report_target(active)
            .unwrap_or(ReportTarget::Screen);
        let mut page = match target {
            ReportTarget::Screen => PageSetup {
                size: PageSize::A4,
                orientation: Orientation::Portrait,
                margins: Margins::inch(),
            },
            ReportTarget::Print { page } => page,
        };
        let mut page_changed = false;
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Page").small().weak());
            let label = match target {
                ReportTarget::Screen => "Screen",
                ReportTarget::Print { page } => match page.size {
                    PageSize::A4 => "A4",
                    PageSize::Letter => "Letter",
                    PageSize::Legal => "Legal",
                    PageSize::Custom { .. } => "Custom",
                },
            };
            egui::ComboBox::from_id_salt("report-page-combo")
                .selected_text(label)
                .show_ui(ui, |ui| {
                    if ui.selectable_label(matches!(target, ReportTarget::Screen), "Screen").clicked() {
                        self.session.set_report_target(active, ReportTarget::Screen);
                    }
                    for (size, name) in [
                        (PageSize::A4, "A4"),
                        (PageSize::Letter, "Letter"),
                        (PageSize::Legal, "Legal"),
                        (PageSize::Custom { width: custom_page_size(page).0, height: custom_page_size(page).1 }, "Custom"),
                    ] {
                        if ui.selectable_label(
                            matches!(target, ReportTarget::Print { page: current } if current.size == size),
                            name,
                        ).clicked() {
                            page.size = size;
                            page_changed = true;
                        }
                    }
                });
        });
        if let ReportTarget::Print { .. } = target {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Orientation").small().weak());
                egui::ComboBox::from_id_salt("report-orientation")
                    .selected_text(match page.orientation {
                        Orientation::Portrait => "Portrait",
                        Orientation::Landscape => "Landscape",
                    })
                    .show_ui(ui, |ui| {
                        for (orientation, name) in [
                            (Orientation::Portrait, "Portrait"),
                            (Orientation::Landscape, "Landscape"),
                        ] {
                            if ui
                                .selectable_label(page.orientation == orientation, name)
                                .clicked()
                            {
                                page.orientation = orientation;
                                page_changed = true;
                            }
                        }
                    });
            });
            if let PageSize::Custom { width, height } = page.size {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("W H").small().weak());
                    let mut w = width as f32;
                    let mut h = height as f32;
                    if ui
                        .add(egui::DragValue::new(&mut w).range(200.0..=4000.0))
                        .changed()
                    {
                        page.size = PageSize::Custom {
                            width: w as f64,
                            height,
                        };
                        page_changed = true;
                    }
                    if ui
                        .add(egui::DragValue::new(&mut h).range(200.0..=4000.0))
                        .changed()
                    {
                        page.size = PageSize::Custom {
                            width,
                            height: h as f64,
                        };
                        page_changed = true;
                    }
                });
            }
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Margins").small().weak());
                let mut m = page.margins;
                for (label, value) in [
                    ("T", &mut m.top),
                    ("R", &mut m.right),
                    ("B", &mut m.bottom),
                    ("L", &mut m.left),
                ] {
                    ui.label(egui::RichText::new(label).small().weak());
                    if ui
                        .add(egui::DragValue::new(value).range(0.0..=200.0))
                        .changed()
                    {
                        page_changed = true;
                    }
                }
                if page_changed {
                    page.margins = m;
                }
            });
        }
        if page_changed && !matches!(target, ReportTarget::Screen) {
            self.session
                .set_report_target(active, ReportTarget::Print { page });
        }

        let theme = self
            .session
            .active_report_doc()
            .and_then(|r| r.theme.clone());
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Theme").small().weak());
            let label = theme.as_deref().unwrap_or("Auto");
            egui::ComboBox::from_id_salt("theme-combo")
                .selected_text(label)
                .show_ui(ui, |ui| {
                    for (value, name) in [
                        (None, "Auto"),
                        (Some("light".to_owned()), "Light"),
                        (Some("slate".to_owned()), "Slate"),
                        (Some("warm".to_owned()), "Warm"),
                    ] {
                        if ui.selectable_label(theme == value, name).clicked() {
                            self.session.set_report_theme(active, value);
                        }
                    }
                });
        });

        ui.separator();
        ui.label(egui::RichText::new("ADD").weak().small().strong());
        if ui.button("+ Add active chart").clicked()
            && let Some(worksheet) = self.session.active_worksheet()
        {
            let id = worksheet.id.clone();
            self.session.add_chart_to_report(&id);
        }
        ui.label(egui::RichText::new("Worksheets").weak().small());
        let worksheets: Vec<(usize, String)> = self
            .session
            .workbook()
            .worksheets
            .iter()
            .enumerate()
            .map(|(i, w)| (i, w.name.clone()))
            .collect();
        for (index, name) in worksheets {
            let id = self.session.workbook().worksheets[index].id.clone();
            let source = ui.dnd_drag_source(
                egui::Id::unique(("report-worksheet", index)),
                id.clone(),
                |ui| ui.button(format!("+ {name}")),
            );
            if source.inner.clicked() {
                self.session.add_chart_to_report(&id);
            }
        }
        if ui.button("+ Text block").clicked() {
            self.session.add_text_to_report("# New section");
        }

        ui.separator();
        ui.label(egui::RichText::new("ELEMENTS").weak().small().strong());
        self.report_elements(ui);
    }

    fn report_elements(&mut self, ui: &mut egui::Ui) {
        let report = self.session.active_report();
        let Some(doc) = self.session.reports().get(report) else {
            return;
        };
        let count = doc.elements.len();
        if count == 0 {
            ui.label(egui::RichText::new("Nothing yet").weak().small());
        }

        let mut action: Option<ElementAction> = None;
        for index in 0..count {
            let frame = self
                .session
                .reports()
                .get(report)
                .and_then(|report| report.elements.get(index))
                .map(|element| element.frame);

            let worksheet = self
                .session
                .chart_element(report, index)
                .map(|(id, _)| id.clone());
            if let Some(worksheet) = worksheet {
                let name = self
                    .session
                    .workbook()
                    .worksheets
                    .iter()
                    .find(|w| w.id == worksheet)
                    .map(|w| w.name.clone())
                    .unwrap_or_else(|| "Chart".to_owned());
                let title = self
                    .session
                    .chart_title(report, index)
                    .map(|t| t.to_owned())
                    .unwrap_or_default();
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(format!("Chart · {name}")).small());
                    if ui
                        .small_button("Edit chart")
                        .on_hover_text("Open the worksheet fields in Charts mode")
                        .clicked()
                        && self.session.activate_worksheet(&worksheet)
                    {
                        self.mode = Mode::Charts;
                    }
                    self.element_buttons(ui, index, &mut action);
                });
                let mut buffer = title;
                if ui
                    .add(
                        egui::TextEdit::singleline(&mut buffer)
                            .hint_text("Title override")
                            .desired_width(f32::INFINITY),
                    )
                    .changed()
                {
                    self.session.set_chart_title(report, index, &buffer);
                }
                self.element_style(ui, report, index);
            }

            if let Some(text) = self
                .session
                .text_element(report, index)
                .map(|t| t.to_owned())
            {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("Text").small());
                    self.element_buttons(ui, index, &mut action);
                });
                let mut buffer = text;
                if ui
                    .add(
                        egui::TextEdit::multiline(&mut buffer)
                            .desired_rows(2)
                            .desired_width(f32::INFINITY),
                    )
                    .changed()
                {
                    self.session.set_text_element(report, index, &buffer);
                }
            }

            if let Some(frame) = frame {
                self.element_geometry(ui, index, frame, &mut action);
            }
            ui.separator();
        }

        if let Some(action) = action {
            match action {
                ElementAction::Remove(index) => self.session.remove_report_element(report, index),
                ElementAction::Reorder(index, delta) => {
                    self.session.reorder_element(report, index, delta);
                }
                ElementAction::Front(index) => {
                    let last = self.session.reports()[report]
                        .elements
                        .len()
                        .saturating_sub(1);
                    self.session.reorder_element_to(report, index, last);
                }
                ElementAction::Back(index) => {
                    self.session.reorder_element_to(report, index, 0);
                }
                ElementAction::Move(index, dx, dy) => {
                    self.session.move_element(report, index, dx, dy);
                }
                ElementAction::Resize(index, width, height) => {
                    self.session.resize_element(report, index, width, height);
                }
            }
        }
    }

    /// The reorder and remove buttons shown on each element row.
    fn element_buttons(&self, ui: &mut egui::Ui, index: usize, action: &mut Option<ElementAction>) {
        if ui
            .small_button("↑")
            .on_hover_text("Send backward")
            .clicked()
        {
            *action = Some(ElementAction::Reorder(index, -1));
        }
        if ui
            .small_button("↓")
            .on_hover_text("Bring forward")
            .clicked()
        {
            *action = Some(ElementAction::Reorder(index, 1));
        }
        if ui.small_button("⇤").on_hover_text("Send to back").clicked() {
            *action = Some(ElementAction::Back(index));
        }
        if ui
            .small_button("⇥")
            .on_hover_text("Bring to front")
            .clicked()
        {
            *action = Some(ElementAction::Front(index));
        }
        if ui
            .small_button("×")
            .on_hover_text("Remove from report")
            .clicked()
        {
            *action = Some(ElementAction::Remove(index));
        }
    }

    /// The nudge and resize controls for one element.
    fn element_geometry(
        &self,
        ui: &mut egui::Ui,
        index: usize,
        frame: slickbi_spec::Rect,
        action: &mut Option<ElementAction>,
    ) {
        ui.horizontal(|ui| {
            if ui.small_button("◀").on_hover_text("Move left").clicked() {
                *action = Some(ElementAction::Move(index, -20.0, 0.0));
            }
            if ui.small_button("▲").on_hover_text("Move up").clicked() {
                *action = Some(ElementAction::Move(index, 0.0, -20.0));
            }
            if ui.small_button("▼").on_hover_text("Move down").clicked() {
                *action = Some(ElementAction::Move(index, 0.0, 20.0));
            }
            if ui.small_button("▶").on_hover_text("Move right").clicked() {
                *action = Some(ElementAction::Move(index, 20.0, 0.0));
            }
            ui.label(egui::RichText::new("W").small().weak());
            let mut width = frame.width as f32;
            if ui
                .add(
                    egui::DragValue::new(&mut width)
                        .range(80.0..=4000.0)
                        .speed(5.0),
                )
                .changed()
            {
                *action = Some(ElementAction::Resize(index, width as f64, frame.height));
            }
            ui.label(egui::RichText::new("H").small().weak());
            let mut height = frame.height as f32;
            if ui
                .add(
                    egui::DragValue::new(&mut height)
                        .range(60.0..=4000.0)
                        .speed(5.0),
                )
                .changed()
            {
                *action = Some(ElementAction::Resize(index, frame.width, height as f64));
            }
        });
    }

    /// The presentation override toggles for one chart element.
    fn element_style(&mut self, ui: &mut egui::Ui, report: usize, index: usize) {
        let Some(mut overrides) = self.session.chart_overrides(report, index) else {
            return;
        };
        let mut changed = false;
        ui.horizontal(|ui| {
            let mut show_title = overrides.show_title.unwrap_or(true);
            if ui.checkbox(&mut show_title, "Title").changed() {
                overrides.show_title = Some(show_title);
                changed = true;
            }
            let mut show_legend = overrides.show_legend.unwrap_or(true);
            if ui.checkbox(&mut show_legend, "Legend").changed() {
                overrides.show_legend = Some(show_legend);
                changed = true;
            }
            let mut show_axes = overrides.show_axes.unwrap_or(true);
            if ui.checkbox(&mut show_axes, "Axes").changed() {
                overrides.show_axes = Some(show_axes);
                changed = true;
            }
            let mut border = overrides.border.unwrap_or(false);
            if ui.checkbox(&mut border, "Border").changed() {
                overrides.border = Some(border);
                changed = true;
            }
            ui.label(egui::RichText::new("Pad").small().weak());
            let mut padding = overrides.padding.unwrap_or(0.0) as f32;
            if ui
                .add(
                    egui::DragValue::new(&mut padding)
                        .range(0.0..=48.0)
                        .speed(1.0),
                )
                .changed()
            {
                overrides.padding = Some(padding as f64);
                changed = true;
            }
            ui.label(egui::RichText::new("Bg").small().weak());
            let mut background = overrides.background.clone().unwrap_or_default();
            if ui
                .add(
                    egui::TextEdit::singleline(&mut background)
                        .hint_text("#ffffff")
                        .desired_width(90.0),
                )
                .changed()
            {
                overrides.background = if background.trim().is_empty() {
                    None
                } else {
                    Some(background.trim().to_owned())
                };
                changed = true;
            }
        });
        if changed {
            self.session.set_chart_overrides(report, index, overrides);
        }
    }

    fn report_canvas(&mut self, ui: &mut egui::Ui, fit_window: bool) {
        if self.session.reports().is_empty() {
            ui.centered_and_justified(|ui| {
                ui.label(
                    egui::RichText::new("No reports yet — create one in the panel on the left.")
                        .weak(),
                );
            });
            return;
        }

        let Some(report) = self.session.active_report_doc().cloned() else {
            return;
        };

        // The report name is a document header, outside the element canvas, so an element's
        // frame coordinates map directly onto the canvas with nothing hidden underneath.
        ui.add_space(4.0);
        ui.label(egui::RichText::new(&report.name).heading());
        let report_index = self.session.active_report();
        if let Some(cross) = self
            .session
            .cross_filter()
            .filter(|cross| cross.report == report_index)
            .cloned()
        {
            ui.add_space(2.0);
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(format!("Filtered by {}", cross.label)).small());
                if ui.small_button("Clear").clicked() {
                    self.session.clear_cross_filter();
                }
            });
        }
        ui.add_space(6.0);

        let actions = paint_report_document(
            ui,
            &mut self.session,
            &report,
            report_index,
            ReportPaintOptions {
                dark: self.dark,
                editing: self.report_mode == ReportMode::Edit,
                fit_window,
                zoom: self.report_zoom,
            },
            &mut self.report_edit,
        );
        if let Some(index) = actions.remove {
            self.session.remove_report_element(report_index, index);
        }
        if let Some(worksheet) = actions.jump
            && self.session.activate_worksheet(&worksheet)
        {
            self.mode = Mode::Charts;
        }
    }

    fn calc_window(&mut self, ctx: &egui::Context) {
        if !self.calc_open {
            return;
        }
        let mut open = self.calc_open;
        egui::Window::new("New calculation")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(420.0)
            .show(ctx, |ui| {
                ui.label(egui::RichText::new("Field name").small().weak());
                ui.text_edit_singleline(&mut self.calc_name);
                ui.add_space(6.0);
                ui.label(egui::RichText::new("Expression").small().weak());
                let error_span = self.calc_span;
                let mut layouter =
                    move |ui: &egui::Ui, text: &dyn egui::TextBuffer, wrap_width: f32| {
                        let mut job = egui::text::LayoutJob::default();
                        job.wrap.max_width = wrap_width;
                        let source = text.as_str();
                        let base = egui::TextFormat {
                            font_id: egui::FontId::monospace(13.0),
                            color: ui.visuals().text_color(),
                            ..Default::default()
                        };
                        let span = error_span.filter(|(start, end)| {
                            start <= end
                                && *end <= source.len()
                                && source.is_char_boundary(*start)
                                && source.is_char_boundary(*end)
                        });
                        match span {
                            Some((start, end)) => {
                                if start > 0 {
                                    job.append(&source[..start], 0.0, base.clone());
                                }
                                job.append(
                                    &source[start..end],
                                    0.0,
                                    egui::TextFormat {
                                        font_id: egui::FontId::monospace(13.0),
                                        color: ui.visuals().text_color(),
                                        background: egui::Color32::from_rgba_unmultiplied(
                                            0xB0, 0x30, 0x20, 70,
                                        ),
                                        ..Default::default()
                                    },
                                );
                                if end < source.len() {
                                    job.append(&source[end..], 0.0, base);
                                }
                            }
                            None => job.append(source, 0.0, base),
                        }
                        ui.painter().layout_job(job)
                    };
                ui.add(
                    egui::TextEdit::multiline(&mut self.calc_expr)
                        .desired_rows(3)
                        .desired_width(f32::INFINITY)
                        .layouter(&mut layouter),
                );
                ui.add_space(4.0);
                ui.label(
                    egui::RichText::new(
                        "Fields are written [Like This]. Try: [amount] / [units], or SUM([amount]).",
                    )
                    .weak()
                    .small(),
                );
                if expression_has_division(&self.calc_expr) {
                    ui.add_space(4.0);
                    ui.colored_label(
                        egui::Color32::from_rgb(0xB8, 0x7A, 0x00),
                        "Division by zero returns NULL for that row; check the divisor.",
                    );
                }
                if let Some(error) = &self.calc_error {
                    ui.add_space(4.0);
                    ui.colored_label(egui::Color32::from_rgb(0xB0, 0x30, 0x20), error);
                }
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button("Add field").clicked() && !self.calc_name.trim().is_empty() {
                        let name = self.calc_name.trim().to_owned();
                        let expr = self.calc_expr.clone();
                        match self.session.add_calculated_field(&name, &expr) {
                            Ok(()) => {
                                self.calc_open = false;
                                self.calc_name.clear();
                                self.calc_expr.clear();
                                self.calc_error = None;
                                self.calc_span = None;
                            }
                            Err(error) => {
                                self.calc_span = error.span().map(|span| (span.start, span.end));
                                self.calc_error = Some(error.to_string());
                            }
                        }
                    }
                    if ui.button("Cancel").clicked() {
                        self.calc_open = false;
                        self.calc_error = None;
                        self.calc_span = None;
                    }
                });
            });
        self.calc_open = open;
    }

    fn filter_window(&mut self, ctx: &egui::Context) {
        if !self.filter_open {
            return;
        }
        let mut open = self.filter_open;
        egui::Window::new("Add filter")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(360.0)
            .show(ctx, |ui| {
                let fields: Vec<FieldInfo> = {
                    let (d, m) = self.session.field_groups();
                    d.into_iter().chain(m).collect()
                };
                ui.label(egui::RichText::new("Field").small().weak());
                let selected = self.filter_field.clone();
                egui::ComboBox::from_id_salt("filter-field")
                    .selected_text(
                        fields
                            .iter()
                            .find(|field| Some(&field.id) == selected.as_ref())
                            .map(|field| field.name.clone())
                            .unwrap_or_else(|| "Field".to_owned()),
                    )
                    .show_ui(ui, |ui| {
                        for field in &fields {
                            ui.selectable_value(
                                &mut self.filter_field,
                                Some(field.id.clone()),
                                &field.name,
                            );
                        }
                    });

                ui.add_space(6.0);
                ui.label(egui::RichText::new("Condition").small().weak());
                egui::ComboBox::from_id_salt("filter-op")
                    .selected_text(op_label(self.filter_op))
                    .show_ui(ui, |ui| {
                        for (op, label) in OP_OPTIONS {
                            ui.selectable_value(&mut self.filter_op, op, label);
                        }
                    });

                let parameter_ok = op_accepts_parameter(self.filter_op);
                if !parameter_ok {
                    self.filter_parameter = None;
                }
                if parameter_ok {
                    ui.add_space(6.0);
                    ui.label(egui::RichText::new("Value source").small().weak());
                    let selected = self
                        .filter_parameter
                        .as_ref()
                        .and_then(|id| self.session.parameter_name(id))
                        .map(str::to_owned)
                        .unwrap_or_else(|| "Literal".to_owned());
                    let parameters = self.session.parameters().to_vec();
                    egui::ComboBox::from_id_salt("filter-parameter")
                        .selected_text(selected)
                        .show_ui(ui, |ui| {
                            if ui
                                .selectable_label(self.filter_parameter.is_none(), "Literal")
                                .clicked()
                            {
                                self.filter_parameter = None;
                            }
                            for parameter in &parameters {
                                if ui
                                    .selectable_label(
                                        self.filter_parameter.as_ref() == Some(&parameter.id),
                                        &parameter.name,
                                    )
                                    .clicked()
                                {
                                    self.filter_parameter = Some(parameter.id.clone());
                                }
                            }
                        });
                }
                if self.filter_parameter.is_none() {
                    ui.add_space(6.0);
                    ui.label(egui::RichText::new("Value").small().weak());
                    ui.text_edit_singleline(&mut self.filter_value);
                }

                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button("Apply").clicked()
                        && let Some(field) = self.filter_field.clone()
                    {
                        if let Some(parameter) = self.filter_parameter.clone() {
                            self.session
                                .add_parameter_filter(&field, self.filter_op, &parameter);
                            self.filter_open = false;
                        } else {
                            let values = parse_value(&self.filter_value);
                            if !values.is_empty() || self.filter_op == FilterOp::IsNull {
                                self.session.add_filter(&field, self.filter_op, values);
                                self.filter_open = false;
                            }
                        }
                    }
                    if ui.button("Cancel").clicked() {
                        self.filter_open = false;
                    }
                });
            });
        self.filter_open = open;
    }

    fn parameters_window(&mut self, ctx: &egui::Context) {
        if !self.parameters_open {
            return;
        }
        let mut open = self.parameters_open;
        let parameters = self.session.parameters().to_vec();
        egui::Window::new("Parameters")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(420.0)
            .show(ctx, |ui| {
                if parameters.is_empty() {
                    ui.label(egui::RichText::new("No parameters yet.").weak().small());
                }
                for parameter in &parameters {
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(format!(
                                "{} ({})",
                                parameter.name,
                                data_type_label(parameter.data_type)
                            ))
                            .strong(),
                        );
                        ui.label(
                            egui::RichText::new(parameter_text(&parameter.value))
                                .weak()
                                .small(),
                        );
                        if ui.small_button("Edit").clicked() {
                            self.parameter_editing = Some(parameter.id.clone());
                            self.parameter_name = parameter.name.clone();
                            self.parameter_type = parameter.data_type;
                            self.parameter_value = parameter_text(&parameter.value);
                            self.parameter_error = None;
                        }
                        if ui.small_button("Remove").clicked() {
                            match self.session.remove_parameter(&parameter.id) {
                                Ok(()) => self.parameter_error = None,
                                Err(error) => self.parameter_error = Some(error.to_string()),
                            }
                        }
                    });
                }

                ui.separator();
                let heading = if self.parameter_editing.is_some() {
                    "Edit parameter"
                } else {
                    "New parameter"
                };
                ui.label(egui::RichText::new(heading).strong());
                ui.label(egui::RichText::new("Name").small().weak());
                ui.text_edit_singleline(&mut self.parameter_name);
                ui.label(egui::RichText::new("Type").small().weak());
                egui::ComboBox::from_id_salt("parameter-type")
                    .selected_text(data_type_label(self.parameter_type))
                    .show_ui(ui, |ui| {
                        for data_type in [
                            DataType::Integer,
                            DataType::Number,
                            DataType::Text,
                            DataType::Boolean,
                            DataType::Date,
                            DataType::Timestamp,
                        ] {
                            ui.selectable_value(
                                &mut self.parameter_type,
                                data_type,
                                data_type_label(data_type),
                            );
                        }
                    });
                ui.label(egui::RichText::new("Value").small().weak());
                ui.text_edit_singleline(&mut self.parameter_value);
                if let Some(error) = &self.parameter_error {
                    ui.add_space(4.0);
                    ui.colored_label(egui::Color32::from_rgb(0xB0, 0x30, 0x20), error);
                }
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button("Save").clicked() {
                        let Some(value) =
                            parse_parameter_value(self.parameter_type, &self.parameter_value)
                        else {
                            self.parameter_error =
                                Some("the value does not fit the chosen type".to_owned());
                            return;
                        };
                        let result = match self.parameter_editing.clone() {
                            Some(id) => self.session.update_parameter(
                                &id,
                                &self.parameter_name,
                                self.parameter_type,
                                value,
                            ),
                            None => self
                                .session
                                .add_parameter(&self.parameter_name, self.parameter_type, value)
                                .map(|_| ()),
                        };
                        match result {
                            Ok(()) => self.reset_parameter_editor(),
                            Err(error) => self.parameter_error = Some(error.to_string()),
                        }
                    }
                    if ui.button("Cancel").clicked() {
                        self.reset_parameter_editor();
                    }
                });
            });
        self.parameters_open = open;
    }

    /// The "save as" prompt: the project's name, the folder that will be created, and whether to
    /// keep it in git.
    ///
    /// A project is a folder, so the name typed here becomes `parent/<name>/` holding every file
    /// and, when asked for, a freshly initialised repository.
    fn save_dialog_window(&mut self, ctx: &egui::Context) {
        if self.save_dialog.is_none() {
            return;
        }
        let mut open = true;
        let mut save = false;
        let mut cancel = false;

        let dialog = self.save_dialog.as_mut().expect("checked above");
        egui::Window::new("Save project as")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(480.0)
            .show(ctx, |ui| {
                ui.label(egui::RichText::new("In").small().weak());
                ui.label(egui::RichText::new(dialog.parent.display().to_string()).monospace());
                ui.add_space(6.0);
                ui.label(egui::RichText::new("Project name").small().weak());
                let response = ui
                    .add(egui::TextEdit::singleline(&mut dialog.name).desired_width(f32::INFINITY));
                let path = dialog.parent.join(dialog.name.trim());
                ui.label(
                    egui::RichText::new(format!("Creates {}", path.display()))
                        .weak()
                        .small()
                        .monospace(),
                );

                ui.add_space(8.0);
                if dialog.git_available {
                    ui.checkbox(
                        &mut dialog.initialise_git,
                        "Initialise a git repository in the new folder",
                    )
                    .on_hover_text(
                        "The project is a folder of JSON and SQL files; data/ is excluded by the \
                         project's own .gitignore",
                    );
                } else {
                    ui.label(
                        egui::RichText::new(
                            "git was not found, so a repository cannot be initialised now.",
                        )
                        .weak()
                        .small(),
                    );
                }

                if let Some(error) = &dialog.error {
                    ui.add_space(6.0);
                    ui.colored_label(egui::Color32::from_rgb(0xB0, 0x30, 0x20), error);
                }

                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    let enabled = !dialog.name.trim().is_empty();
                    if ui.add_enabled(enabled, egui::Button::new("Save")).clicked() {
                        save = true;
                    }
                    if ui.button("Cancel").clicked() {
                        cancel = true;
                    }
                });

                // Enter in the name field saves, as a name-only prompt should.
                if response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    save = true;
                }
            });

        if cancel {
            self.save_dialog = None;
            return;
        }
        if !save {
            if !open {
                self.save_dialog = None;
            }
            return;
        }

        let Some(dialog) = self.save_dialog.take() else {
            return;
        };
        let dir = match workspace_path(&dialog.parent, &dialog.name) {
            Ok(dir) => dir,
            Err(error) => {
                self.save_dialog = Some(SaveDialog {
                    error: Some(error.to_string()),
                    ..dialog
                });
                return;
            }
        };
        match self.session.save(&dir) {
            Ok(()) => {
                self.recent.remember(&dir);
                self.current_workbook = Some(dir.clone());
                self.attach_git(&dir);
                self.notice = Some(format!("Saved to {}.", dir.display()));
                if dialog.initialise_git && dialog.git_available && !self.git.is_repository() {
                    match self.git.init() {
                        Ok(()) => {
                            self.notice = Some(format!(
                                "Saved to {} and initialised a git repository.",
                                dir.display()
                            ));
                        }
                        Err(failure) => {
                            self.report_error(format!(
                                "Saved, but the repository could not be initialised: {failure}"
                            ));
                        }
                    }
                }
                if self.git.is_repository() && self.git.preferences.commit_on_save {
                    self.open_commit_dialog();
                }
            }
            Err(error) => {
                self.save_dialog = Some(SaveDialog {
                    error: Some(error.to_string()),
                    ..dialog
                });
            }
        }
    }

    /// The repository window: the branch, the changes a commit would take, the remote and the
    /// common actions. Everything that talks to the network runs on a worker thread.
    fn git_window(&mut self, ctx: &egui::Context) {
        if !self.git_open {
            return;
        }
        let mut open = self.git_open;
        let dirty = self.git.status().map(|status| status.changed.clone());
        let branch = self.git.status().map(|status| status.branch.clone());
        let upstream = self.git.status().and_then(|status| status.upstream.clone());
        let (ahead, behind) = self
            .git
            .status()
            .map(|status| (status.ahead, status.behind))
            .unwrap_or((0, 0));
        let remote = self.git.remote().map(str::to_owned);
        let busy = self.git.busy();
        let clean = dirty
            .as_ref()
            .map(|changed| changed.is_empty())
            .unwrap_or(true);
        let message = self.git.message().map(str::to_owned);
        let error = self.git.error().map(str::to_owned);

        egui::Window::new("Git")
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .default_width(520.0)
            .show(ctx, |ui| {
                if !self.git.is_repository() {
                    ui.label(
                        "This project is not a git repository. Initialise one to keep its \
                         history, and to push it to a remote.",
                    );
                    ui.add_space(6.0);
                    if ui.button("Initialise repository").clicked()
                        && let Err(failure) = self.git.init()
                    {
                        self.report_error(failure);
                    }
                    return;
                }

                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(format!("On {}", branch.as_deref().unwrap_or("?")))
                            .strong(),
                    );
                    if let Some(upstream) = &upstream {
                        let mut position = format!("tracks {upstream}");
                        if ahead > 0 {
                            position.push_str(&format!(", {ahead} ahead"));
                        }
                        if behind > 0 {
                            position.push_str(&format!(", {behind} behind"));
                        }
                        ui.label(egui::RichText::new(position).weak().small());
                    } else {
                        ui.label(egui::RichText::new("no upstream").weak().small());
                    }
                });

                match &dirty {
                    Some(changed) if !changed.is_empty() => {
                        ui.label(
                            egui::RichText::new(format!("{} change(s) to commit", changed.len()))
                                .small(),
                        );
                        egui::CollapsingHeader::new("Show changes")
                            .id_salt("git-changes")
                            .show(ui, |ui| {
                                for path in changed.iter().take(30) {
                                    ui.label(egui::RichText::new(path).small().monospace());
                                }
                                if changed.len() > 30 {
                                    ui.label(
                                        egui::RichText::new(format!(
                                            "… and {} more",
                                            changed.len() - 30
                                        ))
                                        .small()
                                        .weak(),
                                    );
                                }
                            });
                    }
                    _ => {
                        ui.label(egui::RichText::new("Nothing to commit.").weak().small());
                    }
                }

                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(busy.is_none(), egui::Button::new("Commit…"))
                        .clicked()
                    {
                        self.open_commit_dialog();
                    }
                    if ui
                        .add_enabled(busy.is_none(), egui::Button::new("Push…"))
                        .on_hover_text("Push a branch to origin")
                        .clicked()
                    {
                        self.open_push_dialog();
                    }
                    if ui
                        .add_enabled(busy.is_none() && clean, egui::Button::new("Pull"))
                        .on_hover_text(if clean {
                            "Fast-forward only, then reload the project. Diverged branches are left alone."
                        } else {
                            "Commit your changes first; a pull would overwrite them."
                        })
                        .clicked()
                        && let Err(failure) = self.git.begin_pull()
                    {
                        self.report_error(failure);
                    }
                    if ui
                        .add_enabled(busy.is_none(), egui::Button::new("Fetch"))
                        .clicked()
                        && let Err(failure) = self.git.begin_fetch()
                    {
                        self.report_error(failure);
                    }
                    if let Some(label) = busy {
                        ui.spinner();
                        ui.label(egui::RichText::new(format!("{label}…")).weak().small());
                    }
                });

                ui.separator();
                ui.label(egui::RichText::new("Remote").small().weak());
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.git_remote_input)
                            .hint_text("git@github.com:you/project.git")
                            .desired_width(360.0),
                    );
                    if ui.button("Set remote").clicked() {
                        let url = self.git_remote_input.clone();
                        match self.git.set_remote(&url) {
                            Ok(()) => {}
                            Err(failure) => self.report_error(failure),
                        }
                    }
                });
                if let Some(remote) = &remote {
                    ui.label(
                        egui::RichText::new(format!("origin → {remote}"))
                            .weak()
                            .small()
                            .monospace(),
                    );
                }

                ui.separator();
                let before = self.git.preferences.clone();
                ui.checkbox(
                    &mut self.git.preferences.commit_on_save,
                    "Ask to commit after saving",
                );
                ui.checkbox(
                    &mut self.git.preferences.push_after_commit,
                    "Ask to push after a commit",
                );
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("Fetch every").small());
                    egui::ComboBox::from_id_salt("git-fetch-interval")
                        .selected_text(Self::fetch_interval_label(
                            self.git.preferences.fetch_minutes,
                        ))
                        .show_ui(ui, |ui| {
                            for minutes in [0u32, 5, 10, 30] {
                                ui.selectable_value(
                                    &mut self.git.preferences.fetch_minutes,
                                    minutes,
                                    Self::fetch_interval_label(minutes),
                                );
                            }
                        });
                });
                if self.git.preferences != before {
                    self.persist_settings();
                }
                ui.label(
                    egui::RichText::new(
                        "Fetching and pushing are the only network requests, and only when you \
                         ask for them or set an interval.",
                    )
                    .weak()
                    .small(),
                );

                if let Some(message) = message {
                    ui.add_space(4.0);
                    ui.label(egui::RichText::new(message).small());
                }
                if let Some(error) = error {
                    ui.add_space(4.0);
                    ui.colored_label(egui::Color32::from_rgb(0xB0, 0x30, 0x20), error);
                }
            });
        self.git_open = open;
    }

    /// The commit prompt: a title and an optional description, as the issue asks.
    fn git_commit_window(&mut self, ctx: &egui::Context) {
        if !self.git_commit_open {
            return;
        }
        let mut open = self.git_commit_open;
        let mut commit = false;
        let mut cancel = false;
        egui::Window::new("Commit changes")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(460.0)
            .show(ctx, |ui| {
                ui.label(egui::RichText::new("Title").small().weak());
                ui.add(
                    egui::TextEdit::singleline(&mut self.git_commit_title)
                        .desired_width(f32::INFINITY),
                );
                ui.label(egui::RichText::new("Description").small().weak());
                ui.add(
                    egui::TextEdit::multiline(&mut self.git_commit_description)
                        .desired_rows(5)
                        .desired_width(f32::INFINITY),
                );
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    let enabled = !self.git_commit_title.trim().is_empty();
                    if ui
                        .add_enabled(enabled, egui::Button::new("Commit"))
                        .clicked()
                    {
                        commit = true;
                    }
                    if ui.button("Cancel").clicked() {
                        cancel = true;
                    }
                });
            });
        if cancel {
            open = false;
        }
        if commit {
            let title = self.git_commit_title.clone();
            let description = self.git_commit_description.clone();
            match self.git.begin_commit(&title, &description) {
                Ok(()) => open = false,
                Err(failure) => self.report_error(failure),
            }
        }
        self.git_commit_open = open;
    }

    /// The push prompt: which branch, to origin.
    fn git_push_window(&mut self, ctx: &egui::Context) {
        if !self.git_push_open {
            return;
        }
        let mut open = self.git_push_open;
        let mut push = false;
        let mut cancel = false;
        let branches = self.git.branches().unwrap_or_default();
        egui::Window::new("Push to origin")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(420.0)
            .show(ctx, |ui| {
                ui.label(egui::RichText::new("Branch").small().weak());
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.git_push_branch).desired_width(240.0),
                    );
                    if !branches.is_empty() {
                        egui::ComboBox::from_id_salt("git-push-branch")
                            .selected_text("Existing…")
                            .show_ui(ui, |ui| {
                                for branch in &branches {
                                    if ui
                                        .selectable_label(self.git_push_branch == *branch, branch)
                                        .clicked()
                                    {
                                        self.git_push_branch = branch.clone();
                                    }
                                }
                            });
                    }
                });
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ui.button("Push").clicked() {
                        push = true;
                    }
                    if ui.button("Cancel").clicked() {
                        cancel = true;
                    }
                });
            });
        if cancel {
            open = false;
        }
        if push {
            let branch = self.git_push_branch.clone();
            match self.git.begin_push(&branch) {
                Ok(()) => open = false,
                Err(failure) => self.report_error(failure),
            }
        }
        self.git_push_open = open;
    }

    /// Collects finished git commands and starts a due periodic fetch.
    fn poll_git(&mut self) {
        if let Some(result) = self.git.poll() {
            match result {
                Ok(GitOutcome::Committed(_)) => {
                    self.notice = self.git.message().map(str::to_owned);
                    if self.git.preferences.push_after_commit && self.git.remote().is_some() {
                        self.open_push_dialog();
                    }
                }
                Ok(GitOutcome::Pulled(_)) => {
                    self.notice = self.git.message().map(str::to_owned);
                    // The files on disk are newer than the workbook in memory; reopen them so the
                    // next save cannot overwrite the commits that just arrived.
                    self.reload_project();
                }
                Ok(_) => self.notice = self.git.message().map(str::to_owned),
                Err(message) => self.report_error(message),
            }
        }
        if self.git.fetch_due()
            && let Err(failure) = self.git.begin_fetch()
        {
            self.report_error(failure);
        }
    }

    /// The query library: each query is a document saved as its own `.sql` file in the project.
    ///
    /// Nothing here runs SQL. The text is stored with the workbook and reloaded with the project;
    /// running it against the engine is a separate feature.
    fn queries_window(&mut self, ctx: &egui::Context) {
        if !self.queries_open {
            return;
        }
        let mut open = self.queries_open;
        let queries = self.session.queries().to_vec();
        egui::Window::new("Queries")
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .default_width(560.0)
            .default_height(460.0)
            .show(ctx, |ui| {
                ui.label(
                    egui::RichText::new(
                        "Saved with the project, one .sql file per query. Queries are not run.",
                    )
                    .weak()
                    .small(),
                );
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ui.button("New query").clicked() {
                        let name = format!("Query {}", queries.len() + 1);
                        match self.session.add_query(&name, "") {
                            Ok(id) => {
                                self.query_selected = Some(id.clone());
                                self.query_name = name;
                                self.query_sql.clear();
                                self.query_error = None;
                            }
                            Err(error) => self.query_error = Some(error.to_string()),
                        }
                    }
                    if let Some(id) = self.query_selected.clone() {
                        if ui.button("Delete").clicked() {
                            match self.session.remove_query(&id) {
                                Ok(()) => {
                                    self.select_query(None);
                                    self.query_error = None;
                                }
                                Err(error) => self.query_error = Some(error.to_string()),
                            }
                        }
                        if ui.button("Save").clicked() {
                            let result = self
                                .session
                                .rename_query(&id, &self.query_name)
                                .and_then(|()| self.session.set_query_sql(&id, &self.query_sql));
                            match result {
                                Ok(()) => self.query_error = None,
                                Err(error) => self.query_error = Some(error.to_string()),
                            }
                        }
                    }
                });
                ui.separator();

                ui.horizontal_top(|ui| {
                    ui.vertical(|ui| {
                        ui.set_min_width(160.0);
                        if queries.is_empty() {
                            ui.label(egui::RichText::new("No queries yet.").weak().small());
                        }
                        for query in &queries {
                            let selected = self.query_selected.as_ref() == Some(&query.id);
                            if ui.selectable_label(selected, &query.name).clicked() {
                                self.select_query(Some(query));
                            }
                        }
                    });
                    ui.separator();
                    ui.vertical(|ui| {
                        if self.query_selected.is_none() {
                            ui.label(
                                egui::RichText::new("Select a query, or add one.")
                                    .weak()
                                    .small(),
                            );
                            return;
                        }
                        ui.label(egui::RichText::new("Name").small().weak());
                        ui.add(
                            egui::TextEdit::singleline(&mut self.query_name)
                                .desired_width(f32::INFINITY),
                        );
                        ui.label(egui::RichText::new("SQL").small().weak());
                        ui.add(
                            egui::TextEdit::multiline(&mut self.query_sql)
                                .code_editor()
                                .desired_rows(14)
                                .desired_width(f32::INFINITY),
                        );
                        if let Some(error) = &self.query_error {
                            ui.add_space(4.0);
                            ui.colored_label(egui::Color32::from_rgb(0xB0, 0x30, 0x20), error);
                        }
                    });
                });
            });
        self.queries_open = open;
    }

    /// Loads a query into the editor buffers, or clears them.
    fn select_query(&mut self, query: Option<&slickbi_spec::NamedQuery>) {
        match query {
            Some(query) => {
                self.query_selected = Some(query.id.clone());
                self.query_name = query.name.clone();
                self.query_sql = query.sql.clone();
            }
            None => {
                self.query_selected = None;
                self.query_name.clear();
                self.query_sql.clear();
            }
        }
    }

    fn open_parameters(&mut self) {
        self.parameters_open = true;
        self.reset_parameter_editor();
    }
    fn reset_parameter_editor(&mut self) {
        self.parameter_editing = None;
        self.parameter_name.clear();
        self.parameter_type = DataType::Number;
        self.parameter_value.clear();
        self.parameter_error = None;
    }

    /// The launch gallery: fifteen datasets from a household ledger to an airline.
    fn examples_window(&mut self, ctx: &egui::Context) {
        if !self.examples_open {
            return;
        }
        let mut open = true;
        let mut chosen = None;
        egui::Window::new("Examples")
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .default_width(720.0)
            .default_height(620.0)
            .show(ctx, |ui| {
                ui.label(
                    egui::RichText::new(
                        "Fifteen synthetic datasets, each with charts, a report and a planted story. \
                         The gallery loads the playable size; the full-size generator is in the repository.",
                    )
                    .weak(),
                );
                if let Some(dir) = slickbi_app::examples_cache_dir() {
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(format!("Generated data cache: {}", dir.display()))
                                .small()
                                .weak(),
                        );
                        if ui.small_button("Delete cached examples").clicked() {
                            std::fs::remove_dir_all(&dir).ok();
                        }
                    });
                }
                ui.add_space(8.0);
                egui::ScrollArea::vertical().show(ui, |ui| {
                    let mut tier = "";
                    for info in slickbi_examples::catalog() {
                        if info.tier != tier {
                            tier = info.tier;
                            ui.add_space(8.0);
                            ui.label(egui::RichText::new(tier.to_uppercase()).small().strong().weak());
                            ui.separator();
                        }
                        egui::Frame::group(ui.style())
                            .inner_margin(10.0)
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.vertical(|ui| {
                                        ui.label(egui::RichText::new(info.name).strong());
                                        ui.label(
                                            egui::RichText::new(format!(
                                                "{} · {} · {}",
                                                info.audience, info.playable, info.full
                                            ))
                                            .small()
                                            .weak(),
                                        );
                                        ui.label(egui::RichText::new(info.description).small());
                                    });
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if ui.button("Open").clicked() {
                                                chosen = Some(info.id);
                                            }
                                        },
                                    );
                                });
                            });
                        ui.add_space(4.0);
                    }
                });
            });
        self.examples_open = open;
        if let Some(id) = chosen {
            match self
                .session
                .load_example(id, slickbi_examples::Scale::Playable)
            {
                Ok(()) => {
                    self.current_workbook = None;
                    self.show_start = false;
                    self.start_error = None;
                    self.notice = Some(format!(
                        "Opened the {} example.",
                        slickbi_examples::info(id).name
                    ));
                    self.mode = Mode::Charts;
                    self.examples_open = false;
                }
                Err(error) => {
                    self.start_error = Some(format!("Could not open the example: {error}"))
                }
            }
        }
    }

    fn report_text_window(&mut self, ctx: &egui::Context) {
        let Some((index, mut buffer)) = self.report_edit.text_edit.clone() else {
            return;
        };
        let mut open = true;
        let mut save = false;
        egui::Window::new("Edit report text")
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .default_width(520.0)
            .show(ctx, |ui| {
                ui.label(
                    egui::RichText::new("Markdown is supported; use # for a section heading.")
                        .small()
                        .weak(),
                );
                ui.add(
                    egui::TextEdit::multiline(&mut buffer)
                        .desired_rows(10)
                        .desired_width(f32::INFINITY),
                );
                ui.horizontal(|ui| {
                    if ui.button("Save").clicked() {
                        save = true;
                    }
                    if ui.button("Cancel").clicked() {
                        self.report_edit.text_edit = None;
                    }
                });
            });
        if save {
            let report = self.session.active_report();
            self.session.set_text_element(report, index, &buffer);
            self.report_edit.text_edit = None;
            open = false;
        }
        if !open {
            self.report_edit.text_edit = None;
        }
    }

    fn known_issues_window(&mut self, ctx: &egui::Context) {
        if !self.known_issues_open {
            return;
        }
        let mut open = true;
        egui::Window::new("Known issues & diagnostics")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(500.0)
            .show(ctx, |ui| {
                ui.label(egui::RichText::new("Known issues in this alpha").strong());
                for issue in [
                    "No undo or redo yet (planned for 0.1.0).",
                    "No autosave; save a workbook before closing.",
                    "Database passwords are session-only and never stored.",
                    "Live database mode refuses calculations, type overrides, text-pattern filters, and date filters on SQLite; connect with Snapshot for those.",
                    "Relationships, joins and multi-table examples arrive in 0.2.0.",
                    "Export is CSV, Parquet or PNG; PDF and SVG are 0.0.4.",
                    "Examples are generated on demand from fixed seeds; full-size downloads are not in this build.",
                ] {
                    ui.label(format!("• {issue}"));
                }
                ui.add_space(8.0);
                ui.separator();
                ui.label(egui::RichText::new(self.diagnostics()).monospace().small());
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ui.button("Copy diagnostics").clicked() {
                        let text = self.diagnostics();
                        ui.ctx().copy_text(text);
                    }
                    if ui.button("Open log folder").clicked() {
                        self.open_log_folder();
                    }
                });
            });
        self.known_issues_open = open;
    }

    fn format_window(&mut self, ctx: &egui::Context) {
        let Some(field) = self.format_field.clone() else {
            return;
        };
        let temporal = matches!(
            self.session.field_type(&field),
            Some(DataType::Date | DataType::Timestamp)
        );
        let mut open = true;
        egui::Window::new("Field format")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(320.0)
            .show(ctx, |ui| {
                let name = self.field_name(&field).unwrap_or_else(|| field.to_string());
                ui.label(egui::RichText::new(name).strong());
                ui.add_space(6.0);
                if temporal {
                    ui.label(egui::RichText::new("Date pattern").small().weak());
                    ui.text_edit_singleline(&mut self.format_pattern);
                    ui.label(
                        egui::RichText::new("Tokens: %Y %m %d %H %M %S")
                            .small()
                            .weak(),
                    );
                } else {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("Decimals").small().weak());
                        ui.add(egui::DragValue::new(&mut self.format_decimals).range(0..=6));
                        ui.checkbox(&mut self.format_thousands, "Thousands");
                    });
                    ui.add_space(4.0);
                    ui.label(egui::RichText::new("Currency or prefix").small().weak());
                    ui.text_edit_singleline(&mut self.format_currency);
                }
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button("Apply").clicked() {
                        let format = if temporal {
                            slickbi_spec::FieldFormat::Date {
                                pattern: self.format_pattern.trim().to_owned(),
                            }
                        } else {
                            let currency = self.format_currency.trim();
                            slickbi_spec::FieldFormat::Number {
                                decimals: self.format_decimals,
                                thousands: self.format_thousands,
                                currency: (!currency.is_empty()).then(|| currency.to_owned()),
                            }
                        };
                        self.session.set_field_format(&field, Some(format));
                        self.format_field = None;
                    }
                    if ui.button("Clear").clicked() {
                        self.session.set_field_format(&field, None);
                        self.format_field = None;
                    }
                    if ui.button("Cancel").clicked() {
                        self.format_field = None;
                    }
                });
            });
        if !open {
            self.format_field = None;
        }
    }

    fn rename_window(&mut self, ctx: &egui::Context) {
        let Some(field) = self.rename_field.clone() else {
            return;
        };
        let mut open = true;
        egui::Window::new("Rename field")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(320.0)
            .show(ctx, |ui| {
                ui.label(egui::RichText::new("Name").small().weak());
                let response = ui.text_edit_singleline(&mut self.rename_text);
                if ui.input(|input| input.key_pressed(egui::Key::Enter)) && response.lost_focus() {
                    match self.session.rename_field(&field, &self.rename_text) {
                        Ok(()) => self.rename_field = None,
                        Err(error) => self.rename_error = Some(error.to_string()),
                    }
                }
                if let Some(error) = &self.rename_error {
                    ui.add_space(4.0);
                    ui.colored_label(egui::Color32::from_rgb(0xB0, 0x30, 0x20), error);
                }
                ui.label(
                    egui::RichText::new("Calculations that use the old name are updated.")
                        .small()
                        .weak(),
                );
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button("Rename").clicked() {
                        match self.session.rename_field(&field, &self.rename_text) {
                            Ok(()) => self.rename_field = None,
                            Err(error) => self.rename_error = Some(error.to_string()),
                        }
                    }
                    if ui.button("Cancel").clicked() {
                        self.rename_field = None;
                    }
                });
            });
        if !open {
            self.rename_field = None;
        }
    }

    fn folder_window(&mut self, ctx: &egui::Context) {
        let Some(field) = self.folder_field.clone() else {
            return;
        };
        let mut open = true;
        egui::Window::new("Field folder")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(320.0)
            .show(ctx, |ui| {
                ui.label(egui::RichText::new("Folder").small().weak());
                ui.text_edit_singleline(&mut self.folder_text);
                ui.label(
                    egui::RichText::new(
                        "Fields with the same folder are grouped in the data pane.",
                    )
                    .small()
                    .weak(),
                );
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button("Move").clicked() {
                        self.session
                            .set_field_folder(&field, Some(self.folder_text.as_str()));
                        self.folder_field = None;
                    }
                    if ui.button("Remove").clicked() {
                        self.session.set_field_folder(&field, None);
                        self.folder_field = None;
                    }
                    if ui.button("Cancel").clicked() {
                        self.folder_field = None;
                    }
                });
            });
        if !open {
            self.folder_field = None;
        }
    }

    fn description_window(&mut self, ctx: &egui::Context) {
        let Some(field) = self.description_field.clone() else {
            return;
        };
        let mut open = true;
        egui::Window::new("Field description")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(360.0)
            .show(ctx, |ui| {
                let name = self.field_name(&field).unwrap_or_else(|| field.to_string());
                ui.label(egui::RichText::new(name).strong());
                ui.add_space(4.0);
                ui.label(
                    egui::RichText::new("Shown as a tooltip and offered to external agents.")
                        .small()
                        .weak(),
                );
                ui.add(
                    egui::TextEdit::multiline(&mut self.description_text)
                        .desired_rows(3)
                        .desired_width(f32::INFINITY),
                );
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button("Save").clicked() {
                        self.session
                            .set_field_description(&field, Some(self.description_text.clone()));
                        self.description_field = None;
                    }
                    if ui.button("Clear").clicked() {
                        self.session.set_field_description(&field, None);
                        self.description_field = None;
                    }
                    if ui.button("Cancel").clicked() {
                        self.description_field = None;
                    }
                });
            });
        if !open {
            self.description_field = None;
        }
    }

    fn open_connect(&mut self) {
        self.connect_open = true;
        self.connect_error = None;
        self.connect_tables.clear();
    }

    fn close_connect(&mut self) {
        self.connect_open = false;
        self.connect_error = None;
        self.connect_password.clear();
        self.connect_tables.clear();
    }

    fn connect_credentials(&self) -> (String, String) {
        (
            self.connect_user.trim().to_owned(),
            self.connect_password.clone(),
        )
    }

    fn list_database_tables(&mut self) {
        let location = self.connect_location.trim().to_owned();
        let (user, password) = self.connect_credentials();
        match self.session.database_tables(
            self.connect_kind,
            &location,
            (!user.is_empty()).then_some(user.as_str()),
            (!password.is_empty()).then_some(password.as_str()),
        ) {
            Ok(tables) => {
                if self.connect_table.is_empty() && tables.len() == 1 {
                    self.connect_table = tables[0].clone();
                }
                self.connect_tables = tables;
                self.connect_error = None;
            }
            Err(error) => self.connect_error = Some(error.to_string()),
        }
    }

    fn connect_now(&mut self) {
        let location = self.connect_location.trim().to_owned();
        let table = self.connect_table.trim().to_owned();
        if location.is_empty() || table.is_empty() {
            self.connect_error = Some("A server or file and a table are required.".to_owned());
            return;
        }
        let (user, password) = self.connect_credentials();
        match self.session.connect_database_mode(
            self.connect_kind,
            &location,
            (!user.is_empty()).then_some(user.as_str()),
            (!password.is_empty()).then_some(password.as_str()),
            &table,
            self.connect_live,
        ) {
            Ok(()) => {
                self.show_start = false;
                self.current_workbook = None;
                self.notice = None;
                self.close_connect();
                self.mode = Mode::Data;
                self.data_selected = None;
                self.select_first_table();
            }
            Err(error) => {
                self.connect_error = Some(error.to_string());
                slickbi_app::append_log(&format!("database connection failed: {error}"));
            }
        }
    }

    /// Lets the user pick a sheet when a spreadsheet has more than one.
    fn sheet_window(&mut self, ctx: &egui::Context) {
        let Some(pick) = self.sheet_pick.take() else {
            return;
        };
        let mut open = true;
        let mut action: Option<Option<String>> = None;
        egui::Window::new("Choose a sheet")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(280.0)
            .show(ctx, |ui| {
                ui.label(
                    egui::RichText::new(format!(
                        "{} has {} sheets.",
                        pick.path
                            .file_name()
                            .map(|name| name.to_string_lossy().into_owned())
                            .unwrap_or_else(|| pick.path.display().to_string()),
                        pick.sheets.len()
                    ))
                    .small()
                    .weak(),
                );
                ui.add_space(6.0);
                for sheet in &pick.sheets {
                    if ui.button(sheet).clicked() {
                        action = Some(Some(sheet.clone()));
                    }
                }
                ui.add_space(4.0);
                if ui.button("Cancel").clicked() {
                    action = Some(None);
                }
            });

        match action {
            Some(Some(sheet)) => {
                match self
                    .session
                    .load_spreadsheet_sheet(&pick.path, pick.kind, Some(&sheet))
                {
                    Ok(()) => self.opened_source(),
                    Err(error) => self
                        .report_error(format!("Could not load {}: {error}", pick.path.display())),
                }
            }
            Some(None) => {}
            None if open => self.sheet_pick = Some(pick),
            None => {}
        }
    }

    fn connect_window(&mut self, ctx: &egui::Context) {
        if !self.connect_open {
            return;
        }
        let mut open = true;
        egui::Window::new("Connect to a database")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(420.0)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("Type").small().weak());
                    egui::ComboBox::from_id_salt("connect-kind")
                        .selected_text(self.connect_kind.label())
                        .show_ui(ui, |ui| {
                            for kind in [
                                DatabaseKind::Sqlite,
                                DatabaseKind::Postgres,
                                DatabaseKind::MySql,
                            ] {
                                ui.selectable_value(&mut self.connect_kind, kind, kind.label());
                            }
                        });
                });
                ui.add_space(4.0);

                if self.connect_kind == DatabaseKind::Sqlite {
                    ui.label(egui::RichText::new("Database file").small().weak());
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut self.connect_location)
                                .desired_width(f32::INFINITY),
                        );
                        if ui.button("Browse…").clicked()
                            && let Some(path) = rfd::FileDialog::new()
                                .add_filter("SQLite", &["db", "sqlite", "sqlite3"])
                                .pick_file()
                        {
                            self.connect_location = path.to_string_lossy().into_owned();
                        }
                    });
                } else {
                    ui.label(
                        egui::RichText::new("Server (host:port/database)")
                            .small()
                            .weak(),
                    );
                    ui.add(
                        egui::TextEdit::singleline(&mut self.connect_location)
                            .hint_text("127.0.0.1:5432/analytics")
                            .desired_width(f32::INFINITY),
                    );
                    ui.add_space(4.0);
                    ui.label(egui::RichText::new("User").small().weak());
                    ui.text_edit_singleline(&mut self.connect_user);
                    ui.add_space(4.0);
                    ui.label(egui::RichText::new("Password").small().weak());
                    ui.add(
                        egui::TextEdit::singleline(&mut self.connect_password)
                            .password(true)
                            .desired_width(f32::INFINITY),
                    );
                }

                ui.add_space(4.0);
                ui.label(egui::RichText::new("Table").small().weak());
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.connect_table).desired_width(180.0),
                    );
                    if ui.button("List tables").clicked() {
                        self.list_database_tables();
                    }
                    if !self.connect_tables.is_empty() {
                        egui::ComboBox::from_id_salt("connect-tables")
                            .selected_text("Pick…")
                            .show_ui(ui, |ui| {
                                for table in self.connect_tables.clone() {
                                    if ui
                                        .selectable_label(self.connect_table == table, &table)
                                        .clicked()
                                    {
                                        self.connect_table = table;
                                    }
                                }
                            });
                    }
                });

                if let Some(error) = &self.connect_error {
                    ui.add_space(4.0);
                    ui.colored_label(egui::Color32::from_rgb(0xB0, 0x30, 0x20), error);
                }
                ui.add_space(4.0);
                ui.checkbox(&mut self.connect_live, "Query the source live");
                ui.label(
                    egui::RichText::new(
                        "A calculation or a type override needs a snapshot (unchecked).",
                    )
                    .small()
                    .weak(),
                );
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button("Connect").clicked() {
                        self.connect_now();
                    }
                    if ui.button("Cancel").clicked() {
                        self.close_connect();
                    }
                });
            });
        if !open {
            self.close_connect();
        }
    }

    fn delete_window(&mut self, ctx: &egui::Context) {
        let Some((index, used)) = self.pending_delete.clone() else {
            return;
        };
        let mut open = true;
        egui::Window::new("Delete worksheet?")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.label(format!(
                    "This worksheet is used in {} report(s):",
                    used.len()
                ));
                for name in &used {
                    ui.label(egui::RichText::new(format!("• {name}")).strong());
                }
                ui.add_space(6.0);
                ui.label(
                    egui::RichText::new(
                        "Those report elements will show a placeholder until you point them \
                         at another worksheet.",
                    )
                    .weak()
                    .small(),
                );
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button("Delete anyway").clicked() {
                        self.session.remove_worksheet(index);
                        self.pending_delete = None;
                    }
                    if ui.button("Cancel").clicked() {
                        self.pending_delete = None;
                    }
                });
            });
        if !open {
            self.pending_delete = None;
        }
    }
}

impl eframe::App for SlickBiApp {
    fn clear_color(&self, visuals: &egui::Visuals) -> [f32; 4] {
        // eframe's default clear colour is a fixed dark grey. The area behind the chrome — where
        // the worksheet tab strip sits — is that clear colour, so in the light theme it stayed
        // dark. Follow the theme instead.
        visuals.window_fill.to_normalized_gamma_f32()
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.sync_appearance(ui.ctx());
        let dropped: Vec<PathBuf> = ui
            .input(|i| i.raw.dropped_files.clone())
            .into_iter()
            .map(|f| f.path().to_path_buf())
            .collect();
        for path in dropped {
            self.open_path(path);
        }

        self.poll_git();
        if self.report_fullscreen && self.mode == Mode::Reports {
            self.fullscreen_reports_ui(ui);
            return;
        }

        if self.show_start {
            self.start_screen(ui);
            self.save_dialog_window(ui.ctx());
            self.git_window(ui.ctx());
            self.git_commit_window(ui.ctx());
            self.git_push_window(ui.ctx());
            self.sheet_window(ui.ctx());
            self.examples_window(ui.ctx());
            self.settings_window(ui.ctx());
            self.known_issues_window(ui.ctx());
            return;
        }

        egui::Panel::top("top").show(ui, |ui| {
            self.top_bar(ui);
        });

        if self.session.worksheet_count() == 0 {
            egui::CentralPanel::default().show(ui, |ui| {
                ui.centered_and_justified(|ui| {
                    ui.vertical_centered(|ui| {
                        ui.add_space(40.0);
                        ui.label(egui::RichText::new("SlickBI").heading().strong());
                        ui.add_space(6.0);
                        ui.label("Drop a CSV, Parquet or JSON file anywhere to begin.");
                        ui.add_space(10.0);
                        ui.horizontal(|ui| {
                            ui.label("Path:");
                            ui.text_edit_singleline(&mut self.path_input);
                            if ui.button("Load").clicked() && !self.path_input.is_empty() {
                                self.open_path(PathBuf::from(self.path_input.trim().to_owned()));
                            }
                        });
                    });
                });
            });
        } else {
            match self.mode {
                Mode::Data => self.data_ui(ui),
                Mode::Charts => self.charts_ui(ui),
                Mode::Reports => self.reports_ui(ui),
            }
        }

        self.save_dialog_window(ui.ctx());
        self.git_window(ui.ctx());
        self.git_commit_window(ui.ctx());
        self.git_push_window(ui.ctx());
        self.calc_window(ui.ctx());
        self.filter_window(ui.ctx());
        self.delete_window(ui.ctx());
        self.format_window(ui.ctx());
        self.connect_window(ui.ctx());
        self.sheet_window(ui.ctx());
        self.rename_window(ui.ctx());
        self.folder_window(ui.ctx());
        self.queries_window(ui.ctx());
        self.parameters_window(ui.ctx());
        self.examples_window(ui.ctx());
        self.settings_window(ui.ctx());
        self.known_issues_window(ui.ctx());
        self.description_window(ui.ctx());
        self.report_text_window(ui.ctx());
    }
}

#[derive(Clone, Copy)]
struct ReportPaintOptions {
    dark: bool,
    editing: bool,
    fit_window: bool,
    zoom: f32,
}

/// What a report canvas interaction asked the app to do.
struct ReportActions {
    remove: Option<usize>,
    jump: Option<slickbi_spec::WorksheetId>,
}

/// Paints a report canvas without its document header.
///
/// The app calls this for the editable canvas; the image-parity test calls the same function
/// with `editing = false`, so the screenshot and the app cannot drift into two implementations.
fn paint_report_document(
    ui: &mut egui::Ui,
    session: &mut Session,
    report: &slickbi_spec::Report,
    report_index: usize,
    options: ReportPaintOptions,
    edit: &mut ReportEditState,
) -> ReportActions {
    /// Space reserved above an element's chart for its title, in points.
    const TITLE_BAND: f32 = 22.0;
    let dark = options.dark;
    let editing = options.editing;
    let fit_window = options.fit_window;

    let mut remove: Option<usize> = None;
    let mut jump: Option<slickbi_spec::WorksheetId> = None;

    let available = ui.available_size();
    let base_scale = if fit_window {
        (available.x / report.canvas.width as f32)
            .min(available.y / report.canvas.height as f32)
            .clamp(0.2, 1.4)
    } else {
        slickbi_app::report_display_scale(report.canvas.width, f64::from(available.x)) as f32
    };
    let scale = (base_scale * options.zoom.clamp(0.25, 4.0)).clamp(0.1, 5.6);
    let size = egui::vec2(
        report.canvas.width as f32 * scale,
        report.canvas.height as f32 * scale,
    );
    let (canvas_rect, canvas_response) = ui
        .horizontal(|ui| {
            let offset = ((ui.available_width() - size.x) * 0.5).max(0.0);
            ui.add_space(offset);
            ui.allocate_exact_size(size, egui::Sense::click_and_drag())
        })
        .inner;
    let painter = ui.painter_at(canvas_rect);
    if editing {
        if let Some(worksheet) = canvas_response.dnd_release_payload::<slickbi_spec::WorksheetId>()
        {
            if let Some(pointer) = canvas_response.interact_pointer_pos() {
                let local = egui::vec2(
                    (pointer.x - canvas_rect.min.x) / scale,
                    (pointer.y - canvas_rect.min.y) / scale,
                );
                let frame = slickbi_spec::Rect {
                    x: f64::from((local.x - 200.0).max(0.0)),
                    y: f64::from((local.y - 120.0).max(0.0)),
                    width: 400.0,
                    height: 240.0,
                };
                if let Some(index) = session.add_chart_to_report_at(report_index, &worksheet, frame)
                {
                    edit.selected = Some(index);
                }
            }
        } else if canvas_response.clicked() {
            edit.selected = None;
        }
    }

    let (background, ink, report_dark) = theme_colors(report.theme.as_deref(), dark);
    painter.rect_filled(canvas_rect, 8.0, background);
    let report_chart_theme = chart_theme(report_dark);

    for (index, element) in report.elements.iter().enumerate() {
        let frame = slickbi_app::scaled_frame(&element.frame, f64::from(scale));
        let rect = egui::Rect::from_min_size(
            egui::pos2(
                canvas_rect.min.x + frame.x as f32,
                canvas_rect.min.y + frame.y as f32,
            ),
            egui::vec2(frame.width as f32, frame.height as f32).max(egui::vec2(40.0, 30.0)),
        );

        let response = ui
            .interact(
                rect,
                egui::Id::unique(("report-element", element.id.as_str())),
                if editing {
                    egui::Sense::click_and_drag()
                } else {
                    egui::Sense::click()
                },
            )
            .on_hover_text(if editing {
                "Drag to move; use the handles to resize"
            } else {
                "Click a mark to filter the report; click the title to open the worksheet"
            });

        if editing {
            if response.clicked() {
                edit.selected = Some(index);
            }
            if response.double_clicked()
                && let slickbi_spec::ElementKind::Text { text } = &element.kind
            {
                edit.text_edit = Some((index, text.markdown.clone()));
            }
            if response.drag_started()
                && let Some(pointer) = response.interact_pointer_pos()
            {
                edit.selected = Some(index);
                edit.drag = Some(ElementDrag {
                    index,
                    origin: pointer,
                    frame: session
                        .element_frame(report_index, index)
                        .unwrap_or(element.frame),
                    handle: None,
                });
            }
            if let Some(drag) = edit.drag
                && drag.index == index
                && drag.handle.is_none()
                && response.dragged()
                && let Some(pointer) = response.interact_pointer_pos()
            {
                let candidate = slickbi_spec::Rect {
                    x: drag.frame.x + f64::from((pointer.x - drag.origin.x) / scale),
                    y: drag.frame.y + f64::from((pointer.y - drag.origin.y) / scale),
                    width: drag.frame.width,
                    height: drag.frame.height,
                };
                let snap = !ui.input(|input| input.modifiers.alt);
                let (frame, guides) = snap_report_frame(candidate, report, index, snap);
                session.set_element_frame(report_index, index, frame);
                edit.guides = guides;
            }
            if response.drag_stopped() {
                edit.drag = None;
                edit.guides.clear();
            }
        }

        match &element.kind {
            slickbi_spec::ElementKind::Chart { chart } => {
                // The element title: the override, else the worksheet name, unless hidden.
                let show_title = chart.overrides.show_title.unwrap_or(true);
                let mut chart_rect = rect;
                if show_title && rect.height() > TITLE_BAND * scale + 40.0 {
                    let title = chart.title.clone().or_else(|| {
                        session
                            .workbook()
                            .worksheets
                            .iter()
                            .find(|w| w.id == chart.worksheet)
                            .map(|w| w.name.clone())
                    });
                    if let Some(title) = title {
                        painter.text(
                            rect.min,
                            egui::Align2::LEFT_TOP,
                            &title,
                            egui::FontId::proportional(13.0 * scale),
                            ink,
                        );
                        chart_rect = egui::Rect::from_min_max(
                            rect.min + egui::vec2(0.0, TITLE_BAND * scale),
                            rect.max,
                        );
                    }
                }
                let padding = chart.overrides.padding.unwrap_or(0.0) as f32 * scale;
                if padding > 0.0 {
                    chart_rect = chart_rect.shrink(padding);
                }
                let chart_background = chart
                    .overrides
                    .background
                    .as_deref()
                    .and_then(|background| egui::Color32::from_hex(background).ok());
                let options = slickbi_scene::SceneOptions {
                    show_axes: chart.overrides.show_axes.unwrap_or(true),
                    show_legend: chart.overrides.show_legend.unwrap_or(true),
                };
                // Build at native point size, then draw at the report scale. Building at the
                // scaled size would change scene margins and text metrics relative to export.
                let scene_scale = scale.max(0.01);
                let scaled = (
                    (chart_rect.width() / scene_scale).max(1.0),
                    (chart_rect.height() / scene_scale).max(1.0),
                );
                let placeholder = |text: &str| {
                    painter.rect_filled(
                        chart_rect,
                        6.0,
                        if report_dark {
                            egui::Color32::from_rgba_unmultiplied(255, 255, 255, 18)
                        } else {
                            egui::Color32::from_rgba_unmultiplied(0, 0, 0, 12)
                        },
                    );
                    painter.text(
                        chart_rect.center(),
                        egui::Align2::CENTER_CENTER,
                        text,
                        egui::FontId::proportional(13.0),
                        report_chart_theme.placeholder,
                    );
                };
                match session.scene_for_element(report_index, index, scaled, options) {
                    Ok(Some(scene)) => {
                        draw_scene_in(
                            ui,
                            &scene,
                            chart_rect,
                            report_dark,
                            scene_scale,
                            chart_background,
                        );
                        if !editing
                            && response.clicked()
                            && let Some(pointer) = response.interact_pointer_pos()
                        {
                            if pointer.y < chart_rect.min.y {
                                jump = Some(chart.worksheet.clone());
                            } else {
                                let local_x = pointer.x - chart_rect.min.x;
                                let local_y = pointer.y - chart_rect.min.y;
                                match session.cross_filter_target(
                                    &chart.worksheet,
                                    &scene,
                                    local_x,
                                    local_y,
                                ) {
                                    Some((field, value, label)) => {
                                        session.set_cross_filter(
                                            report_index,
                                            element.id.clone(),
                                            field,
                                            value,
                                            label,
                                        );
                                    }
                                    None => session.clear_cross_filter(),
                                }
                            }
                        }
                    }
                    Ok(None) => placeholder("No shelves yet"),
                    Err(_) => placeholder("Worksheet missing"),
                }
                if chart.overrides.border == Some(true) {
                    painter.rect_stroke(
                        rect,
                        4.0,
                        egui::Stroke::new(
                            1.0,
                            if report_dark {
                                egui::Color32::from_rgba_unmultiplied(255, 255, 255, 45)
                            } else {
                                egui::Color32::from_rgba_unmultiplied(0, 0, 0, 40)
                            },
                        ),
                        egui::StrokeKind::Inside,
                    );
                }
            }
            slickbi_spec::ElementKind::Text { text } => {
                draw_text_block(&painter, rect, &text.markdown, ink, scale);
            }
        }

        if editing {
            let remove_rect = egui::Rect::from_min_size(
                rect.right_top() + egui::vec2(-24.0, 4.0),
                egui::vec2(20.0, 20.0),
            );
            if ui
                .put(remove_rect, egui::Button::new("×").small())
                .on_hover_text("Remove from report")
                .clicked()
            {
                remove = Some(index);
            }

            if edit.selected == Some(index) {
                painter.rect_stroke(
                    rect,
                    2.0,
                    egui::Stroke::new(1.5, egui::Color32::from_rgb(0x0B, 0x6E, 0x99)),
                    egui::StrokeKind::Inside,
                );
                let handles = [
                    (ResizeHandle::Left, rect.left_center()),
                    (ResizeHandle::Right, rect.right_center()),
                    (ResizeHandle::Top, rect.center_top()),
                    (ResizeHandle::Bottom, rect.center_bottom()),
                    (ResizeHandle::TopLeft, rect.left_top()),
                    (ResizeHandle::TopRight, rect.right_top()),
                    (ResizeHandle::BottomLeft, rect.left_bottom()),
                    (ResizeHandle::BottomRight, rect.right_bottom()),
                ];
                for (handle, center) in handles {
                    let handle_rect = egui::Rect::from_center_size(center, egui::vec2(8.0, 8.0));
                    painter.rect_filled(
                        handle_rect,
                        1.0,
                        egui::Color32::from_rgb(0x0B, 0x6E, 0x99),
                    );
                    let handle_response = ui.interact(
                        handle_rect,
                        egui::Id::unique(("report-handle", index, handle as u8)),
                        egui::Sense::drag(),
                    );
                    if handle_response.drag_started()
                        && let Some(pointer) = handle_response.interact_pointer_pos()
                    {
                        edit.selected = Some(index);
                        edit.drag = Some(ElementDrag {
                            index,
                            origin: pointer,
                            frame: session
                                .element_frame(report_index, index)
                                .unwrap_or(element.frame),
                            handle: Some(handle),
                        });
                    }
                    if let Some(drag) = edit.drag
                        && drag.index == index
                        && drag.handle == Some(handle)
                        && handle_response.dragged()
                        && let Some(pointer) = handle_response.interact_pointer_pos()
                    {
                        let dx = f64::from((pointer.x - drag.origin.x) / scale);
                        let dy = f64::from((pointer.y - drag.origin.y) / scale);
                        let candidate = resized_frame(drag.frame, handle, dx, dy);
                        let alt = ui.input(|input| input.modifiers.alt);
                        let candidate = if alt {
                            candidate
                        } else {
                            slickbi_spec::Rect {
                                width: (candidate.width / 8.0).round() * 8.0,
                                height: (candidate.height / 8.0).round() * 8.0,
                                ..candidate
                            }
                        };
                        session.set_element_frame(report_index, index, candidate);
                    }
                    if handle_response.drag_stopped() {
                        edit.drag = None;
                        edit.guides.clear();
                    }
                }
            }
        }
    }

    if editing && !edit.guides.is_empty() {
        for (vertical, position) in &edit.guides {
            let position = *position as f32 * scale;
            if *vertical {
                painter.line_segment(
                    [
                        egui::pos2(canvas_rect.min.x + position, canvas_rect.min.y),
                        egui::pos2(canvas_rect.min.x + position, canvas_rect.max.y),
                    ],
                    egui::Stroke::new(1.0, egui::Color32::from_rgb(0x0B, 0x6E, 0x99)),
                );
            } else {
                painter.line_segment(
                    [
                        egui::pos2(canvas_rect.min.x, canvas_rect.min.y + position),
                        egui::pos2(canvas_rect.max.x, canvas_rect.min.y + position),
                    ],
                    egui::Stroke::new(1.0, egui::Color32::from_rgb(0x0B, 0x6E, 0x99)),
                );
            }
        }
        edit.guides.clear();
    }

    ReportActions { remove, jump }
}

fn resized_frame(
    frame: slickbi_spec::Rect,
    handle: ResizeHandle,
    dx: f64,
    dy: f64,
) -> slickbi_spec::Rect {
    let mut x = frame.x;
    let mut y = frame.y;
    let mut width = frame.width;
    let mut height = frame.height;
    match handle {
        ResizeHandle::Left => {
            x += dx;
            width -= dx;
        }
        ResizeHandle::Right => width += dx,
        ResizeHandle::Top => {
            y += dy;
            height -= dy;
        }
        ResizeHandle::Bottom => height += dy,
        ResizeHandle::TopLeft => {
            x += dx;
            y += dy;
            width -= dx;
            height -= dy;
        }
        ResizeHandle::TopRight => {
            y += dy;
            width += dx;
            height -= dy;
        }
        ResizeHandle::BottomLeft => {
            x += dx;
            width -= dx;
            height += dy;
        }
        ResizeHandle::BottomRight => {
            width += dx;
            height += dy;
        }
    }
    slickbi_spec::Rect {
        x,
        y,
        width,
        height,
    }
}

fn install_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "inter".to_owned(),
        Arc::new(egui::FontData::from_static(include_bytes!(
            "../../render/fonts/Inter-Regular.ttf"
        ))),
    );
    if let Some(family) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
        family.insert(0, "inter".to_owned());
    }
    ctx.set_fonts(fonts);
}

/// Snaps a moving frame to the 8-pt grid, the canvas centre and other element edges/centres.
/// Returns the snapped frame and the guide lines to paint, in report points.
fn snap_report_frame(
    frame: slickbi_spec::Rect,
    report: &slickbi_spec::Report,
    moving: usize,
    enabled: bool,
) -> (slickbi_spec::Rect, Vec<(bool, f64)>) {
    if !enabled {
        return (frame, Vec::new());
    }
    let tolerance = 6.0;
    let grid = 8.0;
    let mut x = (frame.x / grid).round() * grid;
    let mut y = (frame.y / grid).round() * grid;
    let mut guides = Vec::new();

    let mut x_targets = vec![report.canvas.width / 2.0];
    let mut y_targets = vec![report.canvas.height / 2.0];
    for (index, element) in report.elements.iter().enumerate() {
        if index == moving {
            continue;
        }
        x_targets.extend([
            element.frame.x,
            element.frame.x + element.frame.width / 2.0,
            element.frame.x + element.frame.width,
        ]);
        y_targets.extend([
            element.frame.y,
            element.frame.y + element.frame.height / 2.0,
            element.frame.y + element.frame.height,
        ]);
    }

    let mut best_x: Option<(f64, f64)> = None;
    for target in x_targets {
        for edge in [x, x + frame.width / 2.0, x + frame.width] {
            let delta = target - edge;
            if delta.abs() <= tolerance && best_x.is_none_or(|(best, _)| delta.abs() < best.abs()) {
                best_x = Some((delta, target));
            }
        }
    }
    if let Some((delta, target)) = best_x {
        x += delta;
        guides.push((true, target));
    }
    let mut best_y: Option<(f64, f64)> = None;
    for target in y_targets {
        for edge in [y, y + frame.height / 2.0, y + frame.height] {
            let delta = target - edge;
            if delta.abs() <= tolerance && best_y.is_none_or(|(best, _)| delta.abs() < best.abs()) {
                best_y = Some((delta, target));
            }
        }
    }
    if let Some((delta, target)) = best_y {
        y += delta;
        guides.push((false, target));
    }
    (
        slickbi_spec::Rect {
            x,
            y,
            width: frame.width,
            height: frame.height,
        },
        guides,
    )
}

fn custom_page_size(page: PageSetup) -> (f64, f64) {
    let (width, height) = match page.size {
        PageSize::A4 => (595.0, 842.0),
        PageSize::Letter => (612.0, 792.0),
        PageSize::Legal => (612.0, 1008.0),
        PageSize::Custom { width, height } => (width, height),
    };
    if matches!(page.orientation, Orientation::Landscape) {
        (height, width)
    } else {
        (width, height)
    }
}

fn theme_preference(appearance: Appearance) -> egui::ThemePreference {
    match appearance {
        Appearance::System => egui::ThemePreference::System,
        Appearance::Light => egui::ThemePreference::Light,
        Appearance::Dark => egui::ThemePreference::Dark,
    }
}

fn resolve_dark(ctx: &egui::Context, appearance: Appearance) -> bool {
    match appearance {
        Appearance::System => matches!(ctx.system_theme(), Some(egui::Theme::Dark)),
        Appearance::Light => false,
        Appearance::Dark => true,
    }
}

fn install_style(ctx: &egui::Context, dark: bool) {
    let mut visuals = if dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    // Every surface gets a one-pixel outline: panels, windows, groups and controls. Without it,
    // adjacent panes and stacked widgets read as one undifferentiated area.
    let (border, border_strong) = if dark {
        (
            egui::Color32::from_rgb(0x35, 0x3C, 0x46),
            egui::Color32::from_rgb(0x4B, 0x55, 0x63),
        )
    } else {
        (
            egui::Color32::from_rgb(0xD4, 0xD9, 0xE0),
            egui::Color32::from_rgb(0xB6, 0xBE, 0xC9),
        )
    };
    if dark {
        visuals.panel_fill = egui::Color32::from_rgb(0x1A, 0x1E, 0x24);
        visuals.window_fill = egui::Color32::from_rgb(0x22, 0x27, 0x2E);
        visuals.extreme_bg_color = egui::Color32::from_rgb(0x0F, 0x12, 0x16);
        visuals.selection.bg_fill = egui::Color32::from_rgb(0x2A, 0x8A, 0xB8);
        visuals.hyperlink_color = egui::Color32::from_rgb(0x63, 0xB8, 0xE0);
    } else {
        visuals.panel_fill = egui::Color32::from_rgb(0xF5, 0xF6, 0xF8);
        visuals.window_fill = egui::Color32::WHITE;
        visuals.extreme_bg_color = egui::Color32::WHITE;
        visuals.selection.bg_fill = egui::Color32::from_rgb(0x0B, 0x6E, 0x99);
        visuals.hyperlink_color = egui::Color32::from_rgb(0x0B, 0x6E, 0x99);
    }

    // `noninteractive.bg_stroke` is what egui draws panel separators, group frames and window
    // outlines with; the widget strokes give every button, combo and field its own edge.
    visuals.window_stroke = egui::Stroke::new(1.0, border);
    visuals.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0, border);
    visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1.0, border);
    visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1.0, border_strong);
    visuals.widgets.active.bg_stroke = egui::Stroke::new(1.0, border_strong);
    visuals.widgets.open.bg_stroke = egui::Stroke::new(1.0, border);
    for widget in [
        &mut visuals.widgets.inactive,
        &mut visuals.widgets.hovered,
        &mut visuals.widgets.active,
        &mut visuals.widgets.open,
    ] {
        widget.corner_radius = egui::CornerRadius::same(6);
    }
    ctx.set_visuals(visuals);

    ctx.all_styles_mut(|style| {
        style.spacing.item_spacing = egui::vec2(8.0, 6.0);
        style.spacing.button_padding = egui::vec2(10.0, 5.0);
        style.spacing.interact_size.y = 24.0;
    });
}

/// Draws a one-pixel rule across the available width, in the given colour.
fn rule(ui: &mut egui::Ui, color: egui::Color32) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 1.0), egui::Sense::hover());
    ui.painter().rect_filled(rect, 0.0, color);
}

fn shelf_frame(ui: &egui::Ui) -> egui::Frame {
    egui::Frame::NONE
        .fill(ui.visuals().widgets.noninteractive.bg_fill)
        .corner_radius(8.0)
        .stroke(egui::Stroke::new(
            1.0,
            ui.visuals().widgets.noninteractive.bg_stroke.color,
        ))
        .inner_margin(egui::Margin::symmetric(10, 8))
}

fn shelf_id(shelf: Shelf) -> &'static str {
    match shelf {
        Shelf::X => "agg-x",
        Shelf::Y => "agg-y",
        Shelf::Color => "agg-color",
        Shelf::Size => "agg-size",
        Shelf::Text => "agg-text",
        Shelf::Detail => "agg-detail",
        Shelf::Tooltip => "agg-tooltip",
    }
}

fn agg_combo(ui: &mut egui::Ui, salt: &'static str, current: Agg, mut set: impl FnMut(Agg)) {
    const OPTIONS: [(Agg, &str); 8] = [
        (Agg::None, "None"),
        (Agg::Sum, "Sum"),
        (Agg::Average, "Avg"),
        (Agg::Median, "Median"),
        (Agg::Min, "Min"),
        (Agg::Max, "Max"),
        (Agg::Count, "Count"),
        (Agg::CountDistinct, "Distinct"),
    ];
    egui::ComboBox::from_id_salt(salt)
        .width(76.0)
        .selected_text(
            OPTIONS
                .iter()
                .find(|(agg, _)| *agg == current)
                .map(|(_, label)| *label)
                .unwrap_or("None"),
        )
        .show_ui(ui, |ui| {
            for (agg, label) in OPTIONS {
                if ui.selectable_label(agg == current, label).clicked() {
                    set(agg);
                }
            }
        });
}

fn theme_colors(theme: Option<&str>, app_dark: bool) -> (egui::Color32, egui::Color32, bool) {
    match theme {
        Some("slate") => (
            egui::Color32::from_rgb(0x15, 0x1A, 0x21),
            egui::Color32::from_rgb(0xE6, 0xEB, 0xF2),
            true,
        ),
        Some("warm") => (
            egui::Color32::from_rgb(0xFB, 0xF7, 0xF0),
            egui::Color32::from_rgb(0x2B, 0x26, 0x22),
            false,
        ),
        Some("light") => (
            egui::Color32::WHITE,
            egui::Color32::from_rgb(0x24, 0x2C, 0x36),
            false,
        ),
        _ if app_dark => (
            egui::Color32::from_rgb(0x15, 0x1A, 0x21),
            egui::Color32::from_rgb(0xE6, 0xEB, 0xF2),
            true,
        ),
        _ => (
            egui::Color32::WHITE,
            egui::Color32::from_rgb(0x24, 0x2C, 0x36),
            false,
        ),
    }
}

fn draw_text_block(
    painter: &egui::Painter,
    rect: egui::Rect,
    markdown: &str,
    ink: egui::Color32,
    text_scale: f32,
) {
    let painter = painter.with_clip_rect(rect);
    let mut y = rect.min.y;
    for line in markdown.lines() {
        let (text, size) = if let Some(rest) = line.strip_prefix("# ") {
            (rest, 20.0 * text_scale)
        } else if let Some(rest) = line.strip_prefix("## ") {
            (rest, 16.0 * text_scale)
        } else {
            (line, 13.0 * text_scale)
        };
        if !text.is_empty() {
            let galley = painter.layout(
                text.to_owned(),
                egui::FontId::proportional(size),
                ink,
                rect.width(),
            );
            let line_height = galley.size().y;
            painter.galley(egui::pos2(rect.min.x, y), galley, ink);
            y += line_height + 6.0 * text_scale;
        } else {
            y += size + 6.0 * text_scale;
        }
        if y > rect.max.y {
            break;
        }
    }
}

fn describe_filter(op: &FilterOp, values: &[Scalar]) -> String {
    let first = || values.first().map(scalar_text).unwrap_or_default();
    match op {
        FilterOp::Equal => format!("= {}", first()),
        FilterOp::NotEqual => format!("≠ {}", first()),
        FilterOp::Greater => format!("> {}", first()),
        FilterOp::GreaterOrEqual => format!("≥ {}", first()),
        FilterOp::Less => format!("< {}", first()),
        FilterOp::LessOrEqual => format!("≤ {}", first()),
        FilterOp::Contains => format!("contains {}", first()),
        FilterOp::StartsWith => format!("starts with {}", first()),
        FilterOp::EndsWith => format!("ends with {}", first()),
        FilterOp::IsNull => "is null".to_owned(),
        FilterOp::IsNotNull => "is not null".to_owned(),
        FilterOp::In => format!(
            "in ({})",
            values
                .iter()
                .map(scalar_text)
                .collect::<Vec<_>>()
                .join(", ")
        ),
        FilterOp::NotIn => format!(
            "not in ({})",
            values
                .iter()
                .map(scalar_text)
                .collect::<Vec<_>>()
                .join(", ")
        ),
        FilterOp::Between => format!(
            "between {} and {}",
            first(),
            values.get(1).map(scalar_text).unwrap_or_default()
        ),
    }
}

fn scalar_text(value: &Scalar) -> String {
    match value {
        Scalar::Boolean(v) => v.to_string(),
        Scalar::Integer(v) => v.to_string(),
        Scalar::Number(v) => v.to_string(),
        Scalar::Text(v) => v.clone(),
    }
}

const OP_OPTIONS: [(FilterOp, &str); 12] = [
    (FilterOp::Equal, "="),
    (FilterOp::NotEqual, "≠"),
    (FilterOp::Greater, ">"),
    (FilterOp::GreaterOrEqual, "≥"),
    (FilterOp::Less, "<"),
    (FilterOp::LessOrEqual, "≤"),
    (FilterOp::Contains, "contains"),
    (FilterOp::StartsWith, "starts with"),
    (FilterOp::EndsWith, "ends with"),
    (FilterOp::IsNull, "is null"),
    (FilterOp::IsNotNull, "is not null"),
    (FilterOp::Between, "between"),
];

fn op_label(op: FilterOp) -> &'static str {
    OP_OPTIONS
        .iter()
        .find(|(o, _)| *o == op)
        .map(|(_, label)| *label)
        .unwrap_or("=")
}

fn parse_value(text: &str) -> Vec<Scalar> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return vec![];
    }
    if let Ok(number) = trimmed.parse::<f64>() {
        return vec![Scalar::Number(number)];
    }
    if let Ok(integer) = trimmed.parse::<i64>() {
        return vec![Scalar::Integer(integer)];
    }
    vec![Scalar::Text(trimmed.to_owned())]
}

fn mark_label(mark: Mark) -> &'static str {
    match mark {
        Mark::Bar => "Bar",
        Mark::Line => "Line",
        Mark::Area => "Area",
        Mark::Point => "Point",
        Mark::Rect => "Heatmap",
        Mark::Arc => "Pie",
        Mark::Donut => "Donut",
        Mark::Text => "KPI",
        Mark::Table => "Table",
        Mark::Rule => "Rule",
    }
}

fn op_accepts_parameter(op: FilterOp) -> bool {
    matches!(
        op,
        FilterOp::Equal
            | FilterOp::NotEqual
            | FilterOp::Less
            | FilterOp::LessOrEqual
            | FilterOp::Greater
            | FilterOp::GreaterOrEqual
            | FilterOp::Contains
            | FilterOp::StartsWith
            | FilterOp::EndsWith
    )
}

fn data_type_label(data_type: DataType) -> &'static str {
    match data_type {
        DataType::Integer => "Integer",
        DataType::Number => "Number",
        DataType::Text => "Text",
        DataType::Boolean => "Boolean",
        DataType::Date => "Date",
        DataType::Timestamp => "Timestamp",
        DataType::Unknown => "Unknown",
    }
}

fn parameter_text(value: &Scalar) -> String {
    match value {
        Scalar::Boolean(value) => value.to_string(),
        Scalar::Integer(value) => value.to_string(),
        Scalar::Number(value) => value.to_string(),
        Scalar::Text(value) => value.clone(),
    }
}

fn parse_parameter_value(data_type: DataType, text: &str) -> Option<Scalar> {
    let text = text.trim();
    match data_type {
        DataType::Integer => text.parse::<i64>().ok().map(Scalar::Integer),
        DataType::Number => text.parse::<f64>().ok().map(Scalar::Number),
        DataType::Boolean => match text.to_ascii_lowercase().as_str() {
            "true" | "t" | "yes" | "1" => Some(Scalar::Boolean(true)),
            "false" | "f" | "no" | "0" => Some(Scalar::Boolean(false)),
            _ => None,
        },
        DataType::Text | DataType::Date | DataType::Timestamp | DataType::Unknown => {
            (!text.is_empty()).then(|| Scalar::Text(text.to_owned()))
        }
    }
}

fn expression_has_division(expression: &str) -> bool {
    let characters: Vec<char> = expression.chars().collect();
    let mut index = 0usize;
    let mut in_text = false;
    let mut in_field = false;
    while index < characters.len() {
        let character = characters[index];
        if in_text {
            if character == '\'' {
                if index + 1 < characters.len() && characters[index + 1] == '\'' {
                    index += 2;
                    continue;
                }
                in_text = false;
            }
            index += 1;
            continue;
        }
        if in_field {
            if character == ']' {
                if index + 1 < characters.len() && characters[index + 1] == ']' {
                    index += 2;
                    continue;
                }
                in_field = false;
            }
            index += 1;
            continue;
        }
        match character {
            '\'' => in_text = true,
            '[' => in_field = true,
            '/' => return true,
            _ => {}
        }
        index += 1;
    }
    false
}

#[derive(Clone, Copy)]
struct ChartTheme {
    background: egui::Color32,
    grid: egui::Color32,
    axis: egui::Color32,
    ink: egui::Color32,
    muted: egui::Color32,
    separator: egui::Color32,
    placeholder: egui::Color32,
}

fn chart_theme(dark: bool) -> ChartTheme {
    if dark {
        ChartTheme {
            background: egui::Color32::from_rgb(0x15, 0x1A, 0x21),
            grid: egui::Color32::from_rgb(0x25, 0x2D, 0x38),
            axis: egui::Color32::from_rgb(0x3A, 0x45, 0x53),
            ink: egui::Color32::from_rgb(0xE6, 0xEB, 0xF2),
            muted: egui::Color32::from_rgb(0xB5, 0xC0, 0xCD),
            separator: egui::Color32::from_rgb(0x2B, 0x34, 0x40),
            placeholder: egui::Color32::from_rgb(0x8B, 0x98, 0xA8),
        }
    } else {
        ChartTheme {
            background: egui::Color32::WHITE,
            grid: egui::Color32::from_rgb(0xED, 0xF0, 0xF4),
            axis: egui::Color32::from_rgb(0xB8, 0xC0, 0xC9),
            ink: egui::Color32::from_rgb(0x24, 0x2C, 0x36),
            muted: egui::Color32::from_rgb(0x3D, 0x47, 0x54),
            separator: egui::Color32::from_rgb(0xE2, 0xE6, 0xEB),
            placeholder: egui::Color32::from_gray(140),
        }
    }
}

fn draw_scene(
    ui: &mut egui::Ui,
    scene: &Scene,
    dark: bool,
    scene_scale: f32,
    background: Option<egui::Color32>,
) {
    let size = egui::vec2(scene.width, scene.height);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::hover());
    draw_scene_in(ui, scene, rect, dark, scene_scale, background);

    if let Some(pointer) = response.hover_pos() {
        let local = pointer - rect.min;
        if let Some(mark) = scene.tooltips.iter().find(|mark| {
            let dx = mark.x - local.x;
            let dy = mark.y - local.y;
            dx * dx + dy * dy <= mark.radius * mark.radius
        }) {
            response.on_hover_text(mark.text.as_str());
        }
    }
}

fn draw_scene_in(
    ui: &mut egui::Ui,
    scene: &Scene,
    rect: egui::Rect,
    dark: bool,
    scene_scale: f32,
    background: Option<egui::Color32>,
) {
    let theme = chart_theme(dark);
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 0.0, background.unwrap_or(theme.background));

    let plot = egui::Rect::from_min_size(
        rect.min + egui::vec2(scene.plot.x * scene_scale, scene.plot.y * scene_scale),
        egui::vec2(
            scene.plot.width * scene_scale,
            scene.plot.height * scene_scale,
        ),
    );
    let has_axes = !scene.x_axis.ticks.is_empty() || !scene.y_axis.ticks.is_empty();
    if has_axes {
        for tick in &scene.y_axis.ticks {
            let y = rect.min.y + tick.position * scene_scale;
            painter.line_segment(
                [egui::pos2(plot.min.x, y), egui::pos2(plot.max.x, y)],
                egui::Stroke::new(scene_scale, theme.grid),
            );
        }
        painter.rect_stroke(
            plot,
            0.0,
            egui::Stroke::new(scene_scale, theme.axis),
            egui::StrokeKind::Inside,
        );
    }

    for series in &scene.series {
        let color = scene_color(series.color, dark);
        match &series.kind {
            SeriesKind::Bars(bars) => {
                for bar in bars {
                    paint_bar(&painter, rect.min, bar, color, scene_scale);
                }
            }
            SeriesKind::Heat(cells) => {
                for cell in cells {
                    painter.rect_filled(
                        egui::Rect::from_min_size(
                            rect.min + egui::vec2(cell.x * scene_scale, cell.y * scene_scale),
                            egui::vec2(
                                (cell.width * scene_scale).max(0.0),
                                (cell.height * scene_scale).max(0.0),
                            ),
                        ),
                        0.0,
                        scene_color(cell.color, dark),
                    );
                }
            }
            SeriesKind::Line(points) => paint_line(&painter, rect.min, points, color, scene_scale),
            SeriesKind::Area(points) => {
                paint_area(&painter, rect.min, plot, points, color, scene_scale);
                paint_line(&painter, rect.min, points, color, scene_scale);
            }
            SeriesKind::Points(points) => {
                for point in points {
                    let center =
                        rect.min + egui::vec2(point.x * scene_scale, point.y * scene_scale);
                    painter.circle_filled(center, point.radius * scene_scale, color);
                }
            }
            SeriesKind::Arc(slice) => paint_arc(&painter, rect.min, slice, color, scene_scale),
            SeriesKind::Text(text) => {
                painter.text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    text,
                    egui::FontId::proportional(30.0 * scene_scale),
                    theme.ink,
                );
            }
        }
    }

    if let Some(table) = &scene.table {
        let top = rect.min.y + table.y * scene_scale;
        for (index, header) in table.headers.iter().enumerate() {
            let x = rect.min.x
                + table.x * scene_scale
                + table.column_width * scene_scale * index as f32
                + 4.0 * scene_scale;
            painter.text(
                egui::pos2(x, top),
                egui::Align2::LEFT_TOP,
                header,
                egui::FontId::proportional(11.0 * scene_scale),
                theme.ink,
            );
        }
        let separator = top + table.header_height * scene_scale;
        painter.line_segment(
            [
                egui::pos2(rect.min.x + table.x * scene_scale, separator),
                egui::pos2(
                    rect.min.x + (table.x + table.width) * scene_scale,
                    separator,
                ),
            ],
            egui::Stroke::new(scene_scale, theme.separator),
        );
        let mut row_top = separator + (table.row_height * scene_scale - 10.0 * scene_scale) / 2.0;
        for row in &table.rows {
            for (index, cell) in row.iter().enumerate() {
                let x = rect.min.x
                    + table.x * scene_scale
                    + table.column_width * scene_scale * index as f32
                    + 4.0 * scene_scale;
                painter.text(
                    egui::pos2(x, row_top),
                    egui::Align2::LEFT_TOP,
                    cell,
                    egui::FontId::proportional(10.0 * scene_scale),
                    theme.muted,
                );
            }
            row_top += table.row_height * scene_scale;
        }
    }

    for label in &scene.labels {
        painter.text(
            egui::pos2(
                rect.min.x + label.x * scene_scale,
                rect.min.y + label.y * scene_scale,
            ),
            egui::Align2::CENTER_BOTTOM,
            &label.text,
            egui::FontId::proportional(10.0 * scene_scale),
            theme.ink,
        );
    }

    let font = egui::FontId::proportional(11.0 * scene_scale);
    let label_colour = theme.muted;
    if !scene.legend.is_empty() {
        let mut x = rect.min.x + scene.plot.x * scene_scale;
        let center_y = rect.min.y + (scene.plot.y - LEGEND_HEIGHT / 2.0) * scene_scale;
        for entry in &scene.legend {
            let color = scene_color(entry.color, dark);
            let swatch = egui::Rect::from_center_size(
                egui::pos2(x + 5.0 * scene_scale, center_y),
                egui::vec2(10.0 * scene_scale, 10.0 * scene_scale),
            );
            painter.rect_filled(swatch, 2.0, color);
            let text_rect = painter.text(
                egui::pos2(x + 16.0 * scene_scale, center_y),
                egui::Align2::LEFT_CENTER,
                &entry.label,
                font.clone(),
                label_colour,
            );
            x = text_rect.right() + 16.0 * scene_scale;
        }
    }
    if let Some(title) = &scene.y_title {
        let legend = if scene.legend.is_empty() {
            0.0
        } else {
            LEGEND_HEIGHT
        };
        painter.text(
            egui::pos2(
                rect.min.x + scene.plot.x * scene_scale,
                rect.min.y + (scene.plot.y - legend - TITLE_SPACE / 2.0) * scene_scale,
            ),
            egui::Align2::LEFT_CENTER,
            title,
            font.clone(),
            label_colour,
        );
    }
    if let Some(title) = &scene.x_title {
        painter.text(
            egui::pos2(
                rect.min.x + (scene.plot.x + scene.plot.width / 2.0) * scene_scale,
                rect.min.y + (scene.plot.y + scene.plot.height + 20.0) * scene_scale,
            ),
            egui::Align2::CENTER_TOP,
            title,
            font.clone(),
            label_colour,
        );
    }
    if has_axes {
        for tick in &scene.y_axis.ticks {
            painter.text(
                egui::pos2(
                    plot.min.x - 6.0 * scene_scale,
                    rect.min.y + tick.position * scene_scale,
                ),
                egui::Align2::RIGHT_CENTER,
                &tick.text,
                font.clone(),
                label_colour,
            );
        }
        for tick in &scene.x_axis.ticks {
            painter.text(
                egui::pos2(
                    rect.min.x + tick.position * scene_scale,
                    plot.max.y + 6.0 * scene_scale,
                ),
                egui::Align2::CENTER_TOP,
                &tick.text,
                font.clone(),
                label_colour,
            );
        }
    }
}

/// Lifts categorical and heatmap colours slightly on a dark panel so they keep contrast.
fn scene_color(color: [f32; 4], dark: bool) -> egui::Color32 {
    let color = to_color(color);
    if !dark {
        return color;
    }
    let lift = |channel: u8| channel.saturating_add((255 - channel) / 4);
    egui::Color32::from_rgba_unmultiplied(
        lift(color.r()),
        lift(color.g()),
        lift(color.b()),
        color.a(),
    )
}

fn paint_bar(
    painter: &egui::Painter,
    origin: egui::Pos2,
    bar: &Bar,
    color: egui::Color32,
    scale: f32,
) {
    let rect = egui::Rect::from_min_size(
        origin + egui::vec2(bar.x * scale, bar.y * scale),
        egui::vec2(bar.width * scale, bar.height * scale),
    );
    painter.rect_filled(rect, 2.0 * scale, color);
}

fn paint_line(
    painter: &egui::Painter,
    origin: egui::Pos2,
    points: &[slickbi_scene::Point],
    color: egui::Color32,
    scale: f32,
) {
    let line: Vec<egui::Pos2> = points
        .iter()
        .map(|p| origin + egui::vec2(p.x * scale, p.y * scale))
        .collect();
    painter.add(egui::Shape::line(
        line,
        egui::Stroke::new(1.5 * scale, color),
    ));
}

fn paint_area(
    painter: &egui::Painter,
    origin: egui::Pos2,
    plot: egui::Rect,
    points: &[slickbi_scene::Point],
    color: egui::Color32,
    scale: f32,
) {
    if points.len() < 2 {
        return;
    }
    let mut polygon: Vec<egui::Pos2> = points
        .iter()
        .map(|p| origin + egui::vec2(p.x * scale, p.y * scale))
        .collect();
    polygon.push(egui::pos2(
        origin.x + points.last().expect("len >= 2").x * scale,
        plot.max.y,
    ));
    polygon.push(egui::pos2(origin.x + points[0].x * scale, plot.max.y));
    let fill = egui::Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 40);
    painter.add(egui::Shape::convex_polygon(
        polygon,
        fill,
        egui::Stroke::NONE,
    ));
}

/// Fills a pie wedge as a triangle fan, which handles slices wider than a half turn.
fn paint_arc(
    painter: &egui::Painter,
    origin: egui::Pos2,
    slice: &slickbi_scene::ArcSlice,
    color: egui::Color32,
    scale: f32,
) {
    let sweep = slice.end - slice.start;
    let steps = ((sweep.abs() / std::f32::consts::TAU) * 90.0)
        .ceil()
        .max(2.0) as usize;
    let point = |angle: f32, radius: f32| {
        origin
            + egui::vec2(
                (slice.center.x + radius * angle.sin()) * scale,
                (slice.center.y - radius * angle.cos()) * scale,
            )
    };

    if slice.inner_radius <= 0.0 {
        let center = origin + egui::vec2(slice.center.x * scale, slice.center.y * scale);
        let mut mesh = egui::Mesh::default();
        mesh.colored_vertex(center, color);
        for step in 0..=steps {
            let angle = slice.start + sweep * (step as f32 / steps as f32);
            mesh.colored_vertex(point(angle, slice.radius * scale), color);
        }
        for step in 0..steps {
            mesh.add_triangle(0, (step + 1) as u32, (step + 2) as u32);
        }
        painter.add(egui::Shape::mesh(mesh));
        return;
    }

    // A donut: alternate outer and inner vertices, then two triangles per segment.
    let mut mesh = egui::Mesh::default();
    for step in 0..=steps {
        let angle = slice.start + sweep * (step as f32 / steps as f32);
        mesh.colored_vertex(point(angle, slice.radius), color);
        mesh.colored_vertex(point(angle, slice.inner_radius * scale), color);
    }
    for step in 0..steps {
        let outer = (step * 2) as u32;
        let inner = outer + 1;
        mesh.add_triangle(outer, outer + 2, inner + 3);
        mesh.add_triangle(outer, inner + 3, inner);
    }
    painter.add(egui::Shape::mesh(mesh));
}

fn to_color(color: [f32; 4]) -> egui::Color32 {
    egui::Color32::from_rgba_unmultiplied(
        (color[0] * 255.0) as u8,
        (color[1] * 255.0) as u8,
        (color[2] * 255.0) as u8,
        (color[3] * 255.0) as u8,
    )
}

#[cfg(test)]
mod tests {
    use super::{
        Appearance, ReportEditState, ReportMode, ReportPaintOptions, ResizeHandle, chart_theme,
        expression_has_division, install_fonts, install_style, paint_report_document,
        resized_frame, resolve_dark, scene_color, theme_colors,
    };
    use eframe::egui;
    use egui_kittest::{Harness, kittest::Queryable};
    use image::RgbaImage;
    use slickbi_examples::{ExampleId, Scale};

    #[test]
    fn resize_handles_change_the_expected_edges() {
        let frame = slickbi_spec::Rect {
            x: 100.0,
            y: 100.0,
            width: 200.0,
            height: 100.0,
        };
        let right = resized_frame(frame, ResizeHandle::Right, 40.0, 0.0);
        assert_eq!((right.x, right.width), (100.0, 240.0));
        let left = resized_frame(frame, ResizeHandle::Left, -20.0, 0.0);
        assert_eq!((left.x, left.width), (80.0, 220.0));
        let top_left = resized_frame(frame, ResizeHandle::TopLeft, -10.0, -15.0);
        assert_eq!(
            (top_left.x, top_left.y, top_left.width, top_left.height),
            (90.0, 85.0, 210.0, 115.0)
        );
    }

    #[test]
    fn the_data_workspace_previews_a_table() {
        use egui_kittest::kittest::Queryable;

        let mut harness = Harness::builder()
            .with_size(egui::vec2(1100.0, 700.0))
            .with_context_setup(install_fonts)
            .with_accessibility_check(false)
            .wgpu()
            .build_eframe(|cc| crate::SlickBiApp::new(cc));
        {
            let app = harness.state_mut();
            app.session.load_sample().expect("sample");
            app.show_start = false;
            app.mode = crate::Mode::Data;
            app.data_selected = None;
        }
        harness.ctx.set_theme(egui::ThemePreference::Light);
        install_style(&harness.ctx, false);
        harness.run();

        // The source list, the columns panel and a real cell from the preview are on screen.
        harness.get_by_label("SOURCES");
        harness.get_by_label("Sample sales");
        harness.get_by_label("COLUMNS");
        assert!(
            harness.get_all_by_label("North").next().is_some(),
            "a preview cell from the table is on screen"
        );
        // The pane renders in the dark theme too, without a missing glyph.
        harness.ctx.set_theme(egui::ThemePreference::Dark);
        install_style(&harness.ctx, true);
        harness.state_mut().dark = true;
        harness.run();
    }

    #[test]
    fn the_charts_header_follows_the_theme() {
        // The tab strip and mark row sit above the panels, on the window background. Before the
        // header was painted on the panel colour, that background was eframe's fixed dark grey and
        // the strip was unreadable in the light theme.
        for dark in [false, true] {
            let mut harness = Harness::builder()
                .with_size(egui::vec2(900.0, 400.0))
                .with_context_setup(install_fonts)
                .with_accessibility_check(false)
                .wgpu()
                .build_eframe(|cc| crate::SlickBiApp::new(cc));
            {
                let app = harness.state_mut();
                app.session.load_sample().expect("sample");
                app.show_start = false;
                app.appearance = if dark {
                    Appearance::Dark
                } else {
                    Appearance::Light
                };
                app.dark = dark;
                app.mode = crate::Mode::Charts;
            }
            harness.ctx.set_theme(if dark {
                egui::ThemePreference::Dark
            } else {
                egui::ThemePreference::Light
            });
            install_style(&harness.ctx, dark);
            harness.run();

            let image = harness.render().expect("the window renders");
            let expected = if dark {
                egui::Color32::from_rgb(0x1A, 0x1E, 0x24)
            } else {
                egui::Color32::from_rgb(0xF5, 0xF6, 0xF8)
            };
            // A point in the header band, to the right of the tabs and mark buttons.
            let pixel = image.get_pixel(860, 95);
            let close = |a: u8, b: u8| i32::from(a).abs_diff(i32::from(b)) <= 3;
            assert!(
                close(pixel[0], expected.r())
                    && close(pixel[1], expected.g())
                    && close(pixel[2], expected.b()),
                "header pixel {:?} is not the panel colour {:?} (dark={dark})",
                [pixel[0], pixel[1], pixel[2]],
                [expected.r(), expected.g(), expected.b()]
            );
        }
    }

    #[test]
    fn the_window_background_follows_the_theme() {
        use eframe::App as _;
        let mut harness = Harness::builder()
            .with_size(egui::vec2(600.0, 300.0))
            .build_eframe(|cc| crate::SlickBiApp::new(cc));

        let light = harness.state().clear_color(&egui::Visuals::light());
        let dark = harness.state().clear_color(&egui::Visuals::dark());
        let luminance = |rgb: [f32; 4]| 0.2126 * rgb[0] + 0.7152 * rgb[1] + 0.0722 * rgb[2];
        assert!(
            luminance(light) > 0.8,
            "the light window background is dark: {light:?}"
        );
        assert!(
            luminance(dark) < 0.3,
            "the dark window background is light: {dark:?}"
        );
        harness.run();
    }

    #[test]
    fn every_surface_gets_a_one_pixel_border_in_both_themes() {
        let ctx = egui::Context::default();
        for dark in [false, true] {
            ctx.set_theme(if dark {
                egui::ThemePreference::Dark
            } else {
                egui::ThemePreference::Light
            });
            install_style(&ctx, dark);
            let visuals = ctx.global_style().visuals.clone();

            let strokes = [
                ("window", visuals.window_stroke),
                ("noninteractive", visuals.widgets.noninteractive.bg_stroke),
                ("inactive", visuals.widgets.inactive.bg_stroke),
                ("hovered", visuals.widgets.hovered.bg_stroke),
                ("active", visuals.widgets.active.bg_stroke),
                ("open", visuals.widgets.open.bg_stroke),
            ];
            for (name, stroke) in strokes {
                assert_eq!(stroke.width, 1.0, "{name} border width (dark={dark})");
                assert_ne!(stroke.color.a(), 0, "{name} border is transparent");
            }

            // The border must be visible against the panel it sits on, not the same colour.
            let panel = visuals.panel_fill;
            let border = visuals.widgets.noninteractive.bg_stroke.color;
            let difference = (i32::from(panel.r()) - i32::from(border.r())).abs()
                + (i32::from(panel.g()) - i32::from(border.g())).abs()
                + (i32::from(panel.b()) - i32::from(border.b())).abs();
            assert!(
                difference > 20,
                "border is invisible on the panel (dark={dark})"
            );
        }
    }

    fn remove_button_count(editing: bool) -> usize {
        let mut session = slickbi_app::Session::new();
        session
            .load_example(ExampleId::Ds03, Scale::Test)
            .expect("example loads");
        let report = session
            .active_report_doc()
            .cloned()
            .expect("the example has a report");
        let width = report.canvas.width as f32;
        let height = report.canvas.height as f32;
        let mut state = ReportEditState::default();
        let mut harness = Harness::builder()
            .with_size(egui::vec2(width, height))
            .with_context_setup(|ctx| {
                install_fonts(ctx);
                install_style(ctx, false);
            })
            .build_ui(move |ui| {
                let _ = paint_report_document(
                    ui,
                    &mut session,
                    &report,
                    0,
                    ReportPaintOptions {
                        dark: false,
                        editing,
                        fit_window: false,
                        zoom: 1.0,
                    },
                    &mut state,
                );
            });
        harness.run();
        harness.query_all_by_label("×").count()
    }

    #[test]
    fn present_mode_hides_report_editor_buttons() {
        assert_eq!(remove_button_count(false), 0);
        assert!(remove_button_count(true) > 0);
    }

    #[test]
    fn reports_default_to_present_mode() {
        assert_eq!(ReportMode::default(), ReportMode::Present);
    }

    #[test]
    fn division_is_detected_outside_text_and_field_names() {
        assert!(expression_has_division("[amount] / [units]"));
        assert!(expression_has_division("SUM([amount]) / COUNT([units])"));
        assert!(!expression_has_division("[amount] - [units]"));
        assert!(!expression_has_division("'a/b'"), "text is not division");
        assert!(
            !expression_has_division("[a/b]"),
            "a field name is not division"
        );
        assert!(
            expression_has_division("[a]]b] / 2"),
            "escaped brackets survive"
        );
    }

    #[test]
    fn appearance_resolves_light_dark_and_system() {
        let ctx = egui::Context::default();
        assert!(!resolve_dark(&ctx, Appearance::Light));
        assert!(resolve_dark(&ctx, Appearance::Dark));
        // A headless context has no OS signal, so System falls back to light.
        assert!(!resolve_dark(&ctx, Appearance::System));
    }

    #[test]
    fn dark_reports_and_charts_use_dark_surfaces() {
        let light = chart_theme(false);
        let dark = chart_theme(true);
        assert_ne!(light.background, dark.background);
        assert_ne!(light.ink, dark.ink);

        let (background, ink, is_dark) = theme_colors(None, true);
        assert!(is_dark);
        assert_eq!(background, dark.background);
        assert_eq!(ink, dark.ink);

        let (background, _, is_dark) = theme_colors(Some("light"), true);
        assert!(!is_dark);
        assert_eq!(background, egui::Color32::WHITE);

        let (_, _, is_dark) = theme_colors(Some("slate"), false);
        assert!(is_dark, "an explicit slate report stays dark");
    }

    #[test]
    fn dark_mode_lifts_series_colours_for_contrast() {
        let light = scene_color([0.0, 0.447, 0.698, 1.0], false);
        let dark = scene_color([0.0, 0.447, 0.698, 1.0], true);
        assert!(dark.r() >= light.r());
        assert!(dark.g() >= light.g());
        assert!(dark.b() >= light.b());
    }

    /// A channel difference below this is renderer anti-aliasing, not a layout change.
    const MVP18_CHANNEL_TOLERANCE: i16 = 64;
    /// The documented share of pixels that may differ between the two rasterisers.
    const MVP18_MAX_DIFFERING: f64 = 0.05;

    fn image_diff(left: &RgbaImage, right: &RgbaImage, label: &str) -> f64 {
        assert_eq!(left.dimensions(), right.dimensions(), "{label} image size");
        let mut differing = 0_u64;
        let mut worst = 0_i16;
        let mut worst_at = (0, 0);
        for (x, y, a) in left.enumerate_pixels() {
            let b = right.get_pixel(x, y);
            let delta = (0..3)
                .map(|channel| (i16::from(a[channel]) - i16::from(b[channel])).abs())
                .max()
                .unwrap_or(0);
            if delta > MVP18_CHANNEL_TOLERANCE {
                differing += 1;
            }
            if delta > worst {
                worst = delta;
                worst_at = (x, y);
            }
        }
        let total = u64::from(left.width()) * u64::from(left.height());
        let fraction = differing as f64 / total as f64;
        let dir = std::path::Path::new("target/image-diff");
        std::fs::create_dir_all(dir).ok();
        left.save(dir.join(format!("{label}-app.png"))).ok();
        right.save(dir.join(format!("{label}-export.png"))).ok();
        let mut diff = RgbaImage::new(left.width(), left.height());
        for (x, y, a) in left.enumerate_pixels() {
            let b = right.get_pixel(x, y);
            let delta = (0..3)
                .map(|channel| (i16::from(a[channel]) - i16::from(b[channel])).abs())
                .max()
                .unwrap_or(0) as u8;
            diff.put_pixel(x, y, image::Rgba([delta, delta, delta, 255]));
        }
        diff.save(dir.join(format!("{label}-diff.png"))).ok();
        eprintln!(
            "{label}: differing={differing}/{total} ({:.3}%), worst={worst} at {worst_at:?}; images in target/image-diff",
            fraction * 100.0
        );
        fraction
    }

    fn check_mvp18(render_width: u32) {
        let mut session = slickbi_app::Session::new();
        session
            .load_example(ExampleId::Ds03, Scale::Test)
            .expect("example loads");
        let report = session
            .active_report_doc()
            .cloned()
            .expect("the example has a report");
        let report_name = report.name.clone();
        let canvas_width = report.canvas.width as u32;
        let canvas_height = report.canvas.height as u32;
        let render_scale = f64::from(render_width) / f64::from(canvas_width);
        let render_height = (f64::from(canvas_height) * render_scale).round() as u32;
        let path = std::env::temp_dir().join(format!("slickbi-mvp18-{}", std::process::id()));
        session.save(&path).expect("report workbook saves");

        let export_path =
            std::env::temp_dir().join(format!("slickbi-mvp18-export-{}.png", std::process::id()));
        slickbi_cli::render_report(&path, &report_name, &export_path, render_scale as f32)
            .expect("CLI renders the report");
        let export = image::open(&export_path)
            .expect("export PNG opens")
            .to_rgba8();

        // eframe's root UI has an 8 pt margin around the app content. Render a slightly larger
        // harness and crop that margin so the comparison starts at the canvas origin.
        const ROOT_MARGIN: u32 = 8;
        let size = egui::vec2(
            render_width as f32 + ROOT_MARGIN as f32 * 2.0,
            render_height as f32 + ROOT_MARGIN as f32 * 2.0,
        );
        let mut harness = Harness::builder()
            .with_size(size)
            .with_context_setup(|ctx| {
                install_fonts(ctx);
                install_style(ctx, false);
                ctx.all_styles_mut(|style| {
                    style.spacing.window_margin = egui::Margin::ZERO;
                    style.spacing.menu_margin = egui::Margin::ZERO;
                });
            })
            .wgpu()
            .build_ui(move |ui| {
                let _ = paint_report_document(
                    ui,
                    &mut session,
                    &report,
                    0,
                    ReportPaintOptions {
                        dark: false,
                        editing: false,
                        fit_window: false,
                        zoom: 1.0,
                    },
                    &mut ReportEditState::default(),
                );
            });
        harness.run();
        let rendered = harness.render().expect("the app canvas renders");
        let app = image::imageops::crop_imm(
            &rendered,
            ROOT_MARGIN,
            ROOT_MARGIN,
            render_width,
            render_height,
        )
        .to_image();
        let fraction = image_diff(&app, &export, &format!("mvp18-{render_width}"));
        assert!(
            fraction <= MVP18_MAX_DIFFERING,
            "app and export report images at {render_width} px differ on {:.3}% of pixels (limit {:.1}%)",
            fraction * 100.0,
            MVP18_MAX_DIFFERING * 100.0
        );

        std::fs::remove_dir_all(&path).ok();
        std::fs::remove_file(&export_path).ok();
    }

    #[test]
    fn mvp18_app_and_export_report_images_match() {
        for width in [1400, 900] {
            check_mvp18(width);
        }
    }

    #[test]
    fn mvp18_diff_detects_a_deliberate_change() {
        let left = RgbaImage::from_pixel(100, 100, image::Rgba([255, 255, 255, 255]));
        let mut right = left.clone();
        for y in 0..100 {
            for x in 0..30 {
                right.put_pixel(x, y, image::Rgba([255, 0, 0, 255]));
            }
        }
        let fraction = image_diff(&left, &right, "mvp18-negative");
        assert!(
            fraction > MVP18_MAX_DIFFERING,
            "a 30% colour change must exceed the tolerance"
        );
    }
}
