//! `build`：Markdown → PDF。

use std::collections::{HashMap, HashSet};
use std::io::{self, IsTerminal, Read, Write};
use std::path::{Path, PathBuf};

use ezdoc_typeset::{export, Engine, EngineError, RuleConfig};

use crate::cli::BuildArgs;
use crate::error::{CliError, CliResult};
use crate::{engine, fonts, msg, rule_ref};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    Stdin,
    File(PathBuf),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Sink {
    Stdout,
    File(PathBuf),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Job {
    pub source: Source,
    pub sink: Sink,
}

impl Source {
    fn label(&self) -> String {
        match self {
            Source::Stdin => msg::stdin_label().to_owned(),
            Source::File(p) => p.display().to_string(),
        }
    }

    /// 相对路径资源（图片等）按输入文件所在目录解析。
    fn document_dir(&self) -> PathBuf {
        match self {
            Source::File(p) => match p.parent() {
                Some(dir) if !dir.as_os_str().is_empty() => dir.to_path_buf(),
                _ => PathBuf::from("."),
            },
            Source::Stdin => PathBuf::from("."),
        }
    }
}

impl Sink {
    fn label(&self) -> String {
        match self {
            Sink::Stdout => msg::stdout_label().to_owned(),
            Sink::File(p) => p.display().to_string(),
        }
    }
}

fn is_dash(path: &Path) -> bool {
    path.as_os_str() == "-"
}

fn pdf_name(input: &Path) -> PathBuf {
    PathBuf::from(input.file_stem().unwrap_or(input.as_os_str())).with_extension("pdf")
}

/// 输入 + `-o` → 每个输入写到哪里。纯参数推导，不碰文件内容。
///
/// - 单个输入：`-o` 缺省为同目录同名 `.pdf`；`-o -` 为标准输出；`-o` 是已有
///   目录时写到目录里。
/// - 多个输入：`-o` 是输出目录（不存在会创建），缺省各自写在输入旁边。
pub fn plan(inputs: &[PathBuf], output: Option<&Path>) -> CliResult<Vec<Job>> {
    let has_stdin = inputs.iter().any(|p| is_dash(p));
    if has_stdin && inputs.len() > 1 {
        return Err(CliError::usage(msg::stdin_only_alone()));
    }
    let many = inputs.len() > 1;
    if many && output.is_some_and(is_dash) {
        return Err(CliError::usage(msg::stdout_only_single()));
    }
    if let Some(dir) = output.filter(|o| many && o.is_file()) {
        return Err(CliError::usage(msg::output_is_file_for_many(dir)));
    }

    let jobs: Vec<Job> = inputs
        .iter()
        .map(|input| {
            let source = if is_dash(input) {
                Source::Stdin
            } else {
                Source::File(input.clone())
            };
            let sink = match (output, &source) {
                (Some(o), _) if is_dash(o) => Sink::Stdout,
                (None, Source::Stdin) => return Err(CliError::usage(msg::stdin_needs_output())),
                (None, Source::File(p)) => Sink::File(p.with_extension("pdf")),
                (Some(o), Source::File(p)) if many || o.is_dir() => Sink::File(o.join(pdf_name(p))),
                (Some(o), _) => Sink::File(o.to_path_buf()),
            };
            Ok(Job { source, sink })
        })
        .collect::<CliResult<_>>()?;

    let mut seen: HashMap<&Path, &Path> = HashMap::new();
    for job in &jobs {
        let (Source::File(input), Sink::File(out)) = (&job.source, &job.sink) else {
            continue;
        };
        if out == input {
            return Err(CliError::usage(msg::output_collision(out, input, input)));
        }
        if let Some(previous) = seen.insert(out, input) {
            return Err(CliError::usage(msg::output_collision(out, previous, input)));
        }
    }
    Ok(jobs)
}

pub fn run(args: BuildArgs) -> CliResult {
    let jobs = plan(&args.inputs, args.output.as_deref())?;
    if jobs.iter().any(|j| j.sink == Sink::Stdout) && io::stdout().is_terminal() {
        return Err(CliError::usage(msg::refuse_tty_output()));
    }

    // 先读完输入、校验规则：路径或规则写错时立刻报错，不必先等字体扫描。
    let documents = jobs
        .into_iter()
        .map(|job| read_source(&job.source).map(|markdown| (job, markdown)))
        .collect::<CliResult<Vec<_>>>()?;
    let rule = rule_ref::load(args.rule.rule.as_deref())?;
    rule_ref::ensure_valid(&rule)?;
    if let Some(dir) = args.output.as_deref().filter(|_| documents.len() > 1) {
        std::fs::create_dir_all(dir).map_err(|e| CliError::io(msg::create_dir_failed(dir), &e))?;
    }

    let engine = engine::start(&args.fonts.font_dirs, args.quiet)?;
    if !args.quiet {
        warn_unavailable_fonts(&engine, &rule.rule);
    }
    let total = documents.len();
    let mut errors = Vec::new();
    for (job, markdown) in &documents {
        if let Err(e) = build_one(&engine, &rule.rule, job, markdown, args.quiet) {
            if total > 1 {
                e.report();
            }
            errors.push(e);
        }
    }

    match errors.len() {
        0 => Ok(()),
        _ if total == 1 => Err(errors.remove(0)),
        failed => Err(CliError::failure(msg::batch_failed(failed, total))),
    }
}

fn read_source(source: &Source) -> CliResult<String> {
    match source {
        Source::Stdin => {
            let mut text = String::new();
            io::stdin()
                .read_to_string(&mut text)
                .map_err(|e| CliError::io(msg::read_failed(Path::new(msg::stdin_label())), &e))?;
            Ok(text)
        }
        Source::File(path) => {
            std::fs::read_to_string(path).map_err(|e| CliError::io(msg::read_failed(path), &e))
        }
    }
}

fn build_one(
    engine: &Engine,
    rule: &RuleConfig,
    job: &Job,
    markdown: &str,
    quiet: bool,
) -> CliResult {
    let label = job.source.label();
    let doc = engine
        .with_document_dir(job.source.document_dir())
        .compile(markdown, rule)
        .map_err(|e| compile_error(&label, e))?;
    if !quiet {
        let mut seen = HashSet::new();
        for warning in doc.warnings() {
            if is_font_fallback(&warning.message) || !seen.insert(warning.message.clone()) {
                continue;
            }
            eprintln!(
                "{}{}",
                msg::warning_prefix(),
                msg::compile_warning(&label, &warning.message)
            );
        }
    }
    let bytes = export::pdf::to_pdf(&doc)
        .map_err(|e| CliError::failure(msg::pdf_failed(&label)).with_details([e.to_string()]))?;
    write_sink(&job.sink, &bytes)?;
    if !quiet {
        eprintln!(
            "{}",
            msg::built(&job.sink.label(), doc.page_count(), bytes.len())
        );
    }
    Ok(())
}

/// 字体栈里每个本机没有的名字 Typst 都会警告一次，而按栈回退是正常行为
/// （公文规则会同时列 Windows/macOS 的字体名）。逐条报只是噪音：这类警告
/// 丢掉，改为开工前按整栈检查一次（[`warn_unavailable_fonts`]）。
fn is_font_fallback(message: &str) -> bool {
    message.starts_with("unknown font family")
}

/// 整组字体本机都没有时，排版会落到 Typst 默认字体，版式基本不对：按栈各报
/// 一次。检查本身失败不影响排版，静默跳过。
fn warn_unavailable_fonts(engine: &Engine, rule: &RuleConfig) {
    let Ok(checks) = engine.check_rule_fonts(rule) else {
        return;
    };
    for stack in fonts::unavailable_stacks(&checks) {
        eprintln!(
            "{}{}",
            msg::warning_prefix(),
            msg::font_stack_unavailable(stack)
        );
    }
}

fn compile_error(label: &str, error: EngineError) -> CliError {
    let details = match error {
        EngineError::Compile(diagnostics) => diagnostics.into_iter().map(|d| d.message).collect(),
        EngineError::InvalidRule(result) => result.errors,
        EngineError::FontScan => vec![msg::font_scan_failed()],
        other => vec![other.to_string()],
    };
    CliError::failure(msg::compile_failed(label)).with_details(details)
}

fn write_sink(sink: &Sink, bytes: &[u8]) -> CliResult {
    match sink {
        Sink::Stdout => {
            let mut out = io::stdout().lock();
            out.write_all(bytes)
                .and_then(|()| out.flush())
                .map_err(|e| CliError::io(msg::write_failed(Path::new(msg::stdout_label())), &e))
        }
        Sink::File(path) => {
            write_atomic(path, bytes).map_err(|e| CliError::io(msg::write_failed(path), &e))
        }
    }
}

/// 先写同目录临时文件再改名：排版或写盘中途失败不会留下半截 PDF，也不会
/// 毁掉上一次的成功产物。
fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let dir = match path.parent() {
        Some(dir) if !dir.as_os_str().is_empty() => dir,
        _ => Path::new("."),
    };
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let tmp = dir.join(format!(".{name}.{}.tmp", std::process::id()));
    let result = std::fs::write(&tmp, bytes).and_then(|()| std::fs::rename(&tmp, path));
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::ExitKind;

    fn p(s: &str) -> PathBuf {
        PathBuf::from(s)
    }

    fn file_job(input: &str, output: &str) -> Job {
        Job {
            source: Source::File(p(input)),
            sink: Sink::File(p(output)),
        }
    }

    #[test]
    fn single_defaults_next_to_input() {
        assert_eq!(
            plan(&[p("docs/a.md")], None).unwrap(),
            [file_job("docs/a.md", "docs/a.pdf")]
        );
    }

    #[test]
    fn single_with_explicit_output() {
        assert_eq!(
            plan(&[p("a.md")], Some(&p("out/x.pdf"))).unwrap(),
            [file_job("a.md", "out/x.pdf")]
        );
    }

    #[test]
    fn dash_output_is_stdout() {
        let jobs = plan(&[p("a.md")], Some(&p("-"))).unwrap();
        assert_eq!(jobs[0].sink, Sink::Stdout);
    }

    #[test]
    fn many_inputs_go_into_output_dir() {
        assert_eq!(
            plan(&[p("a/x.md"), p("b/y.md")], Some(&p("out"))).unwrap(),
            [
                file_job("a/x.md", "out/x.pdf"),
                file_job("b/y.md", "out/y.pdf")
            ]
        );
    }

    #[test]
    fn many_inputs_without_output_stay_beside_inputs() {
        assert_eq!(
            plan(&[p("a/x.md"), p("b/y.md")], None).unwrap(),
            [file_job("a/x.md", "a/x.pdf"), file_job("b/y.md", "b/y.pdf")]
        );
    }

    #[test]
    fn same_stem_into_one_dir_collides() {
        let err = plan(&[p("a/x.md"), p("b/x.md")], Some(&p("out"))).unwrap_err();
        assert_eq!(err.kind, ExitKind::Usage);
    }

    #[test]
    fn stdin_needs_output_and_must_be_alone() {
        assert_eq!(plan(&[p("-")], None).unwrap_err().kind, ExitKind::Usage);
        assert_eq!(
            plan(&[p("-"), p("a.md")], Some(&p("o"))).unwrap_err().kind,
            ExitKind::Usage
        );
        assert_eq!(
            plan(&[p("-")], Some(&p("o.pdf"))).unwrap(),
            [Job {
                source: Source::Stdin,
                sink: Sink::File(p("o.pdf"))
            }]
        );
    }

    #[test]
    fn stdout_only_for_single_input() {
        let err = plan(&[p("a.md"), p("b.md")], Some(&p("-"))).unwrap_err();
        assert_eq!(err.kind, ExitKind::Usage);
    }

    #[test]
    fn output_never_overwrites_input() {
        let err = plan(&[p("a.pdf")], None).unwrap_err();
        assert_eq!(err.kind, ExitKind::Usage);
    }

    #[test]
    fn document_dir_is_input_parent() {
        assert_eq!(Source::File(p("docs/a.md")).document_dir(), p("docs"));
        assert_eq!(Source::File(p("a.md")).document_dir(), p("."));
    }
}
