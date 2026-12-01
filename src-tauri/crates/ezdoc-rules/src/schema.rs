//! 规则的结构描述：字段树，供前端设置面板渲染表单。
//!
//! 前端不再维护第二份 schema（原来是一套 Zod 定义 + 对 Zod 内部 API 的遍历），
//! 结构由这里唯一提供。描述是手写的：`RuleConfig` 的字段语义（哪些可省略、
//! 默认值、枚举取值、content 的额外层级）是 serde 表达不出来的。两个测试把
//! 这份手写描述钉死在 `RuleConfig` 上：
//!
//! - [`tests::leaf_paths_match_golden`]：叶子路径与 `rule-config-paths.json`
//!   完全一致（该文件同时是前后端共用的 golden）；
//! - [`tests::every_leaf_path_exists_in_the_model`]：每条路径都能在真实规则里
//!   取到值，防止描述里写出模型没有的字段。
//!
//! 改了 `RuleConfig` 就要同步改这里，否则上面的测试会挂。

use serde::Serialize;

use crate::validate::{
    ALIGNS, ENTER_STYLES, HORIZONTAL_ANCHORS, NUMBER_STYLES, PAGE_ORIENTATIONS, VERTICAL_ANCHORS,
};

/// 叶子字段的控件类型。前端按它选输入控件；`object` 之外都是叶子。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SchemaFieldType {
    String,
    Number,
    Boolean,
    Enum,
    /// CSS 长度：`0` 或 `16pt` 这类带单位的字符串。
    CssLength,
    /// CSS 颜色：hex / rgb / hsl。
    CssColor,
    /// 字重：100–900 的百位整数。
    FontWeight,
    Object,
    Array,
    Record,
    Unknown,
}

/// 一个字段（或一组字段）的描述。`path` 是点分的绝对模型路径。
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SchemaFieldDescriptor {
    pub path: String,
    pub field_type: SchemaFieldType,
    /// 模型里可以省略即为 false（可选字段或带默认值）。
    pub required: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default_value: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub enum_values: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub children: Option<Vec<SchemaFieldDescriptor>>,
    /// `content` 允许任意标题层级：未知键按 [`Self::catchall_descriptor`] 解析。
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

    /// 把 `content` 的额外层级挂成模板；模板用相对路径，前端展开时补前缀。
    fn catchall(mut self, template: SchemaFieldDescriptor) -> Self {
        self.has_catchall = Some(true);
        self.catchall_descriptor = Some(Box::new(template));
        self
    }
}

/// 拼子字段路径；`parent` 为空时就是相对路径（catchall 模板用）。
fn at(parent: &str, name: &str) -> String {
    if parent.is_empty() {
        name.to_owned()
    } else {
        format!("{parent}.{name}")
    }
}

// 控件类型别名，让下面的树读起来接近规则本身。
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

/// 字重 100–900。前端渲染成数字输入，`choices` 只是给调用方查值域用。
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

/// `content.body` / `h1`–`h4` 以及自定义层级的形状。`path` 为空时为 catchall
/// 模板，字段路径随之变成相对路径。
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
                    // null（显式不编号）也是合法值，所以是可选的字符串。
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

/// 根部的字段树（不含根节点本身），可直接交给设置面板遍历。
/// 顺序即设置面板的字段顺序。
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

    /// 前后端共用的 golden：叶子路径（非 object）的排序列表。
    const GOLDEN: &str = include_str!("../../../../src/engine/schema/test/rule-config-paths.json");
    /// 前端测试用的字段树快照（由 `ezdoc-cli schema` 生成）。
    const SCHEMA_GOLDEN: &str = include_str!("../../../../src/engine/schema/test/rule-schema.json");
    const FULL: &str = include_str!("../../../../src/engine/schema/test/rule-config-full.yaml");

    /// 深度优先收集路径；`leaves_only` 为假时连 object 一起收。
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
        // 失败说明描述与 golden 有一边忘了改：改 `RuleConfig` 时同步改
        // `rule_schema()` 与这份清单。
        assert_eq!(leaf_paths(), golden);
    }

    #[test]
    fn committed_schema_fixture_is_current() {
        let committed: serde_json::Value =
            serde_json::from_str(SCHEMA_GOLDEN).expect("fixture must be JSON");
        let actual = serde_json::to_value(rule_schema()).unwrap();
        // 失败时重新生成：
        //   cargo run -p ezdoc-cli -- schema > src/engine/schema/test/rule-schema.json
        assert_eq!(actual, committed);
    }

    #[test]
    fn every_leaf_path_exists_in_the_model() {
        // 完整 fixture 的每个叶子都有非 null 值，所以取不到就是描述写错了。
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
        // 内置规则是用户真正会加载的输入：必填叶子缺值，表单就会渲染出空控件。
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
        // 模板路径不带 `content.` 前缀：前端按实际层级键展开。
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
        // 有默认值的字段可以省略。
        assert_eq!(page["children"][0]["required"], false);
    }
}
