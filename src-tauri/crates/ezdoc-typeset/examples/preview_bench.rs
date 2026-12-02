//! Temporary preview latency benchmark: full `PreviewSession` round timings.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use ezdoc_typeset::{builtin_rule, Engine, PreviewSession};

fn timed<T>(label: &str, f: impl FnOnce() -> T) -> T {
    let start = Instant::now();
    let value = f();
    println!("{label}: {:.1} ms", start.elapsed().as_secs_f64() * 1e3);
    value
}

fn document(paragraphs: usize) -> String {
    let mut md = String::from("# 测试文档标题\n\n## 第一节 总体要求\n\n");
    for i in 0..paragraphs {
        md.push_str(&format!(
            "第{i}段正文内容用于测量排版与导出耗时。本段包含中文字符、标点符号以及 English words，\
             长度接近真实公文中的一段正文，以便让布局与字形生成的工作量具有代表性。\n\n"
        ));
        if i % 6 == 5 {
            md.push_str(&format!("### 小节 {i}\n\n"));
        }
    }
    md.trim_end().to_owned()
}

fn main() {
    let rule = &builtin_rule("gb-t-9704").expect("builtin rule").rule;
    let engine = timed("Engine::new", || {
        Engine::new(
            &[],
            std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")),
        )
    });
    timed("wait_for_fonts", || engine.wait_for_fonts().unwrap());
    let preview = PreviewSession::new(Arc::new(engine));

    let md = document(40);
    println!("markdown bytes: {}", md.len());

    for round in 0..3 {
        let text = if round == 0 {
            md.clone()
        } else {
            format!("　{md}")
        };
        let manifest = timed(&format!("session #{round}"), || {
            preview.compile(&text, rule).unwrap()
        });
        println!(
            "  pages={} revision={}",
            manifest.page_count, manifest.revision
        );
    }

    println!("--- typing simulation (append one char per round) ---");
    let mut typed = md.clone();
    for round in 0..6 {
        typed.push('字');
        let manifest = timed(&format!("type #{round}"), || {
            preview.compile(&typed, rule).unwrap()
        });
        println!("  pages={}", manifest.page_count);
    }
}
