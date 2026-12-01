//! Internal event IR for the emitter; pulldown-cmark events never cross the rewrite layer.
//!
//! Design constraint: the variant set equals the nodes the emitter consumes plus the sugar events.

/// Kinds of inline-sugar metadata (`==title==` and `==author==`).
#[derive(Debug, Clone, PartialEq)]
#[allow(dead_code)] // Used by inline sugar once it is registered.
pub enum MetadataKind {
    Title,
    Author,
    /// An unrecognized kind (a suffix fallback, not title or author), carried verbatim.
    Other(String),
}

/// Paired tags other than sugar events; fields live on `Start` and `End` only matches identity.
#[derive(Debug, Clone, PartialEq)]
pub enum EzdocTag {
    Paragraph,
    Heading(u8),
    Strong,
    Emphasis,
    Link {
        url: String,
    },
    Image {
        url: String,
    },
    List {
        ordered: bool,
    },
    Item,
    BlockQuote,
    CodeBlock {
        lang: Option<String>,
    },
    /// Column count is filled by the rewrite layer from the first `TableRow`'s cells.
    Table {
        columns: usize,
    },
    TableRow,
    TableCell,
}

/// The event stream; text-like leaf events stand alone and the rest come in pairs.
#[derive(Debug, Clone, PartialEq)]
pub enum EzdocEvent {
    Start(EzdocTag),
    End(EzdocTag),
    /// Merged text, kept raw until the emitter escapes and softens it.
    Text(String),
    /// Inline code.
    Code(String),
    SoftBreak,
    HardBreak,
    /// A horizontal rule.
    Rule,
    /// Opens a `:::descriptor` container, which the emitter renders even with an empty rule list.
    ContainerStart {
        rules: Vec<(String, String)>,
    },
    ContainerEnd,
    /// An inline-sugar event produced by the rewrite layer.
    #[allow(dead_code)] // Used by inline sugar once it is registered.
    Metadata {
        kind: MetadataKind,
        value: String,
    },
    /// Defensive fallback for an unrecognized pulldown event, rendered as `#ezdoc-unknown`.
    Unknown(String),
}
