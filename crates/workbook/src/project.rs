//! The project directory: one file per entity, plus the data it needs.
//!
//! A project is a directory rather than an archive so that a workbook is reviewable in git:
//!
//! ```text
//! project.json                       meta, connections, parameters, theme, and the file list
//! models/<name>.json                 one semantic model per file
//! worksheets/<name>.json             one chart per file
//! reports/<name>.json                one report per file
//! queries/<Query Name>.sql           one query per file, exactly the text the author typed
//! data/<table>.parquet               extracts, ignored by the project's .gitignore
//! ```
//!
//! `project.json` carries the order the parts are shown in and, for queries, the name and id
//! that a `.sql` file cannot hold. The parts are otherwise plain documents: editing one chart
//! changes one small file, so `git log` is that chart's history.
//!
//! Extracts are the one thing a project keeps out of git: they are binary and may hold personal
//! data, so every project is created with a `.gitignore` that excludes `data/`. Sharing data is
//! an explicit action (see [`Project::export_scz`]).

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use slickbi_spec::{Workbook, WorkbookId, WorkbookMeta};

use crate::{Scz, WorkbookError};

/// The manifest that names a project and lists the files it is assembled from.
pub const PROJECT_FILE: &str = "project.json";

/// The value of the manifest's `kind`, so a directory is never mistaken for a project.
pub const PROJECT_KIND: &str = "slickbi-project";

/// The file written into every project so extracted data cannot be committed by accident.
pub const PROJECT_GITIGNORE: &str =
    "# SlickBI: extracts are local; share them with File > Export encrypted project.\n/data/\n";

const MODELS_DIR: &str = "models";
const WORKSHEETS_DIR: &str = "worksheets";
const REPORTS_DIR: &str = "reports";
const QUERIES_DIR: &str = "queries";
const DATA_DIR: &str = "data";

/// A loaded or about-to-be-saved project directory.
#[derive(Debug, Clone, PartialEq)]
pub struct Project {
    workbook: Workbook,
    extracts: BTreeMap<String, Vec<u8>>,
}

impl Project {
    /// Wraps a workbook with no extracted data.
    pub fn new(workbook: Workbook) -> Self {
        Project {
            workbook,
            extracts: BTreeMap::new(),
        }
    }

    /// Wraps a single-file workbook as a project.
    pub fn from_scz(scz: Scz) -> Self {
        let (workbook, extracts) = scz.into_parts();
        Project { workbook, extracts }
    }

    /// Adds a Parquet extract for the named table.
    pub fn with_extract(mut self, table: impl Into<String>, parquet: Vec<u8>) -> Self {
        self.extracts.insert(table.into(), parquet);
        self
    }

    /// The workbook document.
    pub fn workbook(&self) -> &Workbook {
        &self.workbook
    }

    /// The document, consuming the project.
    pub fn into_workbook(self) -> Workbook {
        self.workbook
    }

    /// The Parquet bytes for a table, if the project holds them.
    pub fn extract(&self, table: &str) -> Option<&[u8]> {
        self.extracts.get(table).map(Vec::as_slice)
    }

    /// Every extract, as table name and bytes.
    pub fn extracts(&self) -> impl Iterator<Item = (&str, &[u8])> {
        self.extracts
            .iter()
            .map(|(name, bytes)| (name.as_str(), bytes.as_slice()))
    }

    /// Writes the workbook to a project directory, creating it if it does not exist.
    ///
    /// The directory is left holding exactly this workbook: parts that are no longer part of it
    /// (a renamed worksheet, a deleted report) are removed, so git sees the rename rather than a
    /// stale file. Files the project does not own are never touched.
    ///
    /// # Errors
    ///
    /// Returns [`WorkbookError`] if the directory cannot be written or the workbook is invalid.
    pub fn save(&self, dir: &Path) -> Result<(), WorkbookError> {
        self.workbook.validate()?;
        std::fs::create_dir_all(dir)?;

        let previous = read_manifest_if_present(dir)?;

        let mut manifest = ProjectManifest {
            format_version: self.workbook.format_version,
            kind: PROJECT_KIND.to_owned(),
            id: self.workbook.id.clone(),
            meta: self.workbook.meta.clone(),
            connections: self.workbook.connections.clone(),
            parameters: self.workbook.parameters.clone(),
            theme: self.workbook.theme.clone(),
            models: Vec::new(),
            worksheets: Vec::new(),
            reports: Vec::new(),
            queries: Vec::new(),
        };

        // Each category gets its own directory, so its names are claimed independently: a model
        // and a worksheet may both be called "Sales" and each gets `sales.json`.
        let mut models = PartNames::default();
        for model in &self.workbook.models {
            let file = part_path(MODELS_DIR, &models.claim(&slug(&model.name)), "json");
            write_json(dir, &file, model)?;
            manifest.models.push(file);
        }
        let mut worksheets = PartNames::default();
        for worksheet in &self.workbook.worksheets {
            let file = part_path(
                WORKSHEETS_DIR,
                &worksheets.claim(&slug(&worksheet.name)),
                "json",
            );
            write_json(dir, &file, worksheet)?;
            manifest.worksheets.push(file);
        }
        let mut reports = PartNames::default();
        for report in &self.workbook.reports {
            let file = part_path(REPORTS_DIR, &reports.claim(&slug(&report.name)), "json");
            write_json(dir, &file, report)?;
            manifest.reports.push(file);
        }
        let mut queries = PartNames::default();
        for query in &self.workbook.queries {
            let stem = queries.claim(&query_stem(&query.name));
            let file = part_path(QUERIES_DIR, &stem, "sql");
            write_text(dir, &file, &query.sql)?;
            manifest.queries.push(QueryRef {
                id: query.id.clone(),
                name: query.name.clone(),
                file,
            });
        }

        self.write_extracts(dir)?;
        write_if_absent(&dir.join(".gitignore"), PROJECT_GITIGNORE)?;

        // The manifest is written last: until it is replaced, the directory still describes the
        // previous save.
        write_json(dir, PROJECT_FILE, &manifest)?;
        remove_stale_parts(dir, previous.as_ref(), &manifest)?;

        Ok(())
    }

    /// Reads a project directory.
    ///
    /// # Errors
    ///
    /// Returns [`WorkbookError::NotAProject`] if the directory has no `project.json`, and
    /// [`WorkbookError`] for an unreadable part, an escaped path or an invalid document.
    pub fn open(dir: &Path) -> Result<Project, WorkbookError> {
        let manifest = read_manifest(dir)?;
        let mut document = serde_json::Map::new();
        document.insert("format_version".into(), manifest.format_version.into());
        document.insert("id".into(), json_value(&manifest.id, PROJECT_FILE)?);
        document.insert("meta".into(), json_value(&manifest.meta, PROJECT_FILE)?);
        insert_list(&mut document, "connections", &manifest.connections)?;
        insert_list(&mut document, "parameters", &manifest.parameters)?;
        if let Some(theme) = &manifest.theme {
            document.insert("theme".into(), json_value(theme, PROJECT_FILE)?);
        }

        let mut models = Vec::new();
        for file in &manifest.models {
            models.push(read_part(dir, file)?);
        }
        document.insert("models".into(), models.into());

        let mut worksheets = Vec::new();
        for file in &manifest.worksheets {
            worksheets.push(read_part(dir, file)?);
        }
        document.insert("worksheets".into(), worksheets.into());

        let mut reports = Vec::new();
        for file in &manifest.reports {
            reports.push(read_part(dir, file)?);
        }
        document.insert("reports".into(), reports.into());

        let mut queries = Vec::new();
        for query in &manifest.queries {
            let sql = std::fs::read_to_string(resolve(dir, &query.file)?)?;
            let value = serde_json::json!({
                "id": query.id,
                "name": query.name,
                "sql": sql,
            });
            queries.push(value);
        }
        if !queries.is_empty() {
            document.insert("queries".into(), queries.into());
        }

        // The parts are assembled into one document and read through the same path as a `.scz`,
        // so version migration and every invariant apply identically to both containers.
        let json = serde_json::Value::Object(document).to_string();
        let workbook = Workbook::from_json_str(&json)?;
        workbook.validate()?;

        let mut extracts = BTreeMap::new();
        for table in workbook.models.iter().flat_map(|model| &model.tables) {
            let path = dir.join(DATA_DIR).join(extract_file_name(&table.name));
            if path.is_file() {
                extracts.insert(table.name.clone(), std::fs::read(path)?);
            }
        }

        Ok(Project { workbook, extracts })
    }

    /// Writes a single-file `.scz` holding the document and no data.
    ///
    /// This is the bug-report export: it opens anywhere SlickBI runs and carries no extracts.
    ///
    /// # Errors
    ///
    /// Returns [`WorkbookError`] if the file cannot be written.
    pub fn export_scz(&self, path: &Path) -> Result<(), WorkbookError> {
        Scz::new(self.workbook.clone()).save(path)
    }

    fn write_extracts(&self, dir: &Path) -> Result<(), WorkbookError> {
        let data = dir.join(DATA_DIR);
        std::fs::create_dir_all(&data)?;

        for (table, bytes) in &self.extracts {
            std::fs::write(data.join(extract_file_name(table)), bytes)?;
        }

        // A table that left the model leaves a stale extract behind; remove only files this
        // project would have written.
        let expected: HashSet<String> = self
            .extracts
            .keys()
            .map(|table| extract_file_name(table))
            .collect();
        for entry in std::fs::read_dir(&data)? {
            let entry = entry?;
            let path = entry.path();
            let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
                continue;
            };
            if path.extension().and_then(|ext| ext.to_str()) == Some("parquet")
                && !expected.contains(name)
            {
                std::fs::remove_file(path)?;
            }
        }
        Ok(())
    }
}

/// Opens a project directory, or a single-file `.scz` workbook, by looking at the path.
///
/// # Errors
///
/// Returns [`WorkbookError`] for the same reasons as [`Project::open`] or [`Scz::open`].
pub fn open_any(path: &Path) -> Result<Project, WorkbookError> {
    if path.is_dir() {
        Project::open(path)
    } else {
        Scz::open(path).map(Project::from_scz)
    }
}

/// The manifest stored at the root of a project directory.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ProjectManifest {
    format_version: u32,
    kind: String,
    id: WorkbookId,
    meta: WorkbookMeta,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    connections: Vec<slickbi_spec::Connection>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    parameters: Vec<slickbi_spec::Parameter>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    theme: Option<slickbi_spec::Theme>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    models: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    worksheets: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    reports: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    queries: Vec<QueryRef>,
}

/// A `.sql` file and the identity the file alone cannot carry.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct QueryRef {
    id: slickbi_spec::QueryId,
    name: String,
    file: String,
}

/// Hands out unique file names within one part directory, keeping the first spelling of a name.
#[derive(Default)]
struct PartNames {
    used: HashSet<String>,
}

impl PartNames {
    /// Returns `stem`, or `stem-2`, `stem-3`, … when a previous part in the same directory claimed
    /// it. Filesystems compare names without regard to case on macOS and Windows, so the check does
    /// too.
    fn claim(&mut self, stem: &str) -> String {
        let mut candidate = stem.to_owned();
        let mut suffix = 2;
        while !self.used.insert(candidate.to_ascii_lowercase()) {
            candidate = format!("{stem}-{suffix}");
            suffix += 1;
        }
        candidate
    }
}

/// Turns a display name into a file name: lowercase ASCII words joined by single dashes.
///
/// Only the file name is derived; the name inside the document is never changed, so a rename is
/// a file rename and git can follow it.
fn slug(name: &str) -> String {
    let mut out = String::new();
    let mut pending_dash = false;
    for character in name.chars() {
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
    out.truncate(60);
    let out = out.trim_matches('-').to_owned();
    if out.is_empty() {
        "item".to_owned()
    } else {
        out
    }
}

fn part_path(directory: &str, stem: &str, extension: &str) -> String {
    format!("{directory}/{stem}.{extension}")
}

/// The extract file for a table: the table's own name, with only characters a file name refuses
/// replaced, so the file is recognisable and still matches the table on load.
fn extract_file_name(table: &str) -> String {
    let stem: String = table
        .chars()
        .map(|character| {
            if character.is_control()
                || matches!(
                    character,
                    '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|'
                )
            {
                '-'
            } else {
                character
            }
        })
        .collect();
    format!("{stem}.parquet")
}

/// A query keeps its author's name, so the file is named after it with only the characters a
/// filesystem refuses replaced.
fn query_stem(name: &str) -> String {
    let mut stem: String = name
        .chars()
        .map(|character| {
            if character.is_control()
                || matches!(
                    character,
                    '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|'
                )
            {
                '-'
            } else {
                character
            }
        })
        .collect();
    stem = stem.trim().trim_matches('.').to_owned();
    if stem.is_empty() {
        stem = "query".to_owned();
    }
    stem
}

fn read_manifest(dir: &Path) -> Result<ProjectManifest, WorkbookError> {
    let path = dir.join(PROJECT_FILE);
    let text = std::fs::read_to_string(&path).map_err(|source| {
        if source.kind() == std::io::ErrorKind::NotFound {
            WorkbookError::NotAProject(dir.to_path_buf())
        } else {
            WorkbookError::Io(source)
        }
    })?;
    let manifest: ProjectManifest =
        serde_json::from_str(&text).map_err(|source| WorkbookError::InvalidPart {
            path: path.display().to_string(),
            source,
        })?;
    if manifest.kind != PROJECT_KIND {
        return Err(WorkbookError::NotAProject(dir.to_path_buf()));
    }
    Ok(manifest)
}

fn read_manifest_if_present(dir: &Path) -> Result<Option<ProjectManifest>, WorkbookError> {
    match read_manifest(dir) {
        Ok(manifest) => Ok(Some(manifest)),
        Err(WorkbookError::NotAProject(_)) => Ok(None),
        Err(error) => Err(error),
    }
}

/// Resolves a manifest path inside the project, refusing anything that would escape it.
fn resolve(dir: &Path, file: &str) -> Result<PathBuf, WorkbookError> {
    let path = Path::new(file);
    let escapes = path.is_absolute()
        || path
            .components()
            .any(|component| matches!(component, std::path::Component::ParentDir));
    if escapes {
        return Err(WorkbookError::InvalidPartPath(file.to_owned()));
    }
    Ok(dir.join(path))
}

fn read_part(dir: &Path, file: &str) -> Result<serde_json::Value, WorkbookError> {
    let path = resolve(dir, file)?;
    let text = std::fs::read_to_string(&path)?;
    serde_json::from_str(&text).map_err(|source| WorkbookError::InvalidPart {
        path: file.to_owned(),
        source,
    })
}

fn json_value<T: Serialize>(value: &T, file: &str) -> Result<serde_json::Value, WorkbookError> {
    serde_json::to_value(value).map_err(|source| WorkbookError::InvalidPart {
        path: file.to_owned(),
        source,
    })
}

fn insert_list<T: Serialize>(
    document: &mut serde_json::Map<String, serde_json::Value>,
    key: &str,
    values: &[T],
) -> Result<(), WorkbookError> {
    if values.is_empty() {
        return Ok(());
    }
    document.insert(key.to_owned(), json_value(&values, PROJECT_FILE)?);
    Ok(())
}

fn write_json<T: Serialize>(dir: &Path, file: &str, value: &T) -> Result<(), WorkbookError> {
    let text =
        serde_json::to_string_pretty(value).map_err(|source| WorkbookError::InvalidPart {
            path: file.to_owned(),
            source,
        })?;
    write_text(dir, file, &format!("{text}\n"))
}

fn write_text(dir: &Path, file: &str, text: &str) -> Result<(), WorkbookError> {
    let path = resolve(dir, file)?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, text)?;
    Ok(())
}

fn write_if_absent(path: &Path, text: &str) -> Result<(), WorkbookError> {
    if !path.exists() {
        std::fs::write(path, text)?;
    }
    Ok(())
}

/// Removes parts the previous save wrote that this one does not.
fn remove_stale_parts(
    dir: &Path,
    previous: Option<&ProjectManifest>,
    current: &ProjectManifest,
) -> Result<(), WorkbookError> {
    let Some(previous) = previous else {
        return Ok(());
    };

    let current_parts: HashSet<&str> = current
        .models
        .iter()
        .chain(&current.worksheets)
        .chain(&current.reports)
        .chain(current.queries.iter().map(|query| &query.file))
        .map(String::as_str)
        .collect();

    for file in previous
        .models
        .iter()
        .chain(&previous.worksheets)
        .chain(&previous.reports)
        .chain(previous.queries.iter().map(|query| &query.file))
    {
        if !current_parts.contains(file.as_str()) {
            let path = resolve(dir, file)?;
            if path.is_file() {
                std::fs::remove_file(path)?;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use slickbi_spec::{
        Agg, Canvas, Channel, ChartElement, Column, DataModel, DataType, Element, ElementId,
        ElementKind, Encoding, FORMAT_VERSION, Field, FieldSource, Mark, Overrides, Report,
        ReportId, ReportTarget, Role, Table, Theme, Worksheet, WorksheetId,
    };

    /// Builds a workbook with one model, two worksheets, one report and one query.
    fn sample_workbook() -> Workbook {
        let model = DataModel {
            id: "model-sales".into(),
            name: "Sales".into(),
            tables: vec![Table {
                id: "sales".into(),
                name: "sales".into(),
                columns: vec![
                    Column {
                        id: "region".into(),
                        name: "region".into(),
                        data_type: DataType::Text,
                        nullable: false,
                    },
                    Column {
                        id: "amount".into(),
                        name: "amount".into(),
                        data_type: DataType::Number,
                        nullable: false,
                    },
                ],
            }],
            fields: vec![
                Field {
                    id: "f-region".into(),
                    name: "Region".into(),
                    table: "sales".into(),
                    source: FieldSource::Column {
                        column: "region".into(),
                    },
                    role: Role::Dimension,
                    data_type: DataType::Text,
                    format: None,
                    hidden: false,
                    folder: None,
                    description: None,
                },
                Field {
                    id: "f-amount".into(),
                    name: "Amount".into(),
                    table: "sales".into(),
                    source: FieldSource::Column {
                        column: "amount".into(),
                    },
                    role: Role::Measure,
                    data_type: DataType::Number,
                    format: None,
                    hidden: false,
                    folder: None,
                    description: None,
                },
            ],
            relationships: Vec::new(),
        };

        let worksheet = |id: &str, name: &str| Worksheet {
            id: WorksheetId::new(id),
            name: name.into(),
            model: "model-sales".into(),
            mark: Mark::Bar,
            encoding: Encoding {
                x: Some(Channel {
                    field: "f-region".into(),
                    agg: Agg::None,
                    title: None,
                    scale: None,
                }),
                y: Some(Channel {
                    field: "f-amount".into(),
                    agg: Agg::Sum,
                    title: None,
                    scale: None,
                }),
                ..Encoding::default()
            },
            transforms: Vec::new(),
            filters: Vec::new(),
            scales: Vec::new(),
            sort: Vec::new(),
            limit: None,
            description: None,
        };

        let report = Report {
            id: ReportId::new("report-annual"),
            name: "Annual review".into(),
            target: ReportTarget::Screen,
            theme: None,
            canvas: Canvas::standard(),
            elements: vec![Element {
                id: ElementId::new("el-revenue"),
                frame: slickbi_spec::Rect {
                    x: 40.0,
                    y: 80.0,
                    width: 560.0,
                    height: 320.0,
                },
                kind: ElementKind::Chart {
                    chart: ChartElement {
                        worksheet: WorksheetId::new("ws-revenue"),
                        title: None,
                        overrides: Overrides::default(),
                    },
                },
            }],
        };

        let mut workbook = Workbook::new(WorkbookId::new("book-1"), WorkbookMeta::new("Annual"));
        workbook.models.push(model);
        workbook
            .worksheets
            .push(worksheet("ws-revenue", "Revenue by region"));
        workbook
            .worksheets
            .push(worksheet("ws-trend", "Monthly trend"));
        workbook.reports.push(report);
        workbook.theme = Some(Theme::light());
        workbook
    }

    fn temp_dir(name: &str) -> PathBuf {
        let path =
            std::env::temp_dir().join(format!("slickbi-project-{}-{name}", std::process::id()));
        std::fs::remove_dir_all(&path).ok();
        path
    }

    /// Reads every file under `dir` as relative path → bytes, for before/after comparison.
    fn snapshot(dir: &Path) -> BTreeMap<String, Vec<u8>> {
        let mut files = BTreeMap::new();
        let mut stack = vec![dir.to_path_buf()];
        while let Some(path) = stack.pop() {
            for entry in std::fs::read_dir(&path).expect("readable") {
                let entry = entry.expect("entry");
                let path = entry.path();
                if path.is_dir() {
                    stack.push(path);
                } else {
                    let relative = path
                        .strip_prefix(dir)
                        .expect("inside")
                        .to_string_lossy()
                        .into_owned();
                    files.insert(relative, std::fs::read(path).expect("readable"));
                }
            }
        }
        files
    }

    #[test]
    fn a_project_round_trips_through_a_directory() {
        let dir = temp_dir("roundtrip");
        let source = sample_workbook();
        Project::new(source.clone())
            .with_extract("sales", vec![1, 2, 3, 4])
            .save(&dir)
            .expect("saves");

        let opened = Project::open(&dir).expect("opens");
        assert_eq!(opened.workbook(), &source);
        assert_eq!(opened.extract("sales"), Some(&[1, 2, 3, 4][..]));
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn every_entity_is_its_own_file() {
        let dir = temp_dir("files");
        Project::new(sample_workbook())
            .with_extract("sales", Vec::new())
            .save(&dir)
            .expect("saves");

        for file in [
            "project.json",
            "models/sales.json",
            "worksheets/revenue-by-region.json",
            "worksheets/monthly-trend.json",
            "reports/annual-review.json",
            "data/sales.parquet",
        ] {
            assert!(dir.join(file).is_file(), "missing {file}");
        }

        // The manifest lists the parts in document order rather than the filesystem's order.
        let manifest: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(dir.join(PROJECT_FILE)).expect("read"))
                .expect("json");
        assert_eq!(manifest["kind"], PROJECT_KIND);
        assert_eq!(
            manifest["worksheets"],
            serde_json::json!([
                "worksheets/revenue-by-region.json",
                "worksheets/monthly-trend.json"
            ])
        );
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn editing_one_worksheet_rewrites_only_that_file() {
        let dir = temp_dir("one-file");
        let mut workbook = sample_workbook();
        Project::new(workbook.clone()).save(&dir).expect("saves");
        let before = snapshot(&dir);

        workbook.worksheets[0].mark = Mark::Line;
        Project::new(workbook).save(&dir).expect("saves again");
        let after = snapshot(&dir);

        let changed: Vec<&String> = before
            .iter()
            .filter(|(file, bytes)| after.get(*file) != Some(bytes))
            .map(|(file, _)| file)
            .collect();
        assert_eq!(
            changed,
            vec!["worksheets/revenue-by-region.json"],
            "only the edited chart may change; got {changed:?}"
        );
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn a_renamed_worksheet_moves_its_file_and_leaves_nothing_stale() {
        let dir = temp_dir("rename");
        let mut workbook = sample_workbook();
        Project::new(workbook.clone()).save(&dir).expect("saves");

        workbook.worksheets[0].name = "Revenue by market".into();
        Project::new(workbook).save(&dir).expect("saves again");

        assert!(dir.join("worksheets/revenue-by-market.json").is_file());
        assert!(!dir.join("worksheets/revenue-by-region.json").exists());
        let opened = Project::open(&dir).expect("opens");
        assert_eq!(opened.workbook().worksheets[0].name, "Revenue by market");
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn part_names_that_collide_get_a_suffix() {
        let dir = temp_dir("collide");
        let mut workbook = sample_workbook();
        workbook.worksheets[0].name = "Sales 2024".into();
        workbook.worksheets[1].name = "Sales-2024".into();
        Project::new(workbook).save(&dir).expect("saves");

        assert!(dir.join("worksheets/sales-2024.json").is_file());
        assert!(dir.join("worksheets/sales-2024-2.json").is_file());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn a_model_and_a_worksheet_may_share_a_name() {
        let dir = temp_dir("same-name");
        let mut workbook = sample_workbook();
        workbook.models[0].name = "Revenue by region".into();
        workbook.worksheets[0].name = "Revenue by region".into();
        Project::new(workbook).save(&dir).expect("saves");

        assert!(dir.join("models/revenue-by-region.json").is_file());
        assert!(dir.join("worksheets/revenue-by-region.json").is_file());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn queries_whose_names_differ_only_in_unsafe_characters_still_get_their_own_file() {
        let dir = temp_dir("query-collide");
        let mut workbook = sample_workbook();
        for (id, name, sql) in [
            ("q1", "Sales/Q1", "SELECT 1;"),
            ("q2", "Sales:Q1", "SELECT 2;"),
        ] {
            workbook.queries.push(slickbi_spec::NamedQuery {
                id: slickbi_spec::QueryId::new(id),
                name: name.into(),
                sql: sql.into(),
            });
        }
        Project::new(workbook.clone()).save(&dir).expect("saves");

        assert_eq!(
            std::fs::read_to_string(dir.join("queries/Sales-Q1.sql")).expect("first"),
            "SELECT 1;"
        );
        assert_eq!(
            std::fs::read_to_string(dir.join("queries/Sales-Q1-2.sql")).expect("second"),
            "SELECT 2;"
        );
        let opened = Project::open(&dir).expect("opens");
        assert_eq!(opened.workbook().queries.len(), 2);
        assert_eq!(opened.workbook().queries[0].sql, "SELECT 1;");
        assert_eq!(opened.workbook().queries[1].sql, "SELECT 2;");
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn a_project_is_created_with_a_gitignore_that_excludes_extracted_data() {
        let dir = temp_dir("gitignore");
        Project::new(sample_workbook()).save(&dir).expect("saves");

        let ignore = std::fs::read_to_string(dir.join(".gitignore")).expect("gitignore");
        assert!(ignore.contains("/data/"), "got {ignore:?}");

        // An existing .gitignore is the author's file; it is never rewritten.
        std::fs::write(dir.join(".gitignore"), "build/\n").expect("writes");
        Project::new(sample_workbook())
            .save(&dir)
            .expect("saves again");
        assert_eq!(
            std::fs::read_to_string(dir.join(".gitignore")).expect("gitignore"),
            "build/\n"
        );
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn a_directory_without_a_manifest_is_refused_by_name() {
        let dir = temp_dir("empty");
        std::fs::create_dir_all(&dir).expect("creates");
        let error = Project::open(&dir).expect_err("must fail");
        assert!(matches!(error, WorkbookError::NotAProject(_)));
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn a_part_path_that_escapes_the_project_is_refused() {
        let dir = temp_dir("escape");
        std::fs::create_dir_all(&dir).expect("creates");
        std::fs::write(
            dir.join(PROJECT_FILE),
            format!(
                r#"{{"format_version":2,"kind":"{PROJECT_KIND}","id":"w1","meta":{{"name":"x"}},"worksheets":["../evil.json"]}}"#
            ),
        )
        .expect("writes");

        let error = Project::open(&dir).expect_err("must fail");
        assert!(matches!(error, WorkbookError::InvalidPartPath(_)));
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn queries_are_one_sql_file_each_and_reload_with_their_text() {
        let dir = temp_dir("queries");
        let mut workbook = sample_workbook();
        workbook.queries.push(slickbi_spec::NamedQuery {
            id: slickbi_spec::QueryId::new("q1"),
            name: "Top regions".into(),
            sql: "SELECT region, SUM(amount)\nFROM sales\nGROUP BY region;\n".into(),
        });
        Project::new(workbook.clone()).save(&dir).expect("saves");

        let sql = std::fs::read_to_string(dir.join("queries/Top regions.sql")).expect("sql file");
        assert_eq!(
            sql,
            "SELECT region, SUM(amount)\nFROM sales\nGROUP BY region;\n"
        );

        let opened = Project::open(&dir).expect("opens");
        assert_eq!(opened.workbook().queries, workbook.queries);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn a_deleted_query_removes_its_file() {
        let dir = temp_dir("query-delete");
        let mut workbook = sample_workbook();
        workbook.queries.push(slickbi_spec::NamedQuery {
            id: slickbi_spec::QueryId::new("q1"),
            name: "Top regions".into(),
            sql: "SELECT 1;".into(),
        });
        Project::new(workbook.clone()).save(&dir).expect("saves");
        assert!(dir.join("queries/Top regions.sql").is_file());

        workbook.queries.clear();
        Project::new(workbook).save(&dir).expect("saves again");
        assert!(!dir.join("queries/Top regions.sql").exists());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn two_queries_that_differ_only_in_case_are_rejected() {
        let mut workbook = sample_workbook();
        for (id, name) in [("q1", "Top regions"), ("q2", "top REGIONS")] {
            workbook.queries.push(slickbi_spec::NamedQuery {
                id: slickbi_spec::QueryId::new(id),
                name: name.into(),
                sql: String::new(),
            });
        }
        let error = Project::new(workbook)
            .save(&temp_dir("query-case"))
            .expect_err("must fail");
        assert!(matches!(
            error,
            WorkbookError::Invalid(slickbi_spec::ValidationError::DuplicateQueryName { .. })
        ));
    }

    #[test]
    fn a_legacy_scz_still_opens_through_open_any() {
        let path = std::env::temp_dir().join(format!("slickbi-any-{}.scz", std::process::id()));
        let source = sample_workbook();
        Scz::new(source.clone())
            .with_extract("sales", vec![9, 9])
            .save(&path)
            .expect("saves");

        let opened = open_any(&path).expect("opens");
        assert_eq!(opened.workbook(), &source);
        assert_eq!(opened.extract("sales"), Some(&[9, 9][..]));
        std::fs::remove_file(path).ok();
    }

    #[test]
    fn a_project_directory_opens_through_open_any() {
        let dir = temp_dir("open-any");
        Project::new(sample_workbook()).save(&dir).expect("saves");
        let opened = open_any(&dir).expect("opens");
        assert_eq!(opened.workbook().worksheets.len(), 2);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn export_scz_carries_the_document_and_no_data() {
        let path = std::env::temp_dir().join(format!("slickbi-export-{}.scz", std::process::id()));
        let source = sample_workbook();
        Project::new(source.clone())
            .with_extract("sales", vec![1, 2, 3])
            .export_scz(&path)
            .expect("exports");

        let scz = Scz::open(&path).expect("opens");
        assert_eq!(scz.workbook(), &source);
        assert_eq!(scz.extracts().count(), 0);
        std::fs::remove_file(path).ok();
    }

    #[test]
    fn a_version_one_project_migrates_to_the_current_format() {
        let dir = temp_dir("v1");
        let source = sample_workbook();
        Project::new(source.clone()).save(&dir).expect("saves");

        // Rewrite the manifest as version 1, as a build before queries existed would have.
        let manifest_path = dir.join(PROJECT_FILE);
        let text = std::fs::read_to_string(&manifest_path).expect("read");
        std::fs::write(
            &manifest_path,
            text.replace("\"format_version\": 2", "\"format_version\": 1"),
        )
        .expect("writes");

        let opened = Project::open(&dir).expect("a 1 project opens");
        assert_eq!(opened.workbook().format_version, FORMAT_VERSION);
        let mut migrated = source;
        migrated.format_version = FORMAT_VERSION;
        assert_eq!(opened.workbook(), &migrated);
        std::fs::remove_dir_all(dir).ok();
    }
}
