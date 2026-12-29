//! `cargo xtask guides`: the guides for users, as pages that any browser shows without a network.
//!
//! It reads the part of Markdown that our own documents use: headings, paragraphs, lists of one level,
//! tables, code, bold, italics and links.

use std::path::Path;

use anyhow::{Context, Result};

/// The files in `docs/`, without the extension. The Help menu opens them by these names.
const GUIDES: [&str; 2] = ["user-guide", "coming-from-movie-magic"];

const STYLE: &str = "\
:root{color-scheme:light dark;--ink:#1c1c1e;--dim:#5b5b60;--page:#fafafa;--line:#d5d5d8;--mark:#8a6500}\
@media(prefers-color-scheme:dark){:root{--ink:#e8e8ea;--dim:#a5a5ab;--page:#1b1a1f;--line:#3b3a41;--mark:#f0c340}}\
body{font:16px/1.55 -apple-system,'Segoe UI',Inter,sans-serif;color:var(--ink);background:var(--page);\
max-width:46rem;margin:2.5rem auto;padding:0 1.25rem}\
h1,h2,h3{line-height:1.25;margin:2rem 0 .6rem}h1{margin-top:0}h2{border-bottom:2px solid var(--mark);padding-bottom:.2rem}\
a{color:var(--mark)}code,pre{font:.9em ui-monospace,Menlo,Consolas,monospace}pre{overflow-x:auto;padding:.8rem;\
border:1px solid var(--line)}table{border-collapse:collapse;width:100%;margin:1rem 0}\
th,td{text-align:left;vertical-align:top;padding:.4rem .7rem .4rem 0;border-bottom:1px solid var(--line)}th{color:var(--dim)}";

fn escaped(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// The text up to `end`, and what follows it.
fn until<'a>(text: &'a str, end: &str) -> Option<(&'a str, &'a str)> {
    text.split_once(end)
        .filter(|(inside, _)| !inside.is_empty())
}

/// Bold, italics, code and links in a line of text.
fn inline(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        let after = &rest[c.len_utf8()..];
        let found = match c {
            '`' => until(after, "`").map(|(s, r)| (format!("<code>{}</code>", escaped(s)), r)),
            '*' if after.starts_with('*') => until(&after[1..], "**")
                .map(|(s, r)| (format!("<strong>{}</strong>", inline(s)), r)),
            '*' => until(after, "*").map(|(s, r)| (format!("<em>{}</em>", inline(s)), r)),
            '[' => until(after, "](").and_then(|(name, r)| {
                let (to, r) = until(r, ")")?;
                // A guide links to the other; the rest of the documents stay in the source.
                let page = GUIDES.iter().find(|g| to == format!("{g}.md"));
                let link = match page {
                    Some(page) => format!("<a href=\"{page}.html\">{}</a>", inline(name)),
                    None if to.starts_with("http") => {
                        format!("<a href=\"{}\">{}</a>", escaped(to), inline(name))
                    }
                    None => inline(name),
                };
                Some((link, r))
            }),
            _ => None,
        };
        match found {
            Some((html, r)) => {
                out.push_str(&html);
                rest = r;
            }
            None => {
                out.push_str(&escaped(c.encode_utf8(&mut [0; 4])));
                rest = after;
            }
        }
    }
    out
}

fn row(line: &str, cell: &str) -> String {
    let cells = line.trim().trim_matches('|').split(" | ");
    let cells: String = cells
        .map(|c| format!("<{cell}>{}</{cell}>", inline(c.trim())))
        .collect();
    format!("<tr>{cells}</tr>\n")
}

/// Where a list item's text starts, and the kind of its list.
fn item(line: &str) -> Option<(&'static str, &str)> {
    if let Some(text) = line.strip_prefix("- ") {
        return Some(("ul", text));
    }
    let (number, text) = line.split_once(". ")?;
    (!number.is_empty() && number.bytes().all(|b| b.is_ascii_digit())).then_some(("ol", text))
}

/// A paragraph, item or table ends at an empty line or where another begins.
fn body(markdown: &str) -> String {
    let mut out = String::new();
    let mut lines = markdown.lines().peekable();
    let mut list: Option<&str> = None;
    while let Some(line) = lines.next() {
        let is_item = item(line);
        if let Some(kind) = list
            && !line.is_empty()
            && is_item.map(|i| i.0) != Some(kind)
        {
            out.push_str(&format!("</{kind}>\n"));
            list = None;
        }
        if line.is_empty() {
            continue;
        }
        if line.starts_with("```") {
            let code: Vec<&str> = lines
                .by_ref()
                .take_while(|l| !l.starts_with("```"))
                .collect();
            out.push_str(&format!("<pre>{}</pre>\n", escaped(&code.join("\n"))));
        } else if line.starts_with('#') {
            let level = line.bytes().take_while(|b| *b == b'#').count();
            let text = inline(line[level..].trim());
            out.push_str(&format!("<h{level}>{text}</h{level}>\n"));
        } else if line.starts_with('|') {
            out.push_str(&format!("<table>\n{}", row(line, "th")));
            // The line of dashes.
            lines.next();
            while let Some(line) = lines.next_if(|l| l.starts_with('|')) {
                out.push_str(&row(line, "td"));
            }
            out.push_str("</table>\n");
        } else {
            let mut text = is_item.map_or(line, |i| i.1).to_string();
            let goes_on = |l: &&str| {
                !l.is_empty() && !l.starts_with(['#', '|', '`']) && item(l).is_none()
                    || l.starts_with('`') && !l.starts_with("```")
            };
            while let Some(more) = lines.next_if(|l| goes_on(l)) {
                text.push(' ');
                text.push_str(more.trim());
            }
            match is_item {
                Some((kind, _)) => {
                    if list.is_none() {
                        out.push_str(&format!("<{kind}>\n"));
                        list = Some(kind);
                    }
                    out.push_str(&format!("<li>{}</li>\n", inline(&text)));
                }
                None => out.push_str(&format!("<p>{}</p>\n", inline(&text))),
            }
        }
    }
    if let Some(kind) = list {
        out.push_str(&format!("</{kind}>\n"));
    }
    out
}

pub fn page(markdown: &str) -> String {
    let title = markdown.lines().next().unwrap_or_default();
    let title = escaped(title.trim_start_matches('#').trim());
    format!(
        "<!DOCTYPE html>\n<html lang=\"en\"><head><meta charset=\"utf-8\">\
         <meta name=\"viewport\" content=\"width=device-width\">\
         <title>{title}</title><style>{STYLE}</style></head>\n<body>\n{}</body></html>\n",
        body(markdown)
    )
}

/// Writes the pages into `to`.
pub fn write(root: &Path, to: &Path) -> Result<()> {
    std::fs::create_dir_all(to)?;
    for name in GUIDES {
        let from = root.join(format!("docs/{name}.md"));
        let text = std::fs::read_to_string(&from)
            .with_context(|| format!("cannot read {}", from.display()))?;
        std::fs::write(to.join(format!("{name}.html")), page(&text))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn our_markdown_becomes_a_page() {
        let html = page(
            "# A & B\n\nOne **bold\nline** with `a < b`.\n\n- first\n  goes on\n- second\n\n1. one\n\n\
             | X | Y |\n|---|---|\n| *a* | [guide](user-guide.md#x) [b](user-guide.md) |\n\n```sh\na && b\n```\n",
        );
        for part in [
            "<title>A &amp; B</title>",
            "<p>One <strong>bold line</strong> with <code>a &lt; b</code>.</p>",
            "<ul>\n<li>first goes on</li>\n<li>second</li>\n</ul>",
            "<ol>\n<li>one</li>\n</ol>",
            "<tr><td><em>a</em></td><td>guide <a href=\"user-guide.html\">b</a></td></tr>",
            "<pre>a &amp;&amp; b</pre>",
        ] {
            assert!(html.contains(part), "missing {part} in {html}");
        }
    }

    #[test]
    fn the_guides_leave_no_markdown_behind() {
        let root = crate::root();
        for name in GUIDES {
            let text = std::fs::read_to_string(root.join(format!("docs/{name}.md"))).unwrap();
            let html = page(&text);
            assert!(!html.contains("**") && !html.contains("](") && !html.contains("<p>|"));
            for tag in ["table", "ul", "ol", "strong", "pre"] {
                let (open, close) = (format!("<{tag}>"), format!("</{tag}>"));
                assert_eq!(html.matches(&open).count(), html.matches(&close).count());
            }
        }
    }
}
