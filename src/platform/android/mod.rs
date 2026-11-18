mod hooks;

use super::errors::HookError;
use libc::c_void;
use plt_rs::{collect_modules, DynamicLibrary};

pub fn setup_logging() {
    android_logger::init_once(
        android_logger::Config::default()
        .with_tag("mcbe_r")
        .with_max_level(log::LevelFilter::Trace),
    );
}

// Setup asset hooks
pub fn setup_hooks() -> Result<(), HookError> {
    const LIBNAME: &str = "libminecraftpe.so";

    let lib_entry = match find_lib(LIBNAME) {
        Some(lib) => lib,
        None => return Err(HookError::MissingLib(LIBNAME.to_string())),
    };
    let dyn_lib = match DynamicLibrary::initialize(lib_entry) {
        Ok(lib) => lib,
        Err(e) => return Err(HookError::OsError(format!("{e}"))),
    };

    replace_plt_functions(
        &dyn_lib,
        &[
            ("AAssetManager_open", hooks::asset_open as *const _),
            ("AAsset_read", hooks::asset_read as *const _),
            ("AAsset_close", hooks::asset_close as *const _),
            ("AAsset_seek", hooks::asset_seek as *const _),
            ("AAsset_seek64", hooks::asset_seek64 as *const _),
            ("AAsset_getLength", hooks::asset_length as *const _),
            ("AAsset_getLength64", hooks::asset_length64 as *const _),
            ("AAsset_getRemainingLength", hooks::asset_remaining as *const _),
            ("AAsset_getRemainingLength64", hooks::asset_remaining64 as *const _,),
            ("AAsset_openFileDescriptor", hooks::asset_fd_dummy as *const _,),
            ("AAsset_openFileDescriptor64", hooks::asset_fd_dummy64 as *const _,),
            ("AAsset_getBuffer", hooks::asset_get_buffer as *const _),
            ("AAsset_isAllocated", hooks::asset_is_alloc as *const _),
        ],
    )?;
    log::info!("Finished Hooking");
    Ok(())
}

fn find_lib<'a>(target_name: &str) -> Option<plt_rs::LoadedLibrary<'a>> {
    let loaded_modules = collect_modules();
    loaded_modules
        .into_iter()
        .find(|lib| lib.name().contains(target_name))
}

fn replace_plt_functions(
    dyn_lib: &DynamicLibrary,
    functions: &[(&str, *const ())],
) -> Result<(), HookError> {
    let base_addr = dyn_lib.library().addr();
    for (fn_name, replacement) in functions {
        let Some(fn_plt) = dyn_lib.try_find_function(fn_name) else {
            log::warn!("Missing symbol: {fn_name}");
            continue;
        };
        log::info!("Hooking {}...", fn_name);
        replace_plt_function(base_addr, fn_plt.r_offset as usize, *replacement)?;
    }
    log::info!("Hooked {} functions.", functions.len());
    Ok(())
}

fn replace_plt_function(
    base_addr: usize,
    offset: usize,
    replacement: *const (),
) -> Result<(), HookError> {
    let plt_fn_ptr = (base_addr + offset) as *mut *mut c_void;
    let page_size = page_size::get();
    let plt_page = ((plt_fn_ptr as usize / page_size) * page_size) as *mut c_void;
    unsafe {
        // Set the memory page to read, write
        let prot_res = libc::mprotect(plt_page, page_size, libc::PROT_WRITE | libc::PROT_READ);
        if prot_res != 0 {
            return Err(HookError::OsError(
                "Mprotect error on setting rw".to_string(),
            ));
        }
        plt_fn_ptr.write(replacement as *mut _);
        let prot_res = libc::mprotect(plt_page, page_size, libc::PROT_READ);
        if prot_res != 0 {
            return Err(HookError::OsError(
                "Mprotect error on setting read only".to_string(),
            ));
        }
        Ok(())
    }
}
