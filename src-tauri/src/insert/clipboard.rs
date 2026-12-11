//! Win32 clipboard access with full-fidelity snapshot/restore.

use std::time::Duration;

use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, EnumClipboardFormats, GetClipboardData, GetClipboardSequenceNumber,
    OpenClipboard, RegisterClipboardFormatW, SetClipboardData,
};
use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock};
use windows::core::w;

use super::InsertError;

const CF_UNICODETEXT: u32 = 13;
/// Formats whose handles are GDI objects, not HGLOBAL memory. They are
/// skipped; Windows re-synthesizes them from the memory formats (e.g.
/// CF_BITMAP from CF_DIB).
const NON_MEMORY_FORMATS: &[u32] = &[
    2,    // CF_BITMAP
    3,    // CF_METAFILEPICT
    9,    // CF_PALETTE
    14,   // CF_ENHMETAFILE
    0x80, // CF_OWNERDISPLAY
    0x82, // CF_DSPBITMAP
    0x83, // CF_DSPMETAFILEPICT
    0x8E, // CF_DSPENHMETAFILE
];
/// Skip snapshotting absurdly large clipboards rather than stall dictation.
const MAX_SNAPSHOT_BYTES: usize = 64 * 1024 * 1024;

/// Holds the clipboard open; closes it on drop, even on early return.
struct OpenGuard;

impl OpenGuard {
    fn open() -> Result<Self, InsertError> {
        // Another process may hold the clipboard briefly; retry a few times.
        for _ in 0..20 {
            if unsafe { OpenClipboard(None) }.is_ok() {
                return Ok(Self);
            }
            std::thread::sleep(Duration::from_millis(15));
        }
        Err(InsertError::ClipboardBusy)
    }
}

impl Drop for OpenGuard {
    fn drop(&mut self) {
        let _ = unsafe { CloseClipboard() };
    }
}

pub fn sequence_number() -> u32 {
    unsafe { GetClipboardSequenceNumber() }
}

fn is_gdi_handle(format: u32) -> bool {
    NON_MEMORY_FORMATS.contains(&format) || (0x200..=0x3FF).contains(&format)
}

/// Copies bytes into a new movable global memory block.
fn alloc_global(bytes: &[u8]) -> Result<HGLOBAL, InsertError> {
    unsafe {
        let mem = GlobalAlloc(GMEM_MOVEABLE, bytes.len().max(1))
            .map_err(|e| InsertError::Failed(e.message()))?;
        let ptr = GlobalLock(mem) as *mut u8;
        if ptr.is_null() {
            let _ = GlobalFree(Some(mem));
            return Err(InsertError::Failed("GlobalLock failed".into()));
        }
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), ptr, bytes.len());
        let _ = GlobalUnlock(mem);
        Ok(mem)
    }
}

/// Transfers `bytes` to the open clipboard under `format`.
fn put(format: u32, bytes: &[u8]) -> Result<(), InsertError> {
    let mem = alloc_global(bytes)?;
    unsafe {
        if SetClipboardData(format, Some(HANDLE(mem.0))).is_err() {
            // Ownership was not transferred; free it ourselves.
            let _ = GlobalFree(Some(mem));
            return Err(InsertError::Failed("SetClipboardData failed".into()));
        }
    }
    Ok(())
}

/// Replaces the clipboard with `text`. When `private` is set, the content is
/// excluded from Windows clipboard history and cloud clipboard sync.
/// Returns the clipboard sequence number after the change.
pub fn set_text(text: &str, private: bool) -> Result<u32, InsertError> {
    let mut utf16: Vec<u16> = text.encode_utf16().collect();
    utf16.push(0);
    let bytes: Vec<u8> = utf16.iter().flat_map(|u| u.to_le_bytes()).collect();

    let guard = OpenGuard::open()?;
    unsafe { EmptyClipboard() }.map_err(|e| InsertError::Failed(e.message()))?;
    put(CF_UNICODETEXT, &bytes)?;
    if private {
        let zero = 0u32.to_le_bytes();
        unsafe {
            let history = RegisterClipboardFormatW(w!("CanIncludeInClipboardHistory"));
            let cloud = RegisterClipboardFormatW(w!("CanUploadToCloudClipboard"));
            let monitor = RegisterClipboardFormatW(w!("ExcludeClipboardContentFromMonitorProcessing"));
            for format in [history, cloud, monitor].into_iter().filter(|&f| f != 0) {
                let _ = put(format, &zero);
            }
        }
    }
    drop(guard);
    Ok(sequence_number())
}

/// A copy of every memory-backed clipboard format.
pub struct Snapshot {
    formats: Vec<(u32, Vec<u8>)>,
}

impl Snapshot {
    pub fn capture() -> Result<Self, InsertError> {
        let _guard = OpenGuard::open()?;
        let mut formats = Vec::new();
        let mut total = 0usize;
        let mut format = 0u32;
        loop {
            format = unsafe { EnumClipboardFormats(format) };
            if format == 0 {
                break;
            }
            if is_gdi_handle(format) {
                continue;
            }
            let Ok(handle) = (unsafe { GetClipboardData(format) }) else { continue };
            if handle.is_invalid() {
                continue;
            }
            let mem = HGLOBAL(handle.0);
            unsafe {
                let size = GlobalSize(mem);
                if size == 0 {
                    continue;
                }
                total += size;
                if total > MAX_SNAPSHOT_BYTES {
                    log::info!("clipboard too large to snapshot; it will not be restored");
                    return Err(InsertError::Failed("clipboard too large".into()));
                }
                let ptr = GlobalLock(mem) as *const u8;
                if ptr.is_null() {
                    continue;
                }
                let bytes = std::slice::from_raw_parts(ptr, size).to_vec();
                let _ = GlobalUnlock(mem);
                formats.push((format, bytes));
            }
        }
        Ok(Self { formats })
    }

    /// Restores the snapshot. An empty snapshot empties the clipboard, which
    /// is the faithful restoration of an empty clipboard.
    pub fn restore(self) -> Result<(), InsertError> {
        let _guard = OpenGuard::open()?;
        unsafe { EmptyClipboard() }.map_err(|e| InsertError::Failed(e.message()))?;
        for (format, bytes) in &self.formats {
            if let Err(e) = put(*format, bytes) {
                log::debug!("could not restore clipboard format {format}: {e}");
            }
        }
        Ok(())
    }
}
