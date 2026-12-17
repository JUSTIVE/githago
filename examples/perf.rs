//! Engine-side flows on a large repository, headless (`scripts/perf.sh`
//! runs them): each flow prints `name=ms` lines, plus `items` (the mount
//! items the flow made) where it makes sense. See docs/design/perf-pass.md.
//!
//!     cargo run --release --example perf -- <flow> <repository> [small-repository]
//!
//! flows: `startup`, `tab_switch` (wants a small repository too),
//! `select_commit`, `open_diff`, `open_tags`, `filter_type`, `refresh_status`,
//! `refresh_fetch`, `search`, `insights`.
//! `refresh_status` and `refresh_fetch` write to the repository (a file, a
//! scratch ref): give them a copy (`cp -c -R`), never the real one.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use nsh_engine::{EngineConfig, Points, Root, Size};
use nsh_testing::Headless;

const WAIT: Duration = Duration::from_secs(25);

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git").arg("-C").arg(dir).args(args).output().expect("git");
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

/// This process's CPU time so far in ms (`ps`, to a hundredth of a second):
/// the work the engine, the blocking threads and the platform stub did, as
/// opposed to the time spent waiting for git.
fn cpu_ms() -> f64 {
    let out = Command::new("ps").args(["-o", "time=", "-p", &std::process::id().to_string()]).output().ok();
    let text = out.map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned()).unwrap_or_default();
    let (min, sec) = text.split_once(':').unwrap_or(("0", "0"));
    (min.parse::<f64>().unwrap_or(0.0) * 60.0 + sec.parse::<f64>().unwrap_or(0.0)) * 1000.0
}

fn ms(since: Instant) -> f64 {
    since.elapsed().as_secs_f64() * 1000.0
}

/// The newest commit's summary, as the history orders it.
fn newest(dir: &Path) -> String {
    git(dir, &["log", "--branches", "--remotes", "--tags", "HEAD", "--topo-order", "-n", "1", "--format=%s"])
}

/// What the observer saw: mount items, the biggest batch (what the UI thread
/// applies in one go), and when the last batch came, in ms since `start`.
struct Seen {
    items: AtomicUsize,
    biggest: AtomicUsize,
    views: AtomicUsize,
    last_ms: AtomicUsize,
    origin: std::sync::Mutex<Instant>,
}

struct Counter(Arc<Seen>, std::cell::Cell<f64>);

impl Counter {
    /// The mount items since the last call; the CPU mark starts over.
    fn take(&self) -> usize {
        self.1.set(cpu_ms());
        if let Ok(mut o) = self.0.origin.lock() {
            *o = Instant::now();
        }
        self.0.biggest.store(0, Ordering::SeqCst);
        self.0.last_ms.store(0, Ordering::SeqCst);
        self.0.items.swap(0, Ordering::SeqCst)
    }

    /// The CPU time since the last `take`.
    fn cpu(&self) -> f64 {
        cpu_ms() - self.1.get()
    }
}

/// The end of a flow: its CPU time and mount items.
fn done(items: &Counter) {
    println!("cpu={:.0}", items.cpu());
    println!("views={}", items.0.views.swap(0, Ordering::SeqCst));
    println!("biggest_batch={}", items.0.biggest.load(Ordering::SeqCst));
    println!("last_batch_ms={}", items.0.last_ms.load(Ordering::SeqCst));
    println!("items={}", items.take());
}

fn start(repos: &[PathBuf]) -> Result<(Headless, Counter), String> {
    for r in repos {
        githago::open_repository(r);
    }
    let mut app = Headless::start(EngineConfig {
        viewport: Size::new(Points(1440.0), Points(900.0)),
        ..EngineConfig::new(Root::of::<githago::App>())
    })
    .map_err(|e| e.to_string())?;
    let items = Arc::new(Seen {
        items: AtomicUsize::new(0),
        biggest: AtomicUsize::new(0),
        views: AtomicUsize::new(0),
        last_ms: AtomicUsize::new(0),
        origin: std::sync::Mutex::new(Instant::now()),
    });
    let seen = items.clone();
    app.observe(move |_, batch| {
        let n = batch.items.len();
        seen.items.fetch_add(n, Ordering::SeqCst);
        seen.biggest.fetch_max(n, Ordering::SeqCst);
        let created = batch.items.iter().filter(|i| matches!(i, nsh_core::MountItem::Create { .. })).count();
        seen.views.fetch_add(created, Ordering::SeqCst);
        let at = seen.origin.lock().map_or(0, |o| o.elapsed().as_millis() as usize);
        seen.last_ms.store(at, Ordering::SeqCst);
    });
    let counter = Counter(items, std::cell::Cell::new(0.0));
    Ok((app, counter))
}

fn main() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    let flow = args.next().ok_or("give a flow")?;
    let repo = PathBuf::from(args.next().ok_or("give a repository")?);
    let small = args.next().map(PathBuf::from);
    let summary = newest(&repo);
    match flow.as_str() {
        "startup" => {
            let begin = Instant::now();
            let (mut app, items) = start(std::slice::from_ref(&repo))?;
            app.wait_until("newest commit", WAIT, |s| s.shows(&summary))?;
            println!("startup={:.0}", ms(begin));
            done(&items);
            return Ok(());
        }
        "tab_switch" => {
            let small = small.ok_or("tab_switch wants a small repository")?;
            let (mut app, items) = start(&[small.clone(), repo.clone()])?;
            app.wait_until("small's newest", WAIT, |s| s.shows(&newest(&small)))?;
            app.wait(Duration::from_secs(4))?;
            items.take();
            let name = repo.file_name().and_then(|n| n.to_str()).unwrap_or_default().to_owned();
            let begin = Instant::now();
            app.press(&format!("label:{name} >> nth=0"))?;
            println!("tab_pressed={:.0}", ms(begin));
            app.wait_until("crepe's newest", WAIT, |s| s.shows(&summary))?;
            println!("tab_switch={:.0}", ms(begin));
            done(&items);
            return Ok(());
        }
        _ => {}
    }
    let (mut app, items) = start(std::slice::from_ref(&repo))?;
    app.wait_until("newest commit", WAIT, |s| s.shows(&summary))?;
    // Settled: the reads of the first seconds are done.
    app.wait(Duration::from_secs(5))?;
    items.take();
    match flow.as_str() {
        "select_commit" => {
            let tenth = git(&repo, &["log", "--branches", "--remotes", "--tags", "HEAD", "--topo-order", "-n", "10", "--format=%H%x1f%s"]);
            let (id, subject) = tenth.lines().last().and_then(|l| l.split_once('\u{1f}')).ok_or("no 10th commit")?;
            let file = git(&repo, &["show", "--first-parent", "--name-only", "--format=", id]);
            let file = file.lines().next().unwrap_or_default().rsplit('/').next().unwrap_or_default().to_owned();
            let begin = Instant::now();
            app.press(&format!("label:/^{}, /", regex_escape(subject)))?;
            app.wait_until("the first file", WAIT, |s| s.shows(&file))?;
            println!("select_commit={:.0}", ms(begin));
            done(&items);
        }
        "open_diff" => {
            // The newest commit selected, then its first CHANGED FILES row
            // pressed, until the diff shows its first hunk header.
            let first = git(&repo, &["log", "--branches", "--remotes", "--tags", "HEAD", "--topo-order", "-n", "1", "--format=%H"]);
            let file = git(&repo, &["show", "--first-parent", "--name-only", "--format=", &first]);
            let file = file.lines().next().unwrap_or_default().rsplit('/').next().unwrap_or_default().to_owned();
            let begin = Instant::now();
            app.press(&format!("label:/^{}, /", regex_escape(&summary)))?;
            app.wait_until("the first file", WAIT, |s| s.shows(&file))?;
            println!("select_commit={:.0}", ms(begin));
            // The items and the biggest batch are the diff's own.
            app.settle();
            items.take();
            let opened = Instant::now();
            app.press(&format!("label:/{}/ >> nth=0", regex_escape(&file)))?;
            app.wait_for_within("text:/^Lines \\d/", WAIT)?;
            println!("open_diff={:.0}", ms(opened));
            println!("select_and_open={:.0}", ms(begin));
            done(&items);
        }
        "open_tags" => {
            let first = git(&repo, &["for-each-ref", "refs/tags", "--count=1", "--format=%(refname:short)"]);
            let begin = Instant::now();
            app.press("label:/^Tags \\(/")?;
            app.wait_until("the first tag", WAIT, |s| s.shows(&first))?;
            println!("open_tags={:.0}", ms(begin));
            done(&items);
        }
        "filter_type" => {
            app.press_key("mod+alt+f")?;
            let mut times = Vec::new();
            let mut total = 0;
            for c in ["f", "e", "a", "t"] {
                let begin = Instant::now();
                app.press_key(c)?;
                app.settle();
                times.push(ms(begin));
                total += items.take();
            }
            let typed = times.iter().map(|t| format!("{t:.0}")).collect::<Vec<_>>().join(",");
            println!("filter_keys={typed}");
            println!("filter_items={total}");
            // The headless keymap has no select-all in a field: three
            // Deletes, then the one that empties it is timed.
            for _ in 0..3 {
                app.press_key("backspace")?;
            }
            app.settle();
            items.take();
            let begin = Instant::now();
            app.press_key("backspace")?;
            app.wait_until("the list is whole again", WAIT, |s| s.shows("appversion/1.0.3"))?;
            app.settle();
            println!("filter_clear={:.0}", ms(begin));
            done(&items);
        }
        "refresh_status" => {
            let file = repo.join("perf-touch.txt");
            let begin = Instant::now();
            std::fs::write(&file, format!("{:?}\n", Instant::now())).map_err(|e| e.to_string())?;
            app.wait_until("the work in progress row", WAIT, |s| s.shows("Work in progress"))?;
            app.settle();
            println!("refresh_status={:.0}", ms(begin));
            done(&items);
            let _ = std::fs::remove_file(&file);
        }
        "refresh_fetch" => {
            let head = git(&repo, &["rev-parse", "HEAD"]);
            let remotes =
                git(&repo, &["for-each-ref", "--format=%(refname)", "refs/remotes"]).lines().filter(|l| !l.ends_with("/HEAD")).count();
            let begin = Instant::now();
            git(&repo, &["update-ref", "refs/remotes/origin/perf-scratch", &head]);
            app.wait_for_within(&format!("label:Remote ({})", remotes + 1), WAIT)?;
            app.settle();
            println!("refresh_fetch={:.0}", ms(begin));
            done(&items);
            git(&repo, &["update-ref", "-d", "refs/remotes/origin/perf-scratch"]);
        }
        "search" => {
            let begin = Instant::now();
            app.press_key("mod+f")?;
            app.wait_for_within("label:Search messages", WAIT)?;
            app.type_text("label:Search messages", "fix")?;
            app.wait_for_within("text:/ commits?$/", WAIT)?;
            println!("search={:.0}", ms(begin));
            done(&items);
        }
        "insights" => {
            let begin = Instant::now();
            app.press_key("mod+shift+i")?;
            app.wait_for_within("text:Insights", WAIT)?;
            app.settle();
            println!("insights={:.0}", ms(begin));
            done(&items);
        }
        other => return Err(format!("no flow {other}")),
    }
    Ok(())
}

fn regex_escape(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        if "\\.+*?()|[]{}^$/".contains(c) {
            out.push('\\');
        }
        out.push(c);
    }
    out
}
