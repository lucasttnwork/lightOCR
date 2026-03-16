//! docx_builder — Convert Markdown to DOCX via HTML intermediary.
//!
//! Pipeline: Markdown → HTML (comrak) → parse HTML (scraper) → generate DOCX (docx-rs).

use std::path::Path;

use comrak::{markdown_to_html, Options};
use docx_rs::*;
use scraper::{Html, Node};

#[derive(Debug, thiserror::Error)]
pub enum DocxError {
    #[error("Failed to generate DOCX: {0}")]
    Generation(String),
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
}

/// Heading font sizes in half-points (docx-rs uses half-points).
/// h1 = 32pt = 64hp, h2 = 26pt = 52hp, ..., h6 = 13pt = 26hp.
const HEADING_SIZES: [usize; 6] = [64, 52, 44, 36, 30, 26];
const MONOSPACE_FONT: &str = "Courier New";

/// Convert markdown content to a DOCX file.
pub fn markdown_to_docx(markdown: &str, output_path: &Path) -> Result<(), DocxError> {
    let mut options = Options::default();
    options.extension.table = true;
    options.extension.strikethrough = true;
    options.render.unsafe_ = true;

    let html = markdown_to_html(markdown, &options);

    let docx = build_docx_from_html(&html)?;

    let file = std::fs::File::create(output_path)?;
    docx.build()
        .pack(file)
        .map_err(|e| DocxError::Generation(e.to_string()))?;

    Ok(())
}

/// Strip YAML frontmatter (--- ... ---) from markdown before conversion.
pub fn strip_frontmatter(markdown: &str) -> &str {
    if !markdown.starts_with("---") {
        return markdown;
    }
    // Find the closing ---
    if let Some(end) = markdown[3..].find("\n---") {
        let after = end + 3 + 4; // skip past "\n---"
        if after < markdown.len() {
            return markdown[after..].trim_start_matches('\n');
        }
    }
    markdown
}

/// Build a Docx from parsed HTML content.
fn build_docx_from_html(html: &str) -> Result<Docx, DocxError> {
    let document = Html::parse_document(html);
    let mut docx = Docx::new();

    // Walk top-level body children
    let body_sel = scraper::Selector::parse("body").unwrap();
    let body = match document.select(&body_sel).next() {
        Some(b) => b,
        None => return Ok(docx),
    };

    for child in body.children() {
        match child.value() {
            Node::Element(el) => {
                let element_ref = scraper::ElementRef::wrap(child).unwrap();
                match el.name() {
                    "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                        let level = el.name().as_bytes()[1] - b'1';
                        let size = HEADING_SIZES[level as usize];
                        let para = build_heading_paragraph(&element_ref, size);
                        docx = docx.add_paragraph(para);
                    }
                    "p" => {
                        let para = build_paragraph(&element_ref);
                        docx = docx.add_paragraph(para);
                    }
                    "ul" => {
                        let paras = build_list(&element_ref, false);
                        for p in paras {
                            docx = docx.add_paragraph(p);
                        }
                    }
                    "ol" => {
                        let paras = build_list(&element_ref, true);
                        for p in paras {
                            docx = docx.add_paragraph(p);
                        }
                    }
                    "table" => {
                        let table = build_table(&element_ref);
                        docx = docx.add_table(table);
                    }
                    "hr" => {
                        // Insert a page break
                        let para = Paragraph::new()
                            .add_run(Run::new().add_break(BreakType::Page));
                        docx = docx.add_paragraph(para);
                    }
                    "pre" => {
                        // Code blocks: <pre><code>...</code></pre>
                        let text = element_ref.text().collect::<String>();
                        let para = Paragraph::new().add_run(
                            Run::new()
                                .add_text(text)
                                .fonts(RunFonts::new().ascii(MONOSPACE_FONT))
                                .size(20), // 10pt
                        );
                        docx = docx.add_paragraph(para);
                    }
                    "blockquote" => {
                        let text = element_ref.text().collect::<String>();
                        let para = Paragraph::new()
                            .indent(Some(720), None, None, None) // 0.5 inch indent
                            .add_run(Run::new().add_text(text).italic());
                        docx = docx.add_paragraph(para);
                    }
                    _ => {
                        // Fallback: extract text as plain paragraph
                        let text = element_ref.text().collect::<String>();
                        if !text.trim().is_empty() {
                            let para =
                                Paragraph::new().add_run(Run::new().add_text(text));
                            docx = docx.add_paragraph(para);
                        }
                    }
                }
            }
            Node::Text(t) => {
                let text = t.text.trim();
                if !text.is_empty() {
                    let para =
                        Paragraph::new().add_run(Run::new().add_text(text.to_string()));
                    docx = docx.add_paragraph(para);
                }
            }
            _ => {}
        }
    }

    Ok(docx)
}

/// Build a heading paragraph with bold text at the given size (half-points).
fn build_heading_paragraph(element: &scraper::ElementRef, size: usize) -> Paragraph {
    let mut para = Paragraph::new();
    para = collect_inline_runs(element, para, Some(size), true, false);
    para
}

/// Build a normal paragraph from an element, handling inline formatting.
fn build_paragraph(element: &scraper::ElementRef) -> Paragraph {
    let mut para = Paragraph::new();
    para = collect_inline_runs(element, para, None, false, false);
    para
}

/// Recursively collect inline runs from an element's children,
/// applying bold/italic/code formatting based on parent tags.
fn collect_inline_runs(
    element: &scraper::ElementRef,
    mut para: Paragraph,
    size: Option<usize>,
    bold: bool,
    italic: bool,
) -> Paragraph {
    for child in element.children() {
        match child.value() {
            Node::Text(t) => {
                let text = &t.text;
                if !text.is_empty() {
                    let mut run = Run::new().add_text(text.to_string());
                    if bold {
                        run = run.bold();
                    }
                    if italic {
                        run = run.italic();
                    }
                    if let Some(s) = size {
                        run = run.size(s);
                    }
                    para = para.add_run(run);
                }
            }
            Node::Element(el) => {
                if let Some(child_ref) = scraper::ElementRef::wrap(child) {
                    match el.name() {
                        "strong" | "b" => {
                            para = collect_inline_runs(&child_ref, para, size, true, italic);
                        }
                        "em" | "i" => {
                            para = collect_inline_runs(&child_ref, para, size, bold, true);
                        }
                        "code" => {
                            let text = child_ref.text().collect::<String>();
                            let mut run = Run::new()
                                .add_text(text)
                                .fonts(RunFonts::new().ascii(MONOSPACE_FONT));
                            if bold {
                                run = run.bold();
                            }
                            if italic {
                                run = run.italic();
                            }
                            if let Some(s) = size {
                                run = run.size(s);
                            }
                            para = para.add_run(run);
                        }
                        "br" => {
                            para = para.add_run(
                                Run::new().add_break(BreakType::TextWrapping),
                            );
                        }
                        "a" => {
                            // Links: render as underlined text (no hyperlink in docx-rs basic API)
                            let text = child_ref.text().collect::<String>();
                            let mut run = Run::new().add_text(text).underline("single");
                            if bold {
                                run = run.bold();
                            }
                            if italic {
                                run = run.italic();
                            }
                            if let Some(s) = size {
                                run = run.size(s);
                            }
                            para = para.add_run(run);
                        }
                        _ => {
                            // Recurse for unknown inline elements
                            para = collect_inline_runs(&child_ref, para, size, bold, italic);
                        }
                    }
                }
            }
            _ => {}
        }
    }
    para
}

/// Build list item paragraphs from <ul> or <ol>.
fn build_list(element: &scraper::ElementRef, ordered: bool) -> Vec<Paragraph> {
    let mut paragraphs = Vec::new();
    let li_sel = scraper::Selector::parse("li").unwrap();

    for (i, li) in element.select(&li_sel).enumerate() {
        let text = li.text().collect::<String>();
        let prefix = if ordered {
            format!("{}. ", i + 1)
        } else {
            "\u{2022} ".to_string() // bullet character
        };
        let para = Paragraph::new()
            .indent(Some(720), None, None, None) // 0.5 inch indent
            .add_run(Run::new().add_text(format!("{}{}", prefix, text.trim())));
        paragraphs.push(para);
    }

    paragraphs
}

/// Build a Table from an HTML <table> element.
fn build_table(element: &scraper::ElementRef) -> Table {
    let tr_sel = scraper::Selector::parse("tr").unwrap();
    let th_sel = scraper::Selector::parse("th").unwrap();
    let td_sel = scraper::Selector::parse("td").unwrap();

    let mut rows = Vec::new();

    for tr in element.select(&tr_sel) {
        let mut cells = Vec::new();

        // Collect <th> cells
        for th in tr.select(&th_sel) {
            let text = th.text().collect::<String>();
            let cell = TableCell::new().add_paragraph(
                Paragraph::new().add_run(Run::new().add_text(text).bold()),
            );
            cells.push(cell);
        }

        // Collect <td> cells
        for td in tr.select(&td_sel) {
            let text = td.text().collect::<String>();
            let cell = TableCell::new()
                .add_paragraph(Paragraph::new().add_run(Run::new().add_text(text)));
            cells.push(cell);
        }

        if !cells.is_empty() {
            rows.push(TableRow::new(cells));
        }
    }

    Table::new(rows)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_markdown_to_docx_basic() {
        let md = "# Hello\n\nThis is a test.";
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("test.docx");
        markdown_to_docx(md, &path).unwrap();
        assert!(path.exists());
        assert!(path.metadata().unwrap().len() > 0);
    }

    #[test]
    fn test_markdown_to_docx_with_formatting() {
        let md = "## Title\n\nSome **bold** and *italic* text.\n\n`code here`\n";
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("formatted.docx");
        markdown_to_docx(md, &path).unwrap();
        assert!(path.exists());
        assert!(path.metadata().unwrap().len() > 0);
    }

    #[test]
    fn test_markdown_to_docx_with_table() {
        let md = "| A | B |\n|---|---|\n| 1 | 2 |\n| 3 | 4 |\n";
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("table.docx");
        markdown_to_docx(md, &path).unwrap();
        assert!(path.exists());
        assert!(path.metadata().unwrap().len() > 0);
    }

    #[test]
    fn test_markdown_to_docx_with_lists() {
        let md = "- item one\n- item two\n- item three\n\n1. first\n2. second\n";
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("lists.docx");
        markdown_to_docx(md, &path).unwrap();
        assert!(path.exists());
    }

    #[test]
    fn test_markdown_to_docx_with_code_block() {
        let md = "```\nfn main() {\n    println!(\"hello\");\n}\n```\n";
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("code.docx");
        markdown_to_docx(md, &path).unwrap();
        assert!(path.exists());
    }

    #[test]
    fn test_markdown_to_docx_with_hr() {
        let md = "Page one\n\n---\n\nPage two\n";
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("hr.docx");
        markdown_to_docx(md, &path).unwrap();
        assert!(path.exists());
    }

    #[test]
    fn test_strip_frontmatter() {
        let md = "---\nsource: test.pdf\npages: 3\nmodel: M\n---\n\n# Content";
        let stripped = strip_frontmatter(md);
        assert_eq!(stripped, "# Content");
    }

    #[test]
    fn test_strip_frontmatter_no_frontmatter() {
        let md = "# Just a heading\n\nSome text.";
        let stripped = strip_frontmatter(md);
        assert_eq!(stripped, md);
    }

    #[test]
    fn test_markdown_to_docx_empty() {
        let md = "";
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("empty.docx");
        markdown_to_docx(md, &path).unwrap();
        assert!(path.exists());
    }

    #[test]
    fn test_markdown_to_docx_blockquote() {
        let md = "> This is a quote\n\nNormal text.\n";
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("quote.docx");
        markdown_to_docx(md, &path).unwrap();
        assert!(path.exists());
    }
}
