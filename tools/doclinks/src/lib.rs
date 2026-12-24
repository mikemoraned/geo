use std::collections::HashMap;
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use pulldown_cmark::{Event, Parser, Tag, TagEnd};
use walkdir::WalkDir;

const GENERATED: [&str; 2] = ["target", "node_modules"];

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("walk {root}: {source}")]
    Walk {
        root: PathBuf,
        source: walkdir::Error,
    },
    #[error("read {path}: {source}")]
    Read { path: PathBuf, source: io::Error },
    #[error("no markdown files under {0}")]
    NoDocs(PathBuf),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Wrong {
    NoSuchFile,
    NoSuchHeading,
}

impl fmt::Display for Wrong {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Wrong::NoSuchFile => "no such file",
            Wrong::NoSuchHeading => "no such heading",
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct BrokenLink {
    pub from: PathBuf,
    pub target: String,
    pub wrong: Wrong,
}

impl fmt::Display for BrokenLink {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}: {} — {}",
            self.from.display(),
            self.target,
            self.wrong
        )
    }
}

/// Returns each relative link, in the markdown files under `roots`, whose file or `#heading` is
/// missing.
///
/// A directory whose name starts with `.`, `target` or `node_modules` is skipped, unless it is a
/// root itself. A heading is matched in the form GitHub gives its anchor.
///
/// # Errors
///
/// Fails when a root holds no markdown file, or a file cannot be walked to or read.
pub fn broken_links(roots: &[PathBuf]) -> Result<Vec<BrokenLink>, Error> {
    let docs = roots
        .iter()
        .map(|root| markdown_under(root))
        .collect::<Result<Vec<_>, _>>()?
        .concat();

    let headings = docs
        .iter()
        .map(|doc| Ok((canonical(doc)?, headings(&read(doc)?))))
        .collect::<Result<HashMap<_, _>, Error>>()?;

    let mut broken = Vec::new();
    for from in &docs {
        for target in local_links(&read(from)?) {
            broken.extend(check(from, target, &headings)?);
        }
    }
    Ok(broken)
}

fn check(
    from: &Path,
    target: String,
    headings: &HashMap<PathBuf, Vec<String>>,
) -> Result<Option<BrokenLink>, Error> {
    let (path, heading) = match target.split_once('#') {
        Some((path, heading)) => (path, Some(heading)),
        None => (target.as_str(), None),
    };
    let file = match path.is_empty() {
        true => from.to_path_buf(),
        false => from.parent().unwrap_or(Path::new(".")).join(path),
    };

    let wrong = match heading {
        _ if !file.exists() => Some(Wrong::NoSuchFile),
        Some(heading) => {
            let known = match headings.get(&canonical(&file)?) {
                Some(known) => known.clone(),
                None => self::headings(&read(&file)?),
            };
            (!known.iter().any(|slug| slug == heading)).then_some(Wrong::NoSuchHeading)
        }
        None => None,
    };
    Ok(wrong.map(|wrong| BrokenLink {
        from: from.to_path_buf(),
        target,
        wrong,
    }))
}

fn local_links(markdown: &str) -> Vec<String> {
    Parser::new(markdown)
        .filter_map(|event| match event {
            Event::Start(Tag::Link { dest_url, .. }) => Some(dest_url.to_string()),
            _ => None,
        })
        .filter(|target| !target.contains("://") && !target.starts_with("mailto:"))
        .collect()
}

fn headings(markdown: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut reading = None;

    for event in Parser::new(markdown) {
        match event {
            Event::Start(Tag::Heading { .. }) => reading = Some(String::new()),
            Event::Text(text) | Event::Code(text) => {
                if let Some(heading) = &mut reading {
                    heading.push_str(&text);
                }
            }
            Event::End(TagEnd::Heading(_)) => {
                if let Some(heading) = reading.take() {
                    found.push(slug(&heading));
                }
            }
            _ => {}
        }
    }
    found
}

fn slug(heading: &str) -> String {
    heading
        .trim()
        .to_lowercase()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || [' ', '-', '_'].contains(c))
        .map(|c| if c == ' ' { '-' } else { c })
        .collect()
}

fn markdown_under(root: &Path) -> Result<Vec<PathBuf>, Error> {
    let worth_walking = |entry: &walkdir::DirEntry| {
        let name = entry.file_name().to_string_lossy();
        entry.depth() == 0 || !(name.starts_with('.') || GENERATED.contains(&name.as_ref()))
    };

    let mut found = WalkDir::new(root)
        .into_iter()
        .filter_entry(worth_walking)
        .filter_map(|entry| match entry {
            Ok(entry) if is_markdown(&entry) => Some(Ok(entry.into_path())),
            Ok(_) => None,
            Err(source) => Some(Err(Error::Walk {
                root: root.to_path_buf(),
                source,
            })),
        })
        .collect::<Result<Vec<_>, _>>()?;

    if found.is_empty() {
        return Err(Error::NoDocs(root.to_path_buf()));
    }
    found.sort();
    Ok(found)
}

fn is_markdown(entry: &walkdir::DirEntry) -> bool {
    entry.file_type().is_file() && entry.path().extension().is_some_and(|kind| kind == "md")
}

fn canonical(doc: &Path) -> Result<PathBuf, Error> {
    doc.canonicalize().map_err(|source| Error::Read {
        path: doc.to_path_buf(),
        source,
    })
}

fn read(doc: &Path) -> Result<String, Error> {
    fs::read_to_string(doc).map_err(|source| Error::Read {
        path: doc.to_path_buf(),
        source,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_carries_its_path_and_the_heading_it_names() {
        assert_eq!(
            local_links("see [the store](../../docs/medallion.md#root) for that"),
            vec!["../../docs/medallion.md#root"]
        );
    }

    #[test]
    fn a_link_within_a_page_carries_only_a_heading() {
        assert_eq!(
            local_links("[x](#what-fits-on-the-panel)"),
            vec!["#what-fits-on-the-panel"]
        );
    }

    #[test]
    fn a_url_is_not_a_link_into_the_docs() {
        assert!(local_links("[rerun](https://rerun.io) and [x](http://a.b/c#d)").is_empty());
    }

    #[test]
    fn a_link_broken_over_two_lines_is_still_one_link() {
        assert_eq!(
            local_links("see [the\npanel](../m5/README.md#what-fits) there"),
            vec!["../m5/README.md#what-fits"]
        );
    }

    #[test]
    fn a_target_inside_a_code_span_or_block_is_not_a_link() {
        assert!(local_links("`[x](nope.md)` and\n\n```\n[y](nope.md)\n```\n").is_empty());
    }

    #[test]
    fn a_heading_becomes_the_anchor_github_gives_it() {
        assert_eq!(
            headings("# The `store`\n\n## A rebuild, deleting what it produces\n"),
            vec!["the-store", "a-rebuild-deleting-what-it-produces"]
        );
    }

    #[test]
    fn a_heading_keeps_its_underscores_as_github_does() {
        assert_eq!(
            headings("#### `train_session_v3`\n"),
            vec!["train_session_v3"]
        );
    }

    #[test]
    fn a_hash_inside_a_fenced_block_is_not_a_heading() {
        assert_eq!(
            headings("# real\n\n```\n# /// script\n```\n\n## also real\n"),
            vec!["real", "also-real"]
        );
    }
}
