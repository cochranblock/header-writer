// Unlicense — cochranblock.org
// Contributors: mattbusel (XFactor), GotEmCoach, KOVA, Claude Opus 4.6, SuperNinja, Composer 1.5, Google Gemini Pro 3
//! Post-AI header writer. Ensures Unlicense + Contributors in .rs, .toml, .md, .sh files.

use anyhow::Result;
use clap::Parser;
use std::fs;
use std::path::Path;

const DEFAULT_CONTRIBUTORS: &str =
    "Mattbusel (XFactor), GotEmCoach, KOVA, Claude Opus 4.6, SuperNinja, Composer 1.5, Google Gemini Pro 3";

#[derive(Parser)]
#[command(name = "header-writer")]
#[command(about = "Inject/update Unlicense + Contributors headers (post-AI)")]
struct Args {
    /// Directories to process (default: .)
    #[arg(default_value = ".")]
    paths: Vec<String>,

    /// Dry run: print what would change
    #[arg(long)]
    dry_run: bool,

    /// Config: path to file with CONTRIBUTORS=... line
    #[arg(long)]
    config: Option<String>,
}

fn main() -> Result<()> {
    let args = Args::parse();
    let contributors = load_contributors(&args.config)?;

    for path in &args.paths {
        let p = Path::new(path);
        if p.is_dir() {
            walk(p, &contributors, args.dry_run)?;
        } else if p.is_file() {
            process_file(p, &contributors, args.dry_run)?;
        }
    }
    Ok(())
}

fn load_contributors(config: &Option<String>) -> Result<String> {
    let env_config = std::env::var("HEADER_WRITER_CONFIG").ok();
    let p = config.as_deref().or(env_config.as_deref());
    if let Some(p) = p {
        if Path::new(p).exists() {
            let s = fs::read_to_string(p)?;
            for line in s.lines() {
                if line.starts_with("CONTRIBUTORS=") {
                    return Ok(line
                        .trim_start_matches("CONTRIBUTORS=")
                        .trim_matches('"')
                        .to_string());
                }
            }
        }
    }
    Ok(DEFAULT_CONTRIBUTORS.to_string())
}

fn walk(dir: &Path, contributors: &str, dry_run: bool) -> Result<()> {
    for e in walkdir::WalkDir::new(dir)
        .into_iter()
        .filter_entry(|e| {
            let n = e.file_name().to_string_lossy();
            !n.starts_with('.') && n != "target" && n != "node_modules" && n != "vendor"
        })
        .filter_map(|e| e.ok())
    {
        let p = e.path();
        if p.is_file() {
            let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("");
            if matches!(ext, "rs" | "toml" | "md" | "sh") {
                let _ = process_file(p, contributors, dry_run);
            }
        }
    }
    Ok(())
}

fn header_lines(ext: &str, contributors: &str) -> (String, String) {
    match ext {
        "rs" => (
            "// Unlicense — cochranblock.org".into(),
            format!("// Contributors: {}", contributors),
        ),
        "toml" | "sh" => (
            "# Unlicense — cochranblock.org".into(),
            format!("# Contributors: {}", contributors),
        ),
        "md" => (
            "<!-- Unlicense — cochranblock.org -->".into(),
            format!("<!-- Contributors: {} -->", contributors),
        ),
        _ => (String::new(), String::new()),
    }
}

fn process_file(path: &Path, contributors: &str, dry_run: bool) -> Result<()> {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
    let (line1, line2) = header_lines(ext, contributors);
    if line1.is_empty() {
        return Ok(());
    }

    let content = fs::read_to_string(path)?;
    if content.contains("Unlicense — cochranblock.org") && content.contains(contributors) {
        return Ok(());
    }

    let new_content = build_content(&content, ext, &line1, &line2);

    if dry_run {
        println!("Would update: {}", path.display());
    } else {
        fs::write(path, new_content)?;
        println!("Updated: {}", path.display());
    }
    Ok(())
}

/// Strip old header, prepend new. Preserve shebang and //! doc at top.
fn build_content(orig: &str, ext: &str, line1: &str, line2: &str) -> String {
    let lines: Vec<&str> = orig.lines().collect();
    let mut preamble = Vec::new();
    let mut i = 0;

    while i < lines.len() {
        let l = lines[i];
        if l.contains("Unlicense") || l.contains("Contributors:") {
            i += 1;
            continue;
        }
        if (ext == "rs" && (l.starts_with("#!") || l.starts_with("//!")))
            || (ext == "sh" && l.starts_with("#!"))
        {
            preamble.push(l);
            i += 1;
            continue;
        }
        if l.trim().is_empty() && i < 5 && !preamble.is_empty() {
            preamble.push(l);
            i += 1;
            continue;
        }
        break;
    }

    let body_raw = lines[i..].join("\n");
    let body = body_raw.trim_start_matches('\n');
    let header = format!("{}\n{}\n", line1, line2);

    if preamble.is_empty() {
        format!("{}\n{}", header, body)
    } else {
        format!("{}\n{}\n{}", preamble.join("\n"), header, body)
    }
}
