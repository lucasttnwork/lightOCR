//! markdown_builder — Build YAML frontmatter + page sections with --- separators.

use std::path::Path;

/// Build YAML frontmatter block.
pub fn build_frontmatter(source_name: &str, page_count: usize, model: &str) -> String {
    format!(
        "---\nsource: {}\npages: {}\nmodel: {}\n---\n\n",
        source_name, page_count, model
    )
}

/// Build a single page section with comment marker.
pub fn build_page_section(page_number: usize, text: &str) -> String {
    format!("<!-- page {} -->\n\n{}", page_number, text)
}

/// Build an error section for a page that failed OCR.
pub fn build_page_error_section(page_number: usize, error: &str) -> String {
    format!(
        "<!-- page {} -->\n\n> Error processing page {}:\n> {}",
        page_number, page_number, error
    )
}

/// Combine frontmatter and page sections into final markdown.
pub fn build_markdown(
    source_name: &str,
    page_count: usize,
    sections: &[String],
    model: &str,
) -> String {
    let header = build_frontmatter(source_name, page_count, model);
    let body = sections.join("\n\n---\n\n");
    format!("{}{}", header, body)
}

/// Build and write markdown to file.
pub fn write_markdown(
    output_path: &Path,
    source_name: &str,
    page_count: usize,
    sections: &[String],
    model: &str,
) -> std::io::Result<()> {
    let content = build_markdown(source_name, page_count, sections, model);
    std::fs::write(output_path, content)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_build_frontmatter() {
        let fm = build_frontmatter("test.pdf", 3, "LightOnOCR-2-1B-IQ4_XS");
        assert!(fm.starts_with("---\n"));
        assert!(fm.contains("source: test.pdf"));
        assert!(fm.contains("pages: 3"));
        assert!(fm.contains("model: LightOnOCR-2-1B-IQ4_XS"));
        assert!(fm.ends_with("---\n\n"));
    }

    #[test]
    fn test_build_page_section() {
        let section = build_page_section(1, "Hello world");
        assert_eq!(section, "<!-- page 1 -->\n\nHello world");
    }

    #[test]
    fn test_build_page_section_multiline() {
        let section = build_page_section(5, "Line one\nLine two\nLine three");
        assert!(section.starts_with("<!-- page 5 -->"));
        assert!(section.contains("Line one\nLine two\nLine three"));
    }

    #[test]
    fn test_build_page_error_section() {
        let section = build_page_error_section(2, "OCR failed");
        assert!(section.contains("<!-- page 2 -->"));
        assert!(section.contains("> Error processing page 2:"));
        assert!(section.contains("> OCR failed"));
    }

    #[test]
    fn test_build_markdown_single_page() {
        let sections = vec![build_page_section(1, "Page 1 text")];
        let md = build_markdown("doc.pdf", 1, &sections, "model");
        assert!(md.starts_with("---\n"));
        assert!(md.contains("source: doc.pdf"));
        assert!(md.contains("pages: 1"));
        assert!(md.contains("<!-- page 1 -->"));
        assert!(md.contains("Page 1 text"));
        // Single page should have no separator
        assert!(!md.contains("\n\n---\n\n<!-- page"));
    }

    #[test]
    fn test_build_markdown_multiple_pages() {
        let sections = vec![
            build_page_section(1, "Page 1 text"),
            build_page_section(2, "Page 2 text"),
        ];
        let md = build_markdown("doc.pdf", 2, &sections, "model");
        assert!(md.contains("source: doc.pdf"));
        assert!(md.contains("pages: 2"));
        assert!(md.contains("<!-- page 1 -->"));
        assert!(md.contains("\n\n---\n\n<!-- page 2 -->"));
        assert!(md.contains("Page 2 text"));
    }

    #[test]
    fn test_build_markdown_with_error_page() {
        let sections = vec![
            build_page_section(1, "Good page"),
            build_page_error_section(2, "Processing timeout"),
        ];
        let md = build_markdown("scan.pdf", 2, &sections, "model");
        assert!(md.contains("Good page"));
        assert!(md.contains("> Error processing page 2:"));
        assert!(md.contains("> Processing timeout"));
    }

    #[test]
    fn test_write_markdown() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("output.md");
        let sections = vec![
            build_page_section(1, "Content here"),
        ];
        write_markdown(&path, "file.pdf", 1, &sections, "TestModel").unwrap();
        assert!(path.exists());
        let content = std::fs::read_to_string(&path).unwrap();
        assert!(content.contains("source: file.pdf"));
        assert!(content.contains("Content here"));
    }
}
