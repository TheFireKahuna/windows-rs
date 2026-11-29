//! Reads the system's animation and input-timing preferences.

use core::ffi::c_void;
use windows_core::{Error, Result};

windows_core::link!("user32.dll" "system" fn SystemParametersInfoW(action: u32, param: u32, value: *mut c_void, flags: u32) -> i32);
windows_core::link!("user32.dll" "system" fn GetDoubleClickTime() -> u32);

const SPI_GETMENUSHOWDELAY: u32 = 0x006A;
const SPI_GETCLIENTAREAANIMATION: u32 = 0x1042;

/// Returns whether Windows enables animations inside application windows.
///
/// # Errors
///
/// Returns the system error when `SPI_GETCLIENTAREAANIMATION` fails.
pub fn client_area_animations() -> Result<bool> {
    let mut enabled = 0i32;
    // SAFETY: SPI_GETCLIENTAREAANIMATION writes one BOOL into the live stack destination.
    if unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&raw mut enabled).cast(), 0) } == 0 {
        return Err(Error::from_thread());
    }
    Ok(enabled != 0)
}

/// Returns the longest gap, in milliseconds, the system accepts between the two clicks of a
/// double click. The system's own tooltip control waits this long before showing a description.
#[must_use]
pub fn double_click_time() -> u32 {
    // SAFETY: takes no argument and writes through no pointer.
    unsafe { GetDoubleClickTime() }
}

/// Returns how long, in milliseconds, the pointer rests on a submenu item before its submenu
/// opens.
///
/// # Errors
///
/// Returns the system error when `SPI_GETMENUSHOWDELAY` fails.
pub fn menu_show_delay() -> Result<u32> {
    let mut delay = 0u32;
    // SAFETY: SPI_GETMENUSHOWDELAY writes one DWORD into the live stack destination.
    if unsafe { SystemParametersInfoW(SPI_GETMENUSHOWDELAY, 0, (&raw mut delay).cast(), 0) } == 0 {
        return Err(Error::from_thread());
    }
    Ok(delay)
}
