mod platform;

use std::sync::LockResult;
use std::time::Instant;

// A quick startpoint for the library, mostly there because
// unwinding up here is ub, + give a good panic message
ctor::declarative::ctor! {
  #[ctor]
  fn ctor() {
    safe_setup();
  }
}


fn get_pkg_name() -> Option<String> {
    let data = std::fs::read("/proc/self/cmdline").ok()?;
    let name = data.split(|&b| b == 0 || b == b':').next()?;
    if name.is_empty() {
        return None;
    }
    Some(String::from_utf8_lossy(name).into_owned())
}


// Make sure that ub cant happen when unwinding
// and provide useful info
fn safe_setup() {
    platform::setup_logging();

    let Some(pkg) = get_pkg_name() else {
        log::error!("Cannot determine package name");
        return;
    };
    // let dir = format!("/data/data/{pkg}/cache/native_libs");
    // if let Err(e) = fs::create_dir_all(&dir) {
    //     error!("create_dir_all {dir:?} failed: {e}");
    //     return;
    // }

    std::panic::set_hook(Box::new(move |panic_info| {
        log::error!("Thread crashed: {}", panic_info);
    }));
    let start = std::panic::catch_unwind(startup);
    if let Err(e) = start {
        if let Ok(err) = e.downcast::<String>() {
            log::error!("Thread crash, error: {err}");
        }
    }
}

fn startup() {
    log::info!("Starting up!");
    let time = Instant::now();
    platform::setup_hooks().unwrap();
    log::info!("Finished hooking in {} ms...", time.elapsed().as_millis());
}

pub trait LockResultExt {
    type Guard;
    fn ignore_poison(self) -> Self::Guard;
}

impl<Guard> LockResultExt for LockResult<Guard> {
    type Guard = Guard;
    fn ignore_poison(self) -> Guard {
        self.unwrap_or_else(|e| e.into_inner())
    }
}
