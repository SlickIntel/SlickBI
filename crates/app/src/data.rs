//! The Data workspace's view of the workbook: sources, tables, a paged preview and the column
//! edits the pane offers (type, display format, cleaning, calculations).
//!
//! Everything here is independent of egui so the pane's behaviour is tested without a display.

use slickbi_engine::arrow::array::Array;
use slickbi_spec::{DataModelId, DataType, FieldFormat, FieldId, FieldSource, Role};

use crate::{Session, SessionError};

/// A source in the workbook, with the tables it exposes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataSource {
    /// The semantic model that describes it.
    pub model: DataModelId,
    /// The name shown in the pane.
    pub name: String,
    /// The tables, in model order.
    pub tables: Vec<DataTable>,
}

/// One table of a source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataTable {
    /// The model the table belongs to.
    pub model: DataModelId,
    /// The table's SQL name, which is what a preview queries.
    pub name: String,
    /// How many columns it exposes.
    pub columns: usize,
}

/// A page of a table's rows, rendered as text for display.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TablePreview {
    /// The column names, in table order.
    pub columns: Vec<String>,
    /// The rows on this page, one string per cell.
    pub rows: Vec<Vec<String>>,
    /// The number of rows in the whole table.
    pub total: u64,
}

/// A cleaning step applied to a column, producing a calculated field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CleanOp {
    /// `lower([Field])`.
    Lowercase,
    /// `upper([Field])`.
    Uppercase,
    /// `trim([Field])`.
    Trim,
}

impl CleanOp {
    /// The expression the step compiles to.
    fn expression(self, field: &str) -> String {
        match self {
            CleanOp::Lowercase => format!("lower([{field}])"),
            CleanOp::Uppercase => format!("upper([{field}])"),
            CleanOp::Trim => format!("trim([{field}])"),
        }
    }

    /// The suffix the new field's name carries.
    fn suffix(self) -> &'static str {
        match self {
            CleanOp::Lowercase => "lower",
            CleanOp::Uppercase => "upper",
            CleanOp::Trim => "trimmed",
        }
    }
}

impl Session {
    /// Every source in the workbook, with its tables, for the Data pane.
    pub fn data_sources(&self) -> Vec<DataSource> {
        self.workbook
            .models
            .iter()
            .map(|model| DataSource {
                model: model.id.clone(),
                name: model.name.clone(),
                tables: model
                    .tables
                    .iter()
                    .map(|table| DataTable {
                        model: model.id.clone(),
                        name: table.name.clone(),
                        columns: table.columns.len(),
                    })
                    .collect(),
            })
            .collect()
    }

    /// The fields of one model, in order, for the column list.
    pub fn model_fields(&self, model: &DataModelId) -> Vec<crate::FieldInfo> {
        self.workbook
            .models
            .iter()
            .find(|candidate| &candidate.id == model)
            .map(|model| {
                model
                    .fields
                    .iter()
                    .map(|field| crate::FieldInfo {
                        id: field.id.clone(),
                        name: field.name.clone(),
                        role: field.role,
                        folder: field.folder.clone(),
                        hidden: field.hidden,
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Reads one page of a table, as text.
    ///
    /// The preview is always bounded: `limit` caps the rows and the total is a separate count, so a
    /// million-row source is never materialised to show a page of it.
    ///
    /// # Errors
    ///
    /// Returns [`SessionError::UnknownTable`] when the table is not in the workbook, and the engine
    /// error when the query fails.
    pub fn preview(
        &mut self,
        table: &str,
        limit: usize,
        offset: usize,
    ) -> Result<TablePreview, SessionError> {
        let Some(definition) = self
            .workbook
            .models
            .iter()
            .flat_map(|model| &model.tables)
            .find(|candidate| candidate.name == table)
        else {
            return Err(SessionError::UnknownTable(table.to_owned()));
        };

        let quoted = quote_ident(table);
        let total: u64 = self
            .engine
            .execute(&format!("SELECT COUNT(*) FROM {quoted}"), &[])?
            .batches
            .first()
            .and_then(|batch| {
                batch
                    .column(0)
                    .as_any()
                    .downcast_ref::<slickbi_engine::arrow::array::Int64Array>()
                    .map(|counts| counts.value(0).max(0) as u64)
            })
            .unwrap_or(0);

        let columns: Vec<String> = definition
            .columns
            .iter()
            .map(|column| column.name.clone())
            .collect();
        let projection = columns
            .iter()
            .map(|column| {
                let quoted = quote_ident(column);
                format!("CAST({quoted} AS VARCHAR) AS {quoted}")
            })
            .collect::<Vec<_>>()
            .join(", ");
        let sql = format!("SELECT {projection} FROM {quoted} LIMIT {limit} OFFSET {offset}");
        let result = self.engine.execute(&sql, &[])?;

        let mut rows = Vec::with_capacity(result.rows);
        for batch in &result.batches {
            for row in 0..batch.num_rows() {
                let mut cells = Vec::with_capacity(columns.len());
                for column in 0..columns.len() {
                    let value = batch
                        .column(column)
                        .as_any()
                        .downcast_ref::<slickbi_engine::arrow::array::StringArray>()
                        .map(|values| {
                            if values.is_null(row) {
                                String::new()
                            } else {
                                values.value(row).to_owned()
                            }
                        })
                        .unwrap_or_default();
                    cells.push(value);
                }
                rows.push(cells);
            }
        }

        Ok(TablePreview {
            columns,
            rows,
            total,
        })
    }

    /// The declared type of a field in a model.
    pub fn model_field_type(&self, model: &DataModelId, field: &FieldId) -> Option<DataType> {
        self.workbook
            .models
            .iter()
            .find(|candidate| &candidate.id == model)?
            .fields
            .iter()
            .find(|candidate| &candidate.id == field)
            .map(|field| field.data_type)
    }

    /// The display format of a field in a model.
    pub fn model_field_format(&self, model: &DataModelId, field: &FieldId) -> Option<FieldFormat> {
        self.workbook
            .models
            .iter()
            .find(|candidate| &candidate.id == model)?
            .fields
            .iter()
            .find(|candidate| &candidate.id == field)?
            .format
            .clone()
    }

    /// Changes a field's type in a given model; the planner casts the column to it.
    ///
    /// # Errors
    ///
    /// Returns [`SessionError::UnknownField`] when the field is not in the model.
    pub fn set_model_field_type(
        &mut self,
        model: &DataModelId,
        field: &FieldId,
        data_type: DataType,
    ) -> Result<(), SessionError> {
        let Some(model) = self.workbook.models.iter_mut().find(|m| &m.id == model) else {
            return Err(SessionError::UnknownField(field.clone()));
        };
        let Some(candidate) = model.fields.iter_mut().find(|f| &f.id == field) else {
            return Err(SessionError::UnknownField(field.clone()));
        };
        candidate.data_type = data_type;
        self.refresh();
        Ok(())
    }

    /// Sets or clears a field's display format in a given model.
    ///
    /// # Errors
    ///
    /// Returns [`SessionError::UnknownField`] when the field is not in the model.
    pub fn set_model_field_format(
        &mut self,
        model: &DataModelId,
        field: &FieldId,
        format: Option<FieldFormat>,
    ) -> Result<(), SessionError> {
        let Some(model) = self.workbook.models.iter_mut().find(|m| &m.id == model) else {
            return Err(SessionError::UnknownField(field.clone()));
        };
        let Some(candidate) = model.fields.iter_mut().find(|f| &f.id == field) else {
            return Err(SessionError::UnknownField(field.clone()));
        };
        candidate.format = format;
        self.refresh();
        Ok(())
    }

    /// Formats every date field of a model with one pattern, so a source's dates read the same
    /// way wherever they are used.
    ///
    /// Returns how many fields were changed.
    ///
    /// # Errors
    ///
    /// Returns [`SessionError::UnknownField`] when the model does not exist.
    pub fn format_dates_in_model(
        &mut self,
        model: &DataModelId,
        pattern: &str,
    ) -> Result<usize, SessionError> {
        let Some(model) = self.workbook.models.iter_mut().find(|m| &m.id == model) else {
            return Err(SessionError::UnknownField(FieldId::new("<model>")));
        };
        let mut changed = 0;
        for field in &mut model.fields {
            if matches!(field.data_type, DataType::Date | DataType::Timestamp) {
                field.format = Some(FieldFormat::Date {
                    pattern: pattern.to_owned(),
                });
                changed += 1;
            }
        }
        self.refresh();
        Ok(changed)
    }

    /// Adds a calculated field to a model and returns its id.
    ///
    /// # Errors
    ///
    /// Returns the calculation error when the expression is invalid, and
    /// [`SessionError::UnknownField`] when the model does not exist.
    pub fn add_calculated_field_to(
        &mut self,
        model: &DataModelId,
        name: &str,
        expression: &str,
    ) -> Result<FieldId, SessionError> {
        let Some(index) = self
            .workbook
            .models
            .iter()
            .position(|candidate| &candidate.id == model)
        else {
            return Err(SessionError::UnknownField(FieldId::new(name)));
        };
        let resolved = slickbi_model::Model::resolve_with(
            &self.workbook.models[index],
            &self.workbook.parameters,
        )?;
        let compiled = slickbi_calc::compile(expression, &resolved)
            .map_err(|error| SessionError::Calculation(error.to_string()))?;
        let data_type = compiled.value_type.data_type().unwrap_or(DataType::Number);
        let role = match data_type {
            DataType::Integer | DataType::Number => Role::Measure,
            _ => Role::Dimension,
        };

        let model = &mut self.workbook.models[index];
        let id = unique_field_id(&model.fields, name);
        let table = model
            .tables
            .first()
            .map(|table| table.id.clone())
            .ok_or_else(|| SessionError::UnknownField(FieldId::new(name)))?;
        model.fields.push(slickbi_spec::Field {
            id: id.clone(),
            name: name.to_owned(),
            table,
            source: FieldSource::Expression {
                expression: expression.to_owned(),
            },
            role,
            data_type,
            format: None,
            hidden: false,
            folder: None,
            description: None,
        });
        self.refresh();
        Ok(id)
    }

    /// Applies a cleaning step to a column, adding a calculated field that holds the result.
    ///
    /// The original column is left in place: cleaning a source is a new field, so a chart already
    /// built on the old one keeps working and the step is visible in the model.
    ///
    /// # Errors
    ///
    /// Returns [`SessionError::UnknownField`] when the field is not in the model, and the
    /// calculation error when the expression cannot be compiled.
    pub fn clean_field(
        &mut self,
        model: &DataModelId,
        field: &FieldId,
        op: CleanOp,
    ) -> Result<FieldId, SessionError> {
        let name = self
            .workbook
            .models
            .iter()
            .find(|candidate| &candidate.id == model)
            .and_then(|model| model.fields.iter().find(|f| &f.id == field))
            .map(|field| field.name.clone())
            .ok_or_else(|| SessionError::UnknownField(field.clone()))?;
        let expression = op.expression(&name);
        self.add_calculated_field_to(model, &format!("{name} ({})", op.suffix()), &expression)
    }
}

/// Quotes an identifier for DuckDB.
fn quote_ident(name: &str) -> String {
    format!("\"{}\"", name.replace('"', "\"\""))
}

/// A field id that does not collide with the model's existing fields.
fn unique_field_id(fields: &[slickbi_spec::Field], name: &str) -> FieldId {
    let base: String = name
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() {
                character.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    let base = base.trim_matches('-').to_owned();
    let base = if base.is_empty() {
        "field".to_owned()
    } else {
        base
    };
    let mut candidate = base.clone();
    let mut suffix = 2;
    while fields
        .iter()
        .any(|field| field.id.as_str() == candidate.as_str())
    {
        candidate = format!("{base}-{suffix}");
        suffix += 1;
    }
    FieldId::new(candidate)
}

#[cfg(test)]
mod tests {
    use super::*;
    use slickbi_engine::SourceFormat;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static COUNTER: AtomicUsize = AtomicUsize::new(0);

    fn temp(label: &str) -> PathBuf {
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!("slickbi-data-{label}-{n}-{}", std::process::id()))
    }

    /// A session with one CSV source: region, amount, when.
    fn loaded(label: &str) -> (Session, PathBuf) {
        let path = temp(label);
        std::fs::write(
            &path,
            "region,amount,when\nEMEA,10.5,2024-01-02\nAPAC,4,2024-02-03\nEMEA,3.25,2024-03-04\n",
        )
        .expect("writes csv");
        let mut session = Session::new();
        session.load_file(&path, SourceFormat::Csv).expect("loads");
        (session, path)
    }

    #[test]
    fn sources_list_the_model_and_its_table() {
        let (session, path) = loaded("sources");
        let sources = session.data_sources();
        assert_eq!(sources.len(), 1);
        assert_eq!(sources[0].tables.len(), 1);
        assert_eq!(sources[0].tables[0].name, "data");
        assert_eq!(sources[0].tables[0].columns, 3);
        assert_eq!(session.model_fields(&sources[0].model).len(), 3);
        std::fs::remove_file(path).ok();
    }

    #[test]
    fn a_preview_returns_one_page_and_the_total() {
        let (mut session, path) = loaded("preview");
        let page = session.preview("data", 2, 1).expect("previews");
        assert_eq!(page.total, 3, "the whole table is counted");
        assert_eq!(page.columns, vec!["region", "amount", "when"]);
        assert_eq!(page.rows.len(), 2, "only the page is read");
        assert_eq!(page.rows[0][0], "APAC");
        assert_eq!(page.rows[1][0], "EMEA");
        std::fs::remove_file(path).ok();
    }

    #[test]
    fn a_preview_of_an_unknown_table_is_refused() {
        let (mut session, path) = loaded("unknown");
        let error = session.preview("missing", 10, 0).expect_err("must fail");
        assert!(matches!(error, SessionError::UnknownTable(name) if name == "missing"));
        std::fs::remove_file(path).ok();
    }

    #[test]
    fn a_type_change_reaches_the_model() {
        let (mut session, path) = loaded("type");
        let model = session.data_sources()[0].model.clone();
        let field = session.model_fields(&model)[1].id.clone();
        session
            .set_model_field_type(&model, &field, DataType::Text)
            .expect("changes the type");
        let updated = session
            .workbook()
            .models
            .iter()
            .flat_map(|model| &model.fields)
            .find(|candidate| candidate.id == field)
            .expect("the field");
        assert_eq!(updated.data_type, DataType::Text);
        std::fs::remove_file(path).ok();
    }

    #[test]
    fn dates_are_formatted_with_one_pattern() {
        let (mut session, path) = loaded("dates");
        let model = session.data_sources()[0].model.clone();
        let changed = session
            .format_dates_in_model(&model, "%Y-%m-%d")
            .expect("formats");
        assert_eq!(changed, 1, "the date column only");
        let formatted = session
            .workbook()
            .models
            .iter()
            .flat_map(|model| &model.fields)
            .filter(|field| matches!(field.format, Some(FieldFormat::Date { .. })))
            .count();
        assert_eq!(formatted, 1);
        std::fs::remove_file(path).ok();
    }

    #[test]
    fn cleaning_adds_a_new_field_and_keeps_the_original() {
        let (mut session, path) = loaded("clean");
        let model = session.data_sources()[0].model.clone();
        let region = session.model_fields(&model)[0].id.clone();
        let before = session.model_fields(&model).len();

        let cleaned = session
            .clean_field(&model, &region, CleanOp::Lowercase)
            .expect("cleans");
        let fields = session.model_fields(&model);
        assert_eq!(fields.len(), before + 1, "the original is kept");
        let field = session
            .workbook()
            .models
            .iter()
            .flat_map(|model| &model.fields)
            .find(|candidate| candidate.id == cleaned)
            .expect("the new field");
        assert_eq!(field.name, "region (lower)");
        assert_eq!(
            field.source,
            FieldSource::Expression {
                expression: "lower([region])".to_owned()
            }
        );
        std::fs::remove_file(path).ok();
    }

    #[test]
    fn a_calculation_is_added_to_the_model() {
        let (mut session, path) = loaded("calc");
        let model = session.data_sources()[0].model.clone();
        let id = session
            .add_calculated_field_to(&model, "Doubled", "[amount] * 2")
            .expect("adds");
        let field = session
            .workbook()
            .models
            .iter()
            .flat_map(|model| &model.fields)
            .find(|candidate| candidate.id == id)
            .expect("the new field");
        assert_eq!(field.name, "Doubled");
        assert_eq!(field.role, Role::Measure);
        std::fs::remove_file(path).ok();
    }

    #[test]
    fn an_invalid_calculation_is_refused_with_its_message() {
        let (mut session, path) = loaded("bad-calc");
        let model = session.data_sources()[0].model.clone();
        let error = session
            .add_calculated_field_to(&model, "Broken", "[amount] +")
            .expect_err("must fail");
        assert!(matches!(error, SessionError::Calculation(_)));
        std::fs::remove_file(path).ok();
    }
}
