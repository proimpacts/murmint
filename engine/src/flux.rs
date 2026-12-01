//! Murmint Flux: Murmint's own formatting model, a small model (LiquidAI LFM2.5-230M, LFM Open License v1.0) run by
//! llama.cpp's server on this computer. Free, private and works offline. It gets the same formatting prompt as every
//! other model.
//!
//! The model and its server come inside the installer (resources/flux, listed with sizes and SHA-256 in
//! manifest.json). "Download" copies them into the models folder, checking each file. The server runs in the
//! background on 127.0.0.1 only, with a key made fresh each launch, so the model stays loaded between dictations and
//! the rest of the engine sees one OpenAI-style provider.

use crate::core;
use crate::murmint1::{free_space, gb, no_window, root, sha256_file, tie_to_engine};
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub const PROVIDER: &str = "murmint-flux";
pub const MODEL: &str = "flux-1";
const SERVER: &str = "llama-server.exe";
const MANIFEST: &str = "manifest.json";

// ---- the files ----

struct FileEntry {
    name: String,
    size: u64,
    sha256: String,
}

/// What the installer brought: resources/flux, next to the engine's own folder.
fn bundle() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?.parent()?.join("flux");
    dir.join(MANIFEST).is_file().then_some(dir)
}
fn dir() -> PathBuf {
    root().join("flux")
}

fn manifest(at: &Path) -> Option<(Value, Vec<FileEntry>)> {
    let v: Value = serde_json::from_slice(&std::fs::read(at.join(MANIFEST)).ok()?).ok()?;
    let files = v["files"]
        .as_array()?
        .iter()
        .filter_map(|f| {
            let name = f["name"].as_str()?;
            // only plain names inside the folder
            if name.is_empty() || name.contains(['/', '\\', ':']) || name.starts_with('.') {
                return None;
            }
            Some(FileEntry { name: name.into(), size: f["size"].as_u64()?, sha256: f["sha256"].as_str()?.into() })
        })
        .collect::<Vec<_>>();
    (!files.is_empty()).then_some((v, files))
}

fn present(at: &Path, files: &[FileEntry]) -> bool {
    files.iter().all(|f| std::fs::metadata(at.join(&f.name)).is_ok_and(|m| m.is_file() && m.len() == f.size))
}

/// The manifest is copied last, so a folder that has one holds every file it lists.
pub fn installed() -> bool {
    core::try_get().is_some() && manifest(&dir()).is_some_and(|(_, files)| present(&dir(), &files))
}

/// A newer model came with an updated Murmint
fn outdated() -> bool {
    let (Some((have, _)), Some((ship, _))) = (manifest(&dir()), bundle().and_then(|b| manifest(&b))) else { return false };
    have["version"] != ship["version"]
}

fn total_size() -> u64 {
    bundle().and_then(|b| manifest(&b)).map_or(0, |(_, f)| f.iter().map(|f| f.size).sum())
}

// ---- installing ----

#[derive(Clone)]
struct Progress {
    state: &'static str,
    received: u64,
    error: Option<String>,
    checking: bool,
}
static PROGRESS: Mutex<Progress> = Mutex::new(Progress { state: "none", received: 0, error: None, checking: false });
static INSTALLING: AtomicBool = AtomicBool::new(false);
static GEN: AtomicU64 = AtomicU64::new(0);

fn status_of(p: &Progress) -> Value {
    let installed = installed();
    let state = if INSTALLING.load(Ordering::SeqCst) { "downloading" } else if installed { "installed" } else { p.state };
    let total = total_size();
    json!({ "model": "flux", "state": state, "received": p.received, "total": total, "error": p.error,
            "checking": p.checking, "installed": installed, "size": total, "available": bundle().is_some() })
}

pub fn status() -> Value {
    let mut s = status_of(&PROGRESS.lock().unwrap());
    s["free"] = json!(free_space(&root()));
    s
}

fn report(change: impl FnOnce(&mut Progress)) {
    let p = {
        let mut g = PROGRESS.lock().unwrap();
        change(&mut g);
        g.clone()
    };
    if core::try_get().is_some() {
        core::push("local:progress", "main", status_of(&p));
    }
}

/// Copies Murmint Flux out of the installer's files, checking each one, then lists it under Models.
pub fn download() -> Value {
    if INSTALLING.swap(true, Ordering::SeqCst) {
        return status();
    }
    let fail = |msg: String| {
        INSTALLING.store(false, Ordering::SeqCst);
        report(|p| {
            p.state = "error";
            p.error = Some(msg);
        });
        status()
    };
    let Some(from) = bundle() else { return fail("This copy of Murmint doesn't include Murmint Flux. Update Murmint to get it.".into()) };
    let Some((_, files)) = manifest(&from) else { return fail("Murmint Flux's files are damaged. Reinstall Murmint.".into()) };
    let need: u64 = files.iter().map(|f| f.size).sum();
    if let Some(free) = free_space(&root()) {
        if free < need + 20 * 1024 * 1024 {
            return fail(format!("Not enough disk space. Murmint Flux needs {} free and this drive has {}.", gb(need), gb(free)));
        }
    }
    let my_gen = GEN.fetch_add(1, Ordering::SeqCst) + 1;
    report(|p| {
        p.state = "downloading";
        p.error = None;
        p.received = 0;
        p.checking = false;
    });
    tokio::spawn(async move {
        stop();
        let result = tokio::task::spawn_blocking(move || install(&from, &files, my_gen)).await.unwrap_or_else(|e| Err(e.to_string()));
        if GEN.load(Ordering::SeqCst) != my_gen {
            return;
        }
        INSTALLING.store(false, Ordering::SeqCst);
        match result {
            Ok(()) => {
                report(|p| p.state = "installed");
                list().await;
            }
            Err(e) => report(|p| {
                p.checking = false;
                p.state = "error";
                p.error = Some(e);
            }),
        }
    });
    status()
}

fn install(from: &Path, files: &[FileEntry], my_gen: u64) -> Result<(), String> {
    let to = dir();
    let _ = std::fs::remove_file(to.join(MANIFEST));
    std::fs::create_dir_all(&to).map_err(|e| e.to_string())?;
    let mut done = 0u64;
    for f in files {
        let tmp = to.join(format!("{}.part", f.name));
        let copied = copy(&from.join(&f.name), &tmp, done, my_gen);
        if let Err(e) = copied {
            let _ = std::fs::remove_file(&tmp);
            return Err(e);
        }
        report(|g| g.checking = true);
        let sum = sha256_file(&tmp).unwrap_or_default();
        report(|g| g.checking = false);
        if sum != f.sha256 {
            let _ = std::fs::remove_file(&tmp);
            return Err("Murmint Flux's files are damaged. Reinstall Murmint.".into());
        }
        let dest = to.join(&f.name);
        let _ = std::fs::remove_file(&dest);
        std::fs::rename(&tmp, &dest).map_err(|e| e.to_string())?;
        done += f.size;
    }
    std::fs::copy(from.join(MANIFEST), to.join(MANIFEST)).map_err(|e| e.to_string())?;
    Ok(())
}

fn copy(src: &Path, dest: &Path, base: u64, my_gen: u64) -> Result<(), String> {
    let mut input = std::fs::File::open(src).map_err(|_| "Murmint Flux's files are missing. Reinstall Murmint.".to_string())?;
    let mut out = std::fs::File::create(dest).map_err(|e| e.to_string())?;
    let mut buf = vec![0u8; 1 << 20];
    let (mut got, mut shown) = (0u64, Instant::now());
    loop {
        if GEN.load(Ordering::SeqCst) != my_gen {
            return Err("cancelled".into());
        }
        let n = input.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            return Ok(());
        }
        out.write_all(&buf[..n]).map_err(|e| e.to_string())?;
        got += n as u64;
        if shown.elapsed() > Duration::from_millis(150) {
            shown = Instant::now();
            report(|g| g.received = base + got);
        }
    }
}

pub fn cancel() {
    GEN.fetch_add(1, Ordering::SeqCst);
    INSTALLING.store(false, Ordering::SeqCst);
    report(|p| {
        if p.state == "downloading" {
            p.state = "none";
            p.error = None;
            p.checking = false;
        }
    });
}

/// Deletes Murmint Flux from this computer and takes it out of Models.
pub async fn remove() -> Value {
    cancel();
    stop();
    unlist().await;
    let _ = std::fs::remove_dir_all(dir());
    report(|p| {
        p.state = "none";
        p.received = 0;
        p.error = None;
    });
    status()
}

// ---- listing it under Models ----

fn ui<'a>(ch: &'a str, a: &'a [Value]) -> std::pin::Pin<Box<dyn std::future::Future<Output = Value> + Send + 'a>> {
    Box::pin(crate::ipc::ui(ch, a))
}

/// Starts Murmint Flux and lists it under Models (the engine calls this at start too). An older copy is replaced by the
/// one that came with this Murmint, and a deleted folder takes it back out.
pub async fn list() {
    if installed() && outdated() && !INSTALLING.load(Ordering::SeqCst) {
        download();
        return;
    }
    if !installed() {
        if core::get().store.lock().unwrap().provider(PROVIDER).is_some() {
            unlist().await;
        }
        return;
    }
    // starting it writes its address and key under Models
    start().await;
    // with no formatting model set up yet, Murmint Flux takes the job
    let primary = core::get().store.lock().unwrap().config["models"]["format"]["primary"].clone();
    let others = crate::route::candidates(&core::get().store.lock().unwrap(), "chat").iter().any(|c| !c.r.starts_with(PROVIDER));
    if primary.as_str().is_none_or(str::is_empty) || !others {
        ui("config:set", &[json!("models.format.primary"), json!(format!("{PROVIDER}::{MODEL}"))]).await;
    }
}

// The provider entry the formatter uses: the server's address and key once it is running
async fn save(port: u16, key: &str) {
    ui(
        "provider:save",
        &[json!({
            "id": PROVIDER, "name": "Murmint Flux", "baseUrl": format!("http://127.0.0.1:{port}/v1"), "keyOptional": true,
            "local": true, "free": true,
            "note": "Murmint’s own formatting model, running on this computer. Free, private and works offline.",
            "models": [{ "id": MODEL, "label": "Murmint Flux", "task": "chat", "tier": "cheap", "price": { "inPerM": 0, "outPerM": 0 } }],
        })],
    )
    .await;
    if !key.is_empty() {
        ui("provider:key", &[json!(PROVIDER), json!(key)]).await;
    }
}

async fn unlist() {
    let me = format!("{PROVIDER}::");
    let f = core::get().store.lock().unwrap().config["models"]["format"].clone();
    if f["primary"].as_str().is_some_and(|r| r.starts_with(&me)) {
        let next = f["fallbacks"].as_array().into_iter().flatten().find(|r| !r.as_str().is_some_and(|r| r.starts_with(&me))).cloned();
        ui("config:set", &[json!("models.format.primary"), next.unwrap_or(json!(""))]).await;
    }
    if f["complex"].as_str().is_some_and(|r| r.starts_with(&me)) {
        ui("config:set", &[json!("models.format.complex"), json!("")]).await;
    }
    ui("provider:remove", &[json!(PROVIDER)]).await;
}

// ---- running it ----

fn free_port() -> Option<u16> {
    std::net::TcpListener::bind("127.0.0.1:0").ok().and_then(|l| l.local_addr().ok()).map(|a| a.port())
}

struct Server {
    port: AtomicU64,
    key: String,
    ready: AtomicBool,
    child: Mutex<Option<std::process::Child>>,
}
static RUNNING: Mutex<Option<Arc<Server>>> = Mutex::new(None);
static STARTING: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// Starts the server if Murmint Flux is installed; true once it answers.
pub async fn start() -> bool {
    if !installed() {
        return false;
    }
    let _one = STARTING.lock().await;
    let running = RUNNING.lock().unwrap().clone();
    let server = match running {
        Some(s) => s,
        None => {
            let key = format!("{}{}", uuid::Uuid::new_v4().simple(), uuid::Uuid::new_v4().simple());
            let Some(port) = free_port() else { return false };
            let s = Arc::new(Server { port: AtomicU64::new(port as u64), key, ready: AtomicBool::new(false), child: Mutex::new(None) });
            *RUNNING.lock().unwrap() = Some(s.clone());
            save(port, &s.key).await;
            launch(s.clone());
            s
        }
    };
    let until = Instant::now() + Duration::from_secs(60);
    while Instant::now() < until && alive(&server) {
        if server.ready.load(Ordering::SeqCst) {
            return true;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    false
}

fn alive(s: &Arc<Server>) -> bool {
    RUNNING.lock().unwrap().as_ref().is_some_and(|r| Arc::ptr_eq(r, s))
}

pub fn stop() {
    if let Some(s) = RUNNING.lock().unwrap().take() {
        s.ready.store(false, Ordering::SeqCst);
        if let Some(mut c) = s.child.lock().unwrap().take() {
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}

// Runs the server on its own thread; one that crashes is started again a few times
fn launch(server: Arc<Server>) {
    let dir = dir();
    let rt = tokio::runtime::Handle::current();
    std::thread::spawn(move || {
        for tries in 0..=3u64 {
            if tries > 0 {
                std::thread::sleep(Duration::from_millis(1500 * tries));
            }
            if !alive(&server) {
                return;
            }
            let mut port = server.port.load(Ordering::SeqCst) as u16;
            if std::net::TcpListener::bind(("127.0.0.1", port)).is_err() {
                let Some(p) = free_port() else { continue };
                port = p;
                server.port.store(port as u64, Ordering::SeqCst);
                let key = server.key.clone();
                rt.spawn(async move { save(port, &key).await });
            }
            let model = manifest(&dir).and_then(|(v, _)| v["model"].as_str().map(String::from)).unwrap_or_default();
            let mut cmd = std::process::Command::new(dir.join(SERVER));
            cmd.current_dir(&dir)
                .arg("-m")
                .arg(dir.join(model))
                .args(["--host", "127.0.0.1", "--port", &port.to_string(), "--api-key", &server.key])
                .args(["-c", "4096", "-np", "1", "--no-webui"])
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null());
            no_window(&mut cmd);
            let Ok(child) = cmd.spawn() else { continue };
            tie_to_engine(&child);
            *server.child.lock().unwrap() = Some(child);
            let s = server.clone();
            rt.spawn(async move {
                let until = Instant::now() + Duration::from_secs(60);
                while Instant::now() < until && alive(&s) {
                    let up = crate::CLIENT.get(format!("http://127.0.0.1:{port}/health")).timeout(Duration::from_secs(2)).send().await;
                    if up.is_ok_and(|r| r.status().is_success()) {
                        s.ready.store(true, Ordering::SeqCst);
                        return;
                    }
                    tokio::time::sleep(Duration::from_millis(100)).await;
                }
            });
            // wait for it to exit, or for stop() to take it away
            loop {
                std::thread::sleep(Duration::from_millis(400));
                let mut slot = server.child.lock().unwrap();
                if !alive(&server) {
                    if let Some(mut c) = slot.take() {
                        let _ = c.kill();
                        let _ = c.wait();
                    }
                    return;
                }
                if !matches!(slot.as_mut().map(|c| c.try_wait()), Some(Ok(None))) {
                    slot.take();
                    break;
                }
            }
            server.ready.store(false, Ordering::SeqCst);
        }
        // it kept crashing: forget it, so the next dictation tries a fresh start
        let mut r = RUNNING.lock().unwrap();
        if r.as_ref().is_some_and(|x| Arc::ptr_eq(x, &server)) {
            *r = None;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_manifest_only_lists_files_inside_the_folder() {
        let dir = std::env::temp_dir().join(format!("murmint-flux-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join(MANIFEST),
            r#"{"version":"1","model":"m.gguf","files":[{"name":"m.gguf","size":3,"sha256":"x"},{"name":"..\\evil.exe","size":1,"sha256":"y"},{"name":"a/b","size":1,"sha256":"z"}]}"#,
        )
        .unwrap();
        let (_, files) = manifest(&dir).unwrap();
        assert_eq!(files.len(), 1);
        assert!(!present(&dir, &files));
        std::fs::write(dir.join("m.gguf"), b"abc").unwrap();
        assert!(present(&dir, &files));
        std::fs::write(dir.join("m.gguf"), b"abcd").unwrap();
        assert!(!present(&dir, &files), "a file of the wrong size is not installed");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
