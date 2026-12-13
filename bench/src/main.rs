//! Benchmark of `dom-tree` against other Rust DOM trees.
//!
//! Every tree reads the same input through the HTML parser it works with, and
//! keeps the result. The report gives the time per case, the throughput, the
//! bytes kept per case and the cost of two reads that a browser does all the
//! time.
//!
//! Run it with:
//!
//! ```sh
//! cargo run --release
//! ```

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

mod tree;

// The case reader of the suite, so the bench reads the same files the same way
// as `tests/wpt.rs`.
#[path = "../../tests/support/dat.rs"]
mod dat;

use html5ever::tendril::TendrilSink;
use html5ever::{ParseOpts, parse_document};
use markup5ever_rcdom::RcDom;

/// How long one tree runs on one workload, in seconds.
const RUN_SECONDS: f64 = 1.0;

/// Counts the bytes that are allocated, so the benchmark can report the memory
/// a kept tree costs.
struct CountingAllocator;

static CURRENT: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let pointer = unsafe { System.alloc(layout) };
        if !pointer.is_null() {
            CURRENT.fetch_add(layout.size(), Ordering::Relaxed);
        }
        pointer
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        CURRENT.fetch_sub(layout.size(), Ordering::Relaxed);
        unsafe { System.dealloc(pointer, layout) }
    }

    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        let new_pointer = unsafe { System.realloc(pointer, layout, new_size) };
        if !new_pointer.is_null() {
            if new_size >= layout.size() {
                CURRENT.fetch_add(new_size - layout.size(), Ordering::Relaxed);
            } else {
                CURRENT.fetch_sub(layout.size() - new_size, Ordering::Relaxed);
            }
        }
        new_pointer
    }
}

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

/// One input of the benchmark.
struct Workload {
    name: String,
    inputs: Vec<String>,
}

impl Workload {
    fn bytes(&self) -> usize {
        self.inputs.iter().map(String::len).sum()
    }
}

/// Runs `run` over every input for a while and returns the case time and the
/// throughput of the fastest pass.
fn measure(workload: &Workload, mut run: impl FnMut(&str)) -> (f64, f64) {
    // One pass, to warm the caches and to size the iteration count.
    let start = Instant::now();
    for input in &workload.inputs {
        run(black_box(input.as_str()));
    }
    let first = start.elapsed().as_secs_f64().max(1e-6);
    let iterations = (RUN_SECONDS / first).ceil().max(1.0) as usize;

    // The machine changes its clock speed while a run goes on, so the fastest
    // pass is the one least disturbed: report it, not the mean of all of them.
    let mut seconds = f64::MAX;
    for _ in 0..iterations {
        let start = Instant::now();
        for input in &workload.inputs {
            run(black_box(input.as_str()));
        }
        seconds = seconds.min(start.elapsed().as_secs_f64());
    }
    let cases = workload.inputs.len() as f64;
    let bytes = workload.bytes() as f64;
    (seconds / cases * 1e6, bytes / seconds / 1_000_000.0)
}

/// Returns the bytes that stay allocated while `run` holds its results.
fn kept<T>(cases: usize, run: impl FnOnce() -> T) -> usize {
    let before = CURRENT.load(Ordering::Relaxed);
    let value = run();
    let after = CURRENT.load(Ordering::Relaxed);
    let per_case = after.saturating_sub(before) / cases.max(1);
    black_box(&value);
    drop(value);
    per_case
}

fn report(workload: &Workload) {
    println!("\n## {}", workload.name);
    println!(
        "{} inputs, {:.1} KiB",
        workload.inputs.len(),
        workload.bytes() as f64 / 1024.0
    );
    println!();
    println!("| Tree | us/case | MB/s |");
    println!("|---|---:|---:|");
    let (ours, _) = measure(workload, |input| {
        let document = dom_tree::parse_document(input);
        black_box(&document);
    });
    let (rc, _) = measure(workload, |input| {
        let document = parse_document(RcDom::default(), ParseOpts::default()).one(input);
        black_box(&document);
    });
    let (scraper, _) = measure(workload, |input| {
        let document = scraper::Html::parse_document(input);
        black_box(&document);
    });
    for (name, micros) in [
        ("dom-tree + html5lib-parser", ours),
        ("html5ever + rcdom", rc),
        ("scraper + ego-tree", scraper),
    ] {
        let bytes = workload.bytes() as f64;
        let cases = workload.inputs.len() as f64;
        println!(
            "| {name} | {micros:.2} | {:.1} |",
            bytes / (micros * cases / 1e6) / 1_000_000.0
        );
    }

    let cases = workload.inputs.len();
    let ours = kept(cases, || {
        let documents: Vec<_> = workload
            .inputs
            .iter()
            .map(|input| dom_tree::parse_document(input))
            .collect();
        documents
    });
    let rc = kept(cases, || {
        let documents: Vec<_> = workload
            .inputs
            .iter()
            .map(|input| parse_document(RcDom::default(), ParseOpts::default()).one(input.as_str()))
            .collect();
        documents
    });
    let scraper = kept(cases, || {
        let documents: Vec<_> = workload
            .inputs
            .iter()
            .map(|input| scraper::Html::parse_document(input))
            .collect();
        documents
    });
    println!();
    println!("| Tree | kept bytes/case |");
    println!("|---|---:|");
    println!("| dom-tree + html5lib-parser | {ours} |");
    println!("| html5ever + rcdom | {rc} |");
    println!("| scraper + ego-tree | {scraper} |");
}

fn tree_report(workload: &Workload) {
    println!("\n## Tree reads on {}", workload.name);
    println!();
    println!("| Tree | attribute ns | children ns |");
    println!("|---|---:|---:|");
    let input = &workload.inputs[0];
    let (attribute, children) = tree::dom_tree(input);
    println!("| dom-tree | {attribute:.0} | {children:.0} |");
    let (attribute, children) = tree::rc_dom(input);
    println!("| rcdom | {attribute:.0} | {children:.0} |");
}

/// Reads every case of the WPT html5lib tree construction suite.
fn wpt_cases() -> Vec<String> {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/tree-construction");
    let entries = match std::fs::read_dir(&directory) {
        Ok(entries) => entries,
        Err(error) => {
            eprintln!("warning: cannot read {}: {error}", directory.display());
            return Vec::new();
        }
    };
    let mut paths: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "dat"))
        .collect();
    paths.sort();
    let mut inputs = Vec::new();
    for path in paths {
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        for case in dat::parse_dat(&text) {
            inputs.push(case.data);
        }
    }
    inputs
}

/// A page shaped like a news article: text, links, lists, images, tables.
fn article() -> String {
    let mut html = String::from("<!DOCTYPE html>\n<html><head><meta charset=utf-8>");
    html.push_str("<title>A long article</title></head><body><div class=page>");
    for section in 0..40 {
        html.push_str(&format!(
            "<section id=s{section} class=section><h2>Section {section}</h2><p>"
        ));
        for sentence in 0..12 {
            html.push_str(&format!(
                "Text {sentence} with <a href=\"/p/{section}/{sentence}\" class=link>a link</a>, \
                 <em>emphasis</em>, <strong>weight</strong> and <code>code</code>. "
            ));
        }
        html.push_str("</p><ul>");
        for item in 0..10 {
            html.push_str(&format!(
                "<li class=item>Item {item} with <b>bold</b> text</li>"
            ));
        }
        html.push_str("</ul></section>");
    }
    html.push_str("</div></body></html>\n");
    html
}

/// Many elements at one depth, which grows the child vectors.
fn wide() -> String {
    let mut html = String::from("<div class=wide>");
    for index in 0..20_000 {
        html.push_str(&format!("<span class=c{index} id=i{index}>x</span>"));
    }
    html.push_str("</div>");
    html
}

fn main() {
    let cases = wpt_cases();
    if cases.is_empty() {
        eprintln!("the case files are missing");
        return;
    }
    let workloads = [
        Workload {
            name: "WPT html5lib cases (1973)".to_owned(),
            inputs: cases,
        },
        Workload {
            name: "news article".to_owned(),
            inputs: vec![article()],
        },
        Workload {
            name: "wide tree, 20000 spans".to_owned(),
            inputs: vec![wide()],
        },
    ];
    for workload in &workloads {
        report(workload);
    }
    tree_report(&workloads[1]);
}
