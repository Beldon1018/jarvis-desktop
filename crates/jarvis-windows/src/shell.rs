//! Windows shell 集成。

#[cfg(windows)]
pub fn open_path(path: &std::path::Path) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    use windows::core::PCWSTR;
    use windows::Win32::UI::Shell::{
        SHOpenWithDialog, ShellExecuteExW, OAIF_EXEC, OPENASINFO, SEE_MASK_FLAG_NO_UI,
        SHELLEXECUTEINFOW,
    };
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let mut wide: Vec<u16> = path.as_os_str().encode_wide().collect();
    wide.push(0);
    let mut info = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_FLAG_NO_UI,
        lpVerb: windows::core::w!("open"),
        lpFile: PCWSTR(wide.as_ptr()),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    open_path_result(path, unsafe { ShellExecuteExW(&mut info) }, || unsafe {
        SHOpenWithDialog(
            None,
            &OPENASINFO {
                pcszFile: PCWSTR(wide.as_ptr()),
                oaifInFlags: OAIF_EXEC,
                ..Default::default()
            },
        )
    })
}

#[cfg(windows)]
fn open_path_result(
    path: &std::path::Path,
    result: windows::core::Result<()>,
    choose: impl FnOnce() -> windows::core::Result<()>,
) -> Result<(), String> {
    use windows::Win32::Foundation::{ERROR_CANCELLED, ERROR_NO_ASSOCIATION};
    let result = match result {
        Err(error)
            if error.code() == windows::core::HRESULT::from_win32(ERROR_NO_ASSOCIATION.0)
                && path.is_file() =>
        {
            choose()
        }
        other => other,
    };
    match result {
        Err(error)
            if error.code() == windows::core::HRESULT::from_win32(ERROR_CANCELLED.0) =>
        {
            Ok(())
        }
        other => other.map_err(|_| {
            "无法打开，请检查文件位置和默认应用 / Could not open. Check the file location and default apps."
                .to_string()
        }),
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use windows::Win32::Foundation::{
        ERROR_ACCESS_DENIED, ERROR_CANCELLED, ERROR_FILE_NOT_FOUND, ERROR_NO_ASSOCIATION,
    };

    fn error(code: windows::Win32::Foundation::WIN32_ERROR) -> windows::core::Error {
        windows::core::Error::from_hresult(windows::core::HRESULT::from_win32(code.0))
    }

    #[test]
    fn unassociated_files_offer_open_with_and_cancellation_is_normal() {
        let path = std::env::temp_dir().join(format!(
            "贾维斯 无关联-{}.jarvis-open-test",
            std::process::id()
        ));
        std::fs::write(&path, b"fixture").unwrap();
        let mut offered = false;
        let result = open_path_result(&path, Err(error(ERROR_NO_ASSOCIATION)), || {
            offered = true;
            Ok(())
        });
        assert!(offered);
        assert!(result.is_ok());
        let result = open_path_result(&path, Err(error(ERROR_CANCELLED)), || unreachable!());
        assert!(result.is_ok());
        let result = open_path_result(&path, Err(error(ERROR_FILE_NOT_FOUND)), || unreachable!());
        assert!(result.is_err());
        let result = open_path_result(&path, Err(error(ERROR_ACCESS_DENIED)), || unreachable!());
        assert!(result.is_err());
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn missing_path_does_not_offer_open_with() {
        let path = std::env::temp_dir().join("jarvis-pagefile-9e8da9c2.jarvis-open-test");
        let result = open_path_result(&path, Err(error(ERROR_NO_ASSOCIATION)), || {
            panic!("missing path must not open the chooser")
        });
        assert!(result.is_err());
    }
}
