#![cfg(all(unix, not(target_os = "android")))]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use plotly::Plot;

struct TestDir(PathBuf);

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn opener() -> &'static str {
    if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    }
}

fn opened_file() -> String {
    let bin = PathBuf::from(std::env::var("PATH").unwrap());
    fs::read_to_string(bin.join("opened")).unwrap()
}

#[test]
fn try_show_child() {
    let Ok(mode) = std::env::var("PLOTLY_TRY_SHOW_TEST_MODE") else {
        return;
    };
    let dir = PathBuf::from(std::env::var_os("PLOTLY_TRY_SHOW_TEST_DIR").unwrap());
    let file = dir.join("plot.html");
    let plot = Plot::new();

    match mode.as_str() {
        "missing" => {
            let err = plot.try_show().unwrap_err();
            assert_eq!(err.kind(), std::io::ErrorKind::NotFound);
            let err = plot.try_show_html(&file).unwrap_err();
            assert_eq!(err.kind(), std::io::ErrorKind::NotFound);
            assert!(fs::read_to_string(&file).unwrap().contains("html"));
            assert_temp_files_removed(&dir);
        }
        "failure" => {
            let err = plot.try_show().unwrap_err();
            assert!(err.to_string().contains("no application"), "{err}");
            assert_temp_files_removed(&dir);
            let err = plot.try_show_html(&file).unwrap_err();
            assert!(err.to_string().contains("exit status: 3"), "{err}");
            assert!(file.exists());
        }
        "silent" => {
            let err = plot.try_show_html(&file).unwrap_err();
            assert!(err.to_string().contains("exit status: 3"), "{err}");
        }
        "success" => {
            plot.try_show_html(&file).unwrap();
            assert_eq!(opened_file(), file.to_str().unwrap());
            plot.try_show().unwrap();
            assert!(fs::read_to_string(opened_file()).unwrap().contains("html"));

            let unwritable = dir.join("missing-directory").join("plot.html");
            assert_eq!(
                plot.try_show_html(unwritable).unwrap_err().kind(),
                std::io::ErrorKind::NotFound
            );
        }
        "legacy" => {
            plot.show_html(&file);
            assert_eq!(opened_file(), file.to_str().unwrap());
        }
        "legacy-missing" => {
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| plot.show()));
            assert!(result.is_err());
        }
        _ => panic!("unknown mode"),
    }
}

fn assert_temp_files_removed(dir: &Path) {
    assert_eq!(fs::read_dir(dir.join("tmp")).unwrap().count(), 0);
}

#[test]
fn try_show_reports_browser_errors_and_success() {
    for mode in [
        "missing",
        "failure",
        "silent",
        "success",
        "legacy",
        "legacy-missing",
    ] {
        let path =
            std::env::temp_dir().join(format!("plotly-try-show-{}-{mode}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        let dir = TestDir(path);
        let bin = dir.0.join("bin");
        let tmp = dir.0.join("tmp");
        fs::create_dir_all(&bin).unwrap();
        fs::create_dir_all(&tmp).unwrap();

        if mode != "missing" && mode != "legacy-missing" {
            let body = match mode {
                "failure" => "echo 'no application registered' >&2\nexit 3".to_string(),
                "silent" => "exit 3".to_string(),
                _ => format!("printf '%s' \"$1\" > '{}/opened'", bin.display()),
            };
            let script = bin.join(opener());
            fs::write(&script, format!("#!/bin/sh\n{body}\n")).unwrap();
            fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
        }

        let output = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "try_show_child", "--nocapture"])
            .env("PLOTLY_TRY_SHOW_TEST_MODE", mode)
            .env("PLOTLY_TRY_SHOW_TEST_DIR", &dir.0)
            .env("PATH", &bin)
            .env("TMPDIR", &tmp)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{mode}: {}\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(String::from_utf8_lossy(&output.stdout).contains("1 passed"));
    }
}
