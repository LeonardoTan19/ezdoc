//! 页码模板里的四则运算表达式 → Typst 表达式。安全边界（spec §9）自行
//! tokenize，只放行四个已知标识符；TS 侧宽松正则仅作表单即时反馈，不作为边界。

use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExprError {
    UnknownIdentifier(String),
    IllegalCharacter(char),
    UnbalancedParens,
}

impl fmt::Display for ExprError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownIdentifier(name) => write!(f, "identifier not allowed: {name}"),
            Self::IllegalCharacter(c) => write!(f, "character not allowed: {c:?}"),
            Self::UnbalancedParens => f.write_str("unbalanced parentheses"),
        }
    }
}

impl std::error::Error for ExprError {}

fn substitute(identifier: &str) -> Option<&'static str> {
    match identifier {
        "currentPage" | "CurrentPage" => Some("here().page()"),
        "totalPage" | "TotalPage" => Some("counter(page).final().first()"),
        _ => None,
    }
}

pub fn compile_page_expression(source: &str) -> Result<String, ExprError> {
    let mut out = String::with_capacity(source.len() + 32);
    let mut depth: i32 = 0;
    let chars: Vec<char> = source.chars().collect();
    let mut i = 0;

    while i < chars.len() {
        let c = chars[i];

        if c.is_ascii_alphabetic() || c == '_' {
            let start = i;
            while i < chars.len() && (chars[i].is_ascii_alphanumeric() || chars[i] == '_') {
                i += 1;
            }
            let word: String = chars[start..i].iter().collect();
            let replacement =
                substitute(&word).ok_or(ExprError::UnknownIdentifier(word.clone()))?;
            out.push_str(replacement);
            continue;
        }

        match c {
            '0'..='9' | '.' => out.push(c),
            '+' | '-' | '*' | '/' => out.push(c),
            ' ' | '\t' => out.push(' '),
            '(' => {
                depth += 1;
                out.push(c);
            }
            ')' => {
                depth -= 1;
                if depth < 0 {
                    return Err(ExprError::UnbalancedParens);
                }
                out.push(c);
            }
            other => return Err(ExprError::IllegalCharacter(other)),
        }
        i += 1;
    }

    if depth != 0 {
        return Err(ExprError::UnbalancedParens);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_the_four_known_identifiers() {
        assert_eq!(
            compile_page_expression("currentPage").unwrap(),
            "here().page()"
        );
        assert_eq!(
            compile_page_expression("CurrentPage").unwrap(),
            "here().page()"
        );
        assert_eq!(
            compile_page_expression("totalPage").unwrap(),
            "counter(page).final().first()"
        );
        assert_eq!(
            compile_page_expression("TotalPage").unwrap(),
            "counter(page).final().first()"
        );
    }

    #[test]
    fn passes_arithmetic_through_to_typst() {
        // 不移植 TS 那 259 行 AST 求值器：Typst 的表达式文法是这个小文法的超集
        assert_eq!(
            compile_page_expression("currentPage + 1").unwrap(),
            "here().page() + 1"
        );
        assert_eq!(
            compile_page_expression("(totalPage - currentPage) * 2").unwrap(),
            "(counter(page).final().first() - here().page()) * 2"
        );
    }

    #[test]
    fn rejects_every_other_identifier() {
        // spec §9：现有正则放行任意字母，read/sys 这类标识符能过。
        // 它没被利用只因为不放引号 —— 那是巧合而非设计。
        for input in [
            "read",
            "sys",
            "eval",
            "image",
            "currentpage",
            "current_page",
        ] {
            assert!(
                compile_page_expression(input).is_err(),
                "must reject {input}"
            );
        }
    }

    #[test]
    fn rejects_strings_and_calls_and_hash() {
        for input in [
            r#"read("/etc/passwd")"#,
            "currentPage; read(x)",
            "#currentPage",
            "currentPage[1]",
            "currentPage.at(0)",
        ] {
            assert!(
                compile_page_expression(input).is_err(),
                "must reject {input}"
            );
        }
    }

    #[test]
    fn accepts_empty_and_pure_number() {
        assert_eq!(compile_page_expression("").unwrap(), "");
        assert_eq!(compile_page_expression("42").unwrap(), "42");
    }
}
