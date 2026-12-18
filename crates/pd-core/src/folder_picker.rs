use std::path::{Path, PathBuf};

/// Opens a native folder selection dialog (modern Windows Explorer Folder Picker via `IFileOpenDialog`).
/// Returns `None` if cancelled by the user or unsupported on the current platform.
#[cfg(windows)]
pub fn pick_folder_dialog(initial_dir: Option<&Path>, title: Option<&str>) -> Option<PathBuf> {
    use std::ffi::c_void;
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::core::{GUID, HRESULT, PCWSTR, PWSTR};
    use windows_sys::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_INPROC_SERVER,
        COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE,
    };
    use windows_sys::Win32::UI::Shell::{
        SHCreateItemFromParsingName, FOS_FORCEFILESYSTEM, FOS_PATHMUSTEXIST, FOS_PICKFOLDERS,
    };

    const CLSID_FILE_OPEN_DIALOG: GUID = GUID::from_u128(0xDC1C5A9C_E88A_4DDE_A5A1_60F82A20AEF7);
    const IID_I_FILE_OPEN_DIALOG: GUID = GUID::from_u128(0xD57C7288_D4AD_4768_BE02_9D969532D960);
    const IID_I_SHELL_ITEM: GUID = GUID::from_u128(0x43826D1E_E718_42EE_BC55_A1E261C37BFE);
    const SIGDN_FILESYSPATH: i32 = 0x8005_8000u32 as i32;

    #[repr(C)]
    struct ComPtr {
        vtbl: *const *const c_void,
    }

    fn to_wide(s: &std::ffi::OsStr) -> Vec<u16> {
        s.encode_wide().chain(std::iter::once(0)).collect()
    }

    unsafe {
        let co_hr = CoInitializeEx(
            std::ptr::null(),
            (COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) as u32,
        );
        let should_uninit = co_hr == 0 || co_hr == 1; // S_OK or S_FALSE

        let result = (|| -> Option<PathBuf> {
            let mut dlg_raw: *mut c_void = std::ptr::null_mut();
            let hr = CoCreateInstance(
                &CLSID_FILE_OPEN_DIALOG,
                std::ptr::null_mut(),
                CLSCTX_INPROC_SERVER,
                &IID_I_FILE_OPEN_DIALOG,
                &mut dlg_raw,
            );
            if hr < 0 || dlg_raw.is_null() {
                return None;
            }
            let dlg = dlg_raw as *mut ComPtr;
            let vtbl = (*dlg).vtbl;

            // VTable slots verified from Windows SDK ShObjIdl_core.h (IFileOpenDialogVtbl):
            // 2: Release, 3: Show, 9: SetOptions, 10: GetOptions, 12: SetFolder, 17: SetTitle, 20: GetResult
            let release: unsafe extern "system" fn(*mut c_void) -> u32 =
                std::mem::transmute(*vtbl.add(2));
            let show: unsafe extern "system" fn(*mut c_void, *mut c_void) -> HRESULT =
                std::mem::transmute(*vtbl.add(3));
            let set_options: unsafe extern "system" fn(*mut c_void, u32) -> HRESULT =
                std::mem::transmute(*vtbl.add(9));
            let get_options: unsafe extern "system" fn(*mut c_void, *mut u32) -> HRESULT =
                std::mem::transmute(*vtbl.add(10));
            let set_folder: unsafe extern "system" fn(*mut c_void, *mut c_void) -> HRESULT =
                std::mem::transmute(*vtbl.add(12));
            let set_title: unsafe extern "system" fn(*mut c_void, PCWSTR) -> HRESULT =
                std::mem::transmute(*vtbl.add(17));
            let get_result: unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> HRESULT =
                std::mem::transmute(*vtbl.add(20));

            let mut picked: Option<PathBuf> = None;

            let mut opts: u32 = 0;
            if get_options(dlg_raw, &mut opts) >= 0 {
                let _ = set_options(
                    dlg_raw,
                    opts | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST,
                );
            }

            if let Some(t) = title {
                let wtitle = to_wide(std::ffi::OsStr::new(t));
                let _ = set_title(dlg_raw, wtitle.as_ptr());
            }

            if let Some(dir) = initial_dir.filter(|p| p.exists()) {
                let wdir = to_wide(dir.as_os_str());
                let mut folder_item: *mut c_void = std::ptr::null_mut();
                if SHCreateItemFromParsingName(
                    wdir.as_ptr(),
                    std::ptr::null_mut(),
                    &IID_I_SHELL_ITEM,
                    &mut folder_item,
                ) >= 0
                    && !folder_item.is_null()
                {
                    let _ = set_folder(dlg_raw, folder_item);
                    let item_vtbl = (*(folder_item as *mut ComPtr)).vtbl;
                    let item_release: unsafe extern "system" fn(*mut c_void) -> u32 =
                        std::mem::transmute(*item_vtbl.add(2));
                    item_release(folder_item);
                }
            }

            if show(dlg_raw, std::ptr::null_mut()) >= 0 {
                let mut res_item: *mut c_void = std::ptr::null_mut();
                if get_result(dlg_raw, &mut res_item) >= 0 && !res_item.is_null() {
                    let item_vtbl = (*(res_item as *mut ComPtr)).vtbl;
                    let item_release: unsafe extern "system" fn(*mut c_void) -> u32 =
                        std::mem::transmute(*item_vtbl.add(2));
                    // IShellItemVtbl slot 5: GetDisplayName(SIGDN, LPWSTR*)
                    let get_display_name: unsafe extern "system" fn(
                        *mut c_void,
                        i32,
                        *mut PWSTR,
                    ) -> HRESULT = std::mem::transmute(*item_vtbl.add(5));
                    let mut raw_path: PWSTR = std::ptr::null_mut();
                    if get_display_name(res_item, SIGDN_FILESYSPATH, &mut raw_path) >= 0
                        && !raw_path.is_null()
                    {
                        let mut len = 0usize;
                        while *raw_path.add(len) != 0 {
                            len += 1;
                        }
                        let slice = std::slice::from_raw_parts(raw_path, len);
                        picked = Some(PathBuf::from(String::from_utf16_lossy(slice)));
                        CoTaskMemFree(raw_path as *const c_void);
                    }
                    item_release(res_item);
                }
            }

            release(dlg_raw);
            picked
        })();

        if should_uninit {
            CoUninitialize();
        }
        result
    }
}

#[cfg(not(windows))]
pub fn pick_folder_dialog(_initial_dir: Option<&Path>, _title: Option<&str>) -> Option<PathBuf> {
    None
}
