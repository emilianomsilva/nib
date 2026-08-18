use std::fmt;

/// A parsed document: a flat list of top-level [`Section`]s.
#[derive(Debug, Clone, Default)]
pub struct DocumentTree {
    pub sections: Vec<Section>,
}

impl DocumentTree {
    pub fn full_text(&self) -> String {
        let mut out = String::new();
        for (i, sec) in self.sections.iter().enumerate() {
            if i > 0 {
                out.push('\n');
            }
            sec.append_text(&mut out);
        }
        out
    }
}

/// A single section of a document, recursively containing its child sections.
#[derive(Debug, Clone)]
pub struct Section {
    pub number: Option<String>,
    pub title: String,
    pub level: u32,
    pub page: usize,
    pub blocks: Vec<Block>,
    pub children: Vec<Section>,
}

impl Section {
    pub const fn new(number: Option<String>, title: String, level: u32, page: usize) -> Self {
        Self {
            number,
            title,
            level,
            page,
            blocks: Vec::new(),
            children: Vec::new(),
        }
    }

    pub fn append_text(&self, out: &mut String) {
        if !out.is_empty() {
            out.push('\n');
        }
        let hashes = "#".repeat(self.level.min(6) as usize);
        let heading = match &self.number {
            Some(n) => format!("{hashes} {n} {}", self.title),
            None => format!("{hashes} {}", self.title),
        };
        out.push_str(&heading);
        for b in &self.blocks {
            out.push('\n');
            b.append_text(out);
        }
        for c in &self.children {
            c.append_text(out);
        }
    }

    pub fn heading_path(&self, ancestors: &[&Section]) -> String {
        let mut parts: Vec<String> = Vec::with_capacity(ancestors.len() + 1);
        for anc in ancestors {
            parts.push(anc.heading_label());
        }
        parts.push(self.heading_label());
        parts.join(" / ")
    }

    pub fn heading_label(&self) -> String {
        match &self.number {
            Some(n) => format!("{n} {}", self.title),
            None => self.title.clone(),
        }
    }
}

/// A content block inside a section.
#[derive(Debug, Clone)]
pub enum Block {
    Paragraph(String),
    List(Vec<String>),
    Table(Table),
    TocEntry(TocEntry),
}

impl Block {
    pub fn append_text(&self, out: &mut String) {
        match self {
            Block::Paragraph(s) => out.push_str(s),
            Block::List(items) => {
                for (i, item) in items.iter().enumerate() {
                    if i > 0 {
                        out.push('\n');
                    }
                    out.push('\u{2022}');
                    out.push(' ');
                    out.push_str(item);
                }
            }
            Block::Table(t) => t.append_text(out),
            Block::TocEntry(e) => {
                out.push_str(&e.title);
                if let Some(p) = e.page_number {
                    use std::fmt::Write as _;
                    let _ = write!(out, " ... p.{p}");
                }
            }
        }
    }

    pub fn text(&self) -> String {
        let mut out = String::new();
        self.append_text(&mut out);
        out
    }
}

/// A table block: a 2-D grid of cell strings plus an optional caption.
#[derive(Debug, Clone, Default)]
pub struct Table {
    pub rows: Vec<Vec<String>>,
    pub caption: Option<String>,
}

impl Table {
    pub fn append_text(&self, out: &mut String) {
        if let Some(c) = &self.caption {
            out.push_str(c);
            out.push('\n');
        }
        for (i, row) in self.rows.iter().enumerate() {
            if i > 0 {
                out.push('\n');
            }
            out.push_str(&row.join(" | "));
        }
    }
}

/// A single table-of-contents entry.
#[derive(Debug, Clone, Default)]
pub struct TocEntry {
    pub title: String,
    pub page_number: Option<usize>,
}

impl fmt::Display for TocEntry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.page_number {
            Some(p) => write!(f, "{} ... p.{p}", self.title),
            None => write!(f, "{}", self.title),
        }
    }
}
