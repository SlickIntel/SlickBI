//! Generates the playable example suite: `.scz` workbooks plus CSV and Parquet data.
//!
//! Run from the repository root:
//!
//! ```text
//! cargo run -p slickbi-app --example generate_examples -- dist/examples
//! ```
//!
//! The output directory is not committed. Full-size generation is a release step; this binary
//! writes the playable scale the Start-screen gallery opens.

use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};
use slickbi_app::Session;
use slickbi_examples::{ExampleId, Scale, catalog};

fn file_record(path: &Path) -> Result<serde_json::Value, Box<dyn std::error::Error>> {
    let bytes = std::fs::read(path)?;
    let digest = Sha256::digest(&bytes);
    let sha256 = digest
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    Ok(serde_json::json!({
        "path": path.file_name().map(|name| name.to_string_lossy().into_owned()),
        "bytes": bytes.len(),
        "sha256": sha256,
    }))
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let out = args
        .next()
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("dist/examples"));
    let rest: Vec<String> = args.collect();
    let scale = if rest.iter().any(|argument| argument == "--full") {
        Scale::Full
    } else if rest.iter().any(|argument| argument == "--test") {
        Scale::Test
    } else {
        Scale::Playable
    };
    let only = rest
        .iter()
        .find(|argument| !argument.starts_with("--"))
        .cloned();
    std::fs::create_dir_all(&out)?;
    let mut index = Vec::new();
    for info in catalog() {
        if let Some(only) = &only
            && *only != info.slug
            && *only != format!("{:?}", info.id).to_lowercase()
        {
            continue;
        }
        let dir = out.join(info.slug);
        std::fs::create_dir_all(&dir)?;
        let mut session = Session::new();
        session.load_example(info.id, scale)?;
        let tables: Vec<String> = session
            .workbook()
            .models
            .iter()
            .flat_map(|model| &model.tables)
            .map(|table| table.name.clone())
            .collect();
        let mut files = Vec::new();
        for table in &tables {
            let csv = dir.join(format!("{table}.csv"));
            let parquet = dir.join(format!("{table}.parquet"));
            session.export_table_csv(table, &csv)?;
            session.export_table_parquet(table, &parquet)?;
            files.push(file_record(&csv)?);
            files.push(file_record(&parquet)?);
        }
        let workbook = out.join(format!("{}.scz", info.slug));
        session.save(&workbook)?;
        drop(session);
        files.push(file_record(&workbook)?);
        index.push(serde_json::json!({
            "id": format!("{:?}", info.id),
            "slug": info.slug,
            "name": info.name,
            "tier": info.tier,
            "audience": info.audience,
            "description": info.description,
            "playable": info.playable,
            "full": info.full,
            "generated_scale": match scale {
                Scale::Test => "test",
                Scale::Playable => "playable",
                Scale::Full => "full",
            },
            "workbook": workbook.file_name().map(|name| name.to_string_lossy().into_owned()),
            "tables": tables,
            "files": files,
        }));
        println!("{}: {}", info.slug, workbook.display());
    }
    std::fs::write(
        out.join(if only.is_some() {
            "index-partial.json"
        } else {
            "index.json"
        }),
        serde_json::to_string_pretty(&index)?,
    )?;
    Ok(())
}

#[allow(dead_code)]
fn _ids() -> [ExampleId; 15] {
    [
        ExampleId::Ds01,
        ExampleId::Ds02,
        ExampleId::Ds03,
        ExampleId::Ds04,
        ExampleId::Ds05,
        ExampleId::Ds06,
        ExampleId::Ds07,
        ExampleId::Ds08,
        ExampleId::Ds09,
        ExampleId::Ds10,
        ExampleId::Ds11,
        ExampleId::Ds12,
        ExampleId::Ds13,
        ExampleId::Ds14,
        ExampleId::Ds15,
    ]
}
