//! Structural description of a rule as a field tree for the frontend settings form.
//!
//! Hand-written since serde cannot express optionality, defaults, enums or extra levels.
//! Two tests pin it to `RuleConfig`:
//!
//! - [`tests::leaf_paths_match_golden`]: leaf paths match the frontend's `rule-config-paths.json`.
//! - [`tests::every_leaf_path_exists_in_the_model`]: every path resolves in a real rule.
//!
//! Changing `RuleConfig` requires updating this description or those tests fail.

use serde::Serialize;

use crate::validate::{
    ALIGNS, ENTER_STYLES, HORIZONTAL_ANCHORS, NUMBER_STYLES, PAGE_ORIENTATIONS, VERTICAL_ANCHORS,
};

/// Control type for a leaf field; everything except `object` is a leaf.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SchemaFieldType {
    String,
    Number,
    Boolean,
    Enum,
    /// CSS length: `0` or a unit-bearing string such as `16pt`.
    CssLength,
    /// CSS color: hex, `rgb` or `hsl`.
    CssColor,
    /// Font weight: one of the hundreds from 100 to 900.
    FontWeight,
    Object,
    Array,
    Record,
    Unknown,
}

/// Description of one field or group of fields; `path` is the dotted absolute model path.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SchemaFieldDescriptor {
    pub path: String,
    pub field_type: SchemaFieldType,
    /// False when the model may omit this field, either optional or defaulted.
    pub required: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default_value: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub enum_values: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub children: Option<Vec<SchemaFieldDescriptor>>,
    /// Whether `content` accepts arbitrary heading levels, parsed by [`Self::catchall_descriptor`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub has_catchall: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub catchall_descriptor: Option<Box<SchemaFieldDescriptor>>,
}

impl SchemaFieldDescriptor {
    fn new(path: &str, field_type: SchemaFieldType) -> Self {
        Self {
            path: path.to_owned(),
            field_type,
            required: true,
            default_value: None,
            enum_values: None,
            children: None,
            has_catchall: None,
            catchall_descriptor: None,
        }
    }

    fn optional(mut self) -> Self {
        self.required = false;
        self
    }

    fn default(self, value: serde_json::Value) -> Self {
        Self {
            required: false,
            default_value: Some(value),
            ..self
        }
    }

    fn choices(mut self, values: &[&str]) -> Self {
        self.enum_values = Some(values.iter().map(|v| (*v).to_owned()).collect());
        self
    }

    fn children(mut self, children: Vec<SchemaFieldDescriptor>) -> Self {
        self.children = Some(children);
        self
    }

    /// Attaches the template for extra `content` levels; the frontend adds the level prefix.
    fn catchall(mut self, template: SchemaFieldDescriptor) -> Self {
        self.has_catchall = Some(true);
        self.catchall_descriptor = Some(Box::new(template));
        self
    }
}

/// Joins a child field path; an empty `parent` yields a relative path for catchall templates.
fn at(parent: &str, name: &str) -> String {
    if parent.is_empty() {
        name.to_owned()
    } else {
        format!("{parent}.{name}")
    }
}

// Control-type aliases that keep the tree below close to the rule itself.
fn string(path: &str) -> SchemaFieldDescriptor {
    SchemaFieldDescriptor::new(path, SchemaFieldType::String)
}
fn number(path: &str) -> SchemaFieldDescriptor {
    SchemaFieldDescriptor::new(path, SchemaFieldType::Number)
}
fn boolean(path: &str) -> SchemaFieldDescriptor {
    SchemaFieldDescriptor::new(path, SchemaFieldType::Boolean)
}
fn object(path: &str, children: Vec<SchemaFieldDescriptor>) -> SchemaFieldDescriptor {
    SchemaFieldDescriptor::new(path, SchemaFieldType::Object).children(children)
}
fn css_length(path: &str) -> SchemaFieldDescriptor {
    SchemaFieldDescriptor::new(path, SchemaFieldType::CssLength)
}
fn css_color(path: &str) -> SchemaFieldDescriptor {
    SchemaFieldDescriptor::new(path, SchemaFieldType::CssColor)
}
fn enumerated(path: &str, values: &[&str]) -> SchemaFieldDescriptor {
    SchemaFieldDescriptor::new(path, SchemaFieldType::Enum).choices(values)
}
fn record(path: &str) -> SchemaFieldDescriptor {
    SchemaFieldDescriptor::new(path, SchemaFieldType::Record)
}
fn font_weight(path: &str) -> SchemaFieldDescriptor {
    SchemaFieldDescriptor::new(path, SchemaFieldType::FontWeight).choices(&FONT_WEIGHTS)
}

/// Font weights 100–900; the frontend renders a number input and `choices` only exposes the domain.
const FONT_WEIGHTS: [&str; 9] = [
    "100", "200", "300", "400", "500", "600", "700", "800", "900",
];

fn font_config(path: &str) -> SchemaFieldDescriptor {
    object(
        path,
        vec![
            string(&at(path, "latinFamily")),
            string(&at(path, "cjkFamily")),
            string(&at(path, "cnQuoteFamily")).optional(),
            string(&at(path, "cnBookTitleFamily")).optional(),
        ],
    )
}

/// Shape of body and heading items; an empty `path` marks the catchall template.
fn content_item(path: &str) -> SchemaFieldDescriptor {
    object(
        path,
        vec![
            font_config(&at(path, "fonts")),
            object(
                &at(path, "style"),
                vec![
                    css_length(&at(path, "style.size")),
                    font_weight(&at(path, "style.weight")),
                    object(
                        &at(path, "style.colors"),
                        vec![
                            css_color(&at(path, "style.colors.text")),
                            css_color(&at(path, "style.colors.background")),
                        ],
                    ),
                    // `null` suppresses numbering explicitly, so the field is an optional string.
                    string(&at(path, "style.index")).optional(),
                ],
            ),
            object(
                &at(path, "paragraph"),
                vec![
                    enumerated(&at(path, "paragraph.align"), &ALIGNS),
                    css_length(&at(path, "paragraph.indent")),
                    object(
                        &at(path, "paragraph.spacing"),
                        vec![
                            css_length(&at(path, "paragraph.spacing.lineHeight")),
                            css_length(&at(path, "paragraph.spacing.before")),
                            css_length(&at(path, "paragraph.spacing.after")),
                        ],
                    ),
                    number(&at(path, "paragraph.charsPerLine")).optional(),
                ],
            ),
        ],
    )
}

/// Field tree from the root, excluding the root node, in the settings panel's field order.
pub fn rule_schema() -> Vec<SchemaFieldDescriptor> {
    vec![
        string("name"),
        string("version"),
        string("description").optional(),
        object(
            "content",
            ["body", "h1", "h2", "h3", "h4"]
                .iter()
                .map(|level| content_item(&at("content", level)))
                .collect(),
        )
        .catchall(content_item("")),
        object(
            "page",
            vec![
                enumerated(&at("page", "orientation"), &PAGE_ORIENTATIONS)
                    .default(serde_json::json!("portrait")),
                object(
                    &at("page", "dimensions"),
                    vec![
                        css_length(&at("page", "dimensions.width")),
                        css_length(&at("page", "dimensions.height")),
                    ],
                ),
                object(
                    &at("page", "margins"),
                    ["top", "right", "bottom", "left"]
                        .iter()
                        .map(|side| css_length(&at("page.margins", side)))
                        .collect(),
                ),
            ],
        ),
        object(
            "pagination",
            vec![
                boolean(&at("pagination", "enabled")),
                string(&at("pagination", "format")),
                enumerated(&at("pagination", "numberStyle"), &NUMBER_STYLES).optional(),
                object(
                    &at("pagination", "style"),
                    vec![
                        font_config(&at("pagination", "style.fonts")),
                        css_length(&at("pagination", "style.size")),
                        font_weight(&at("pagination", "style.weight")),
                        object(
                            &at("pagination", "style.colors"),
                            vec![css_color(&at("pagination", "style.colors.text"))],
                        ),
                    ],
                ),
                object(
                    &at("pagination", "position"),
                    vec![
                        object(
                            &at("pagination", "position.vertical"),
                            vec![
                                enumerated(
                                    &at("pagination", "position.vertical.anchor"),
                                    &VERTICAL_ANCHORS,
                                ),
                                css_length(&at("pagination", "position.vertical.offset")),
                            ],
                        ),
                        object(
                            &at("pagination", "position.horizontal"),
                            vec![
                                enumerated(
                                    &at("pagination", "position.horizontal.anchor"),
                                    &HORIZONTAL_ANCHORS,
                                ),
                                css_length(&at("pagination", "position.horizontal.offset")),
                            ],
                        ),
                    ],
                ),
            ],
        )
        .optional(),
        object(
            "parser",
            vec![
                boolean(&at("parser", "html")).default(serde_json::json!(false)),
                enumerated(&at("parser", "enterStyle"), &ENTER_STYLES)
                    .default(serde_json::json!("paragraph")),
                boolean(&at("parser", "linkify")).default(serde_json::json!(true)),
                boolean(&at("parser", "typographer")).default(serde_json::json!(true)),
                boolean(&at("parser", "headingNumbering")).default(serde_json::json!(false)),
                SchemaFieldDescriptor::new(&at("parser", "disabledSyntax"), SchemaFieldType::Array)
                    .default(serde_json::json!([])),
                record(&at("parser", "localStyleAliases")).default(serde_json::json!({})),
                record(&at("parser", "headingStyles")).optional(),
            ],
        ),
        object(
            "editor",
            vec![
                number(&at("editor", "fontSize")).default(serde_json::json!(18)),
                string(&at("editor", "fontFamily")).optional(),
                boolean(&at("editor", "lineNumbers")).default(serde_json::json!(true)),
                boolean(&at("editor", "wordWrap")).default(serde_json::json!(true)),
                number(&at("editor", "tabSize")).default(serde_json::json!(2)),
            ],
        )
        .optional(),
        object(
            "preview",
            vec![number(&at("preview", "zoom")).default(serde_json::json!(100))],
        )
        .optional(),
        object(
            "autoSave",
            vec![
                boolean(&at("autoSave", "enabled")).default(serde_json::json!(true)),
                number(&at("autoSave", "interval")).default(serde_json::json!(30000)),
            ],
        )
        .optional(),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::builtin::builtin_rules;
    use crate::rule::RuleConfig;

    /// Golden shared with the frontend: the sorted list of leaf (non-object) paths.
    const GOLDEN: &str = include_str!("../../../../src/engine/schema/test/rule-config-paths.json");
    /// Field-tree snapshot for frontend tests, generated by `ezdoc-cli schema`.
    const SCHEMA_GOLDEN: &str = include_str!("../../../../src/engine/schema/test/rule-schema.json");
    const FULL: &str = include_str!("../../../../src/engine/schema/test/rule-config-full.yaml");

    /// Collects paths depth-first; when `leaves_only` is false, objects are included too.
    fn collect(nodes: &[SchemaFieldDescriptor], leaves_only: bool, out: &mut Vec<String>) {
        for node in nodes {
            let is_object = node.field_type == SchemaFieldType::Object;
            if !leaves_only || !is_object {
                out.push(node.path.clone());
            }
            if let Some(children) = &node.children {
                collect(children, leaves_only, out);
            }
        }
    }

    fn leaf_paths() -> Vec<String> {
        let mut paths = Vec::new();
        collect(&rule_schema(), true, &mut paths);
        paths.sort();
        paths
    }

    fn required_paths() -> Vec<String> {
        fn walk(nodes: &[SchemaFieldDescriptor], out: &mut Vec<String>) {
            for node in nodes {
                if node.required {
                    out.push(node.path.clone());
                }
                if let Some(children) = &node.children {
                    walk(children, out);
                }
            }
        }
        let mut paths = Vec::new();
        walk(&rule_schema(), &mut paths);
        paths
    }

    fn lookup<'a>(value: &'a serde_json::Value, path: &str) -> Option<&'a serde_json::Value> {
        let mut cursor = value;
        for segment in path.split('.') {
            cursor = cursor.get(segment)?;
        }
        Some(cursor)
    }

    #[test]
    fn leaf_paths_match_golden() {
        let golden: Vec<String> = serde_json::from_str(GOLDEN).expect("golden must be JSON");
        // A failure means the description and golden drifted; update `rule_schema()` and the list.
        assert_eq!(leaf_paths(), golden);
    }

    #[test]
    fn committed_schema_fixture_is_current() {
        let committed: serde_json::Value =
            serde_json::from_str(SCHEMA_GOLDEN).expect("fixture must be JSON");
        let actual = serde_json::to_value(rule_schema()).unwrap();
        // Regenerate on failure:
        //   cargo run -p ezdoc-cli -- schema > src/engine/schema/test/rule-schema.json
        assert_eq!(actual, committed);
    }

    #[test]
    fn every_leaf_path_exists_in_the_model() {
        // Every leaf is non-null in the full fixture, so a miss means a wrong path.
        let rule: RuleConfig = serde_yaml::from_str(FULL).unwrap();
        let value = serde_json::to_value(&rule).unwrap();
        for path in leaf_paths() {
            let found = lookup(&value, &path)
                .unwrap_or_else(|| panic!("{path}: the model has no such field"));
            assert!(!found.is_null(), "{path} is null in the full fixture");
        }
    }

    #[test]
    fn required_leaves_are_present_in_builtin_rules() {
        // Built-in rules are real user input: a missing required leaf renders an empty control.
        for builtin in builtin_rules() {
            let value = serde_json::to_value(&builtin.rule).unwrap();
            for path in required_paths() {
                let found = lookup(&value, &path)
                    .unwrap_or_else(|| panic!("{}: required leaf `{path}` missing", builtin.id));
                assert!(!found.is_null(), "{}: `{path}` is null", builtin.id);
            }
        }
    }

    #[test]
    fn content_has_a_relative_catchall_template() {
        let content = rule_schema()
            .into_iter()
            .find(|d| d.path == "content")
            .unwrap();
        assert_eq!(content.has_catchall, Some(true));
        let template = content.catchall_descriptor.unwrap();
        // The template path omits the `content.` prefix; the frontend expands by level key.
        assert_eq!(template.path, "");
        let mut paths = Vec::new();
        collect(std::slice::from_ref(&template), true, &mut paths);
        assert!(paths.contains(&"fonts.cjkFamily".to_owned()), "{paths:?}");
        assert!(
            paths.contains(&"paragraph.spacing.lineHeight".to_owned()),
            "{paths:?}"
        );
    }

    #[test]
    fn serializes_with_camel_case_field_names() {
        let value = serde_json::to_value(rule_schema()).unwrap();
        let content = value
            .as_array()
            .unwrap()
            .iter()
            .find(|d| d["path"] == "content")
            .unwrap();
        assert_eq!(content["fieldType"], "object");
        assert_eq!(content["hasCatchall"], true);
        let chars = content["children"][0]["children"][2]["children"][3].clone();
        assert_eq!(chars["path"], "content.body.paragraph.charsPerLine");
        assert_eq!(chars["fieldType"], "number");
        assert_eq!(chars["required"], false);
    }

    #[test]
    fn enums_carry_their_value_domain() {
        let value = serde_json::to_value(rule_schema()).unwrap();
        let page = value
            .as_array()
            .unwrap()
            .iter()
            .find(|d| d["path"] == "page")
            .unwrap();
        assert_eq!(
            page["children"][0]["enumValues"],
            serde_json::json!(PAGE_ORIENTATIONS)
        );
        assert_eq!(
            page["children"][0]["defaultValue"],
            serde_json::json!("portrait")
        );
        // A field with a default value may be omitted.
        assert_eq!(page["children"][0]["required"], false);
    }
}
