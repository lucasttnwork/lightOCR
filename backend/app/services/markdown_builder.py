"""
markdown_builder.py — Build YAML frontmatter + page sections with --- separators.
"""

from pathlib import Path


def build_frontmatter(source_name: str, page_count: int, model: str = "LightOnOCR-2-1B-IQ4_XS") -> str:
    """Build YAML frontmatter block."""
    return (
        f"---\n"
        f"source: {source_name}\n"
        f"pages: {page_count}\n"
        f"model: {model}\n"
        f"---\n\n"
    )


def build_page_section(page_number: int, text: str) -> str:
    """Build a single page section with comment marker."""
    return f"<!-- page {page_number} -->\n\n{text}"


def build_page_error_section(page_number: int, error: str) -> str:
    """Build an error section for a page that failed OCR."""
    return f"<!-- page {page_number} -->\n\n> Error processing page {page_number}:\n> {error}"


def build_markdown(
    source_name: str,
    page_count: int,
    sections: list[str],
    model: str = "LightOnOCR-2-1B-IQ4_XS",
) -> str:
    """Combine frontmatter and page sections into final markdown."""
    header = build_frontmatter(source_name, page_count, model)
    body = "\n\n---\n\n".join(sections)
    return header + body


def write_markdown(
    output_path: Path,
    source_name: str,
    page_count: int,
    sections: list[str],
    model: str = "LightOnOCR-2-1B-IQ4_XS",
) -> None:
    """Build and write markdown to file."""
    content = build_markdown(source_name, page_count, sections, model)
    output_path.write_text(content, encoding="utf-8")
