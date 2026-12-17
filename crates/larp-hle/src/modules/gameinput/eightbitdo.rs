//! 8BitDo pads in a mode XInput does not read: DirectInput over USB, or
//! Bluetooth. Plugged in that way an 8BitDo pad is a plain HID game
//! controller (vendor 0x2DC8), not an Xbox one, so only SDL reads it
//! (`super::sdl`), and SDL's HIDAPI driver for 8BitDo knows the Ultimate 2C
//! Wired (0x301D) only from SDL 3.4.22.
//!
//! This module reads nothing from the pads. It finds them among the HID
//! devices present and says in the log whether the host's pads reader opened
//! them and, when not, what reads them: SDL3 3.4.22 or newer (Runtimes), or
//! the pad's own X-input mode, in which XInput reads it as an Xbox pad.
//!
//! An 8BitDo pad in X-input mode shows up as Microsoft's (045E:028E), or as
//! 8BitDo's with an `IG_` HID collection that XInput reads; neither is
//! reported here. Neither is an 8BitDo product this list does not name
//! (keyboards, receivers, pads SDL has no 8BitDo driver for).

use std::collections::BTreeSet;

/// 8BitDo's USB vendor id.
pub(super) const VENDOR: u16 = 0x2DC8;

/// The 8BitDo pads SDL's HIDAPI driver reads, by USB product id in their
/// non-XInput mode, with 8BitDo's names (SDL's `usb_ids.h`,
/// `SDL_hidapi_8bitdo.c`).
const PRODUCTS: [(u16, &str); 14] = [
    (0x6000, "8BitDo SF30 Pro"),
    (0x6100, "8BitDo SF30 Pro"),
    (0x6001, "8BitDo SN30 Pro"),
    (0x6101, "8BitDo SN30 Pro"),
    (0x6003, "8BitDo Pro 2"),
    (0x6006, "8BitDo Pro 2"),
    (0x6009, "8BitDo Pro 3"),
    (0x6011, "8BitDo Ultimate 2"),
    (0x6012, "8BitDo Ultimate 2 Wireless"),
    (0x301B, "8BitDo Ultimate 2C Wireless"),
    (0x301C, "8BitDo Ultimate 2C Wireless (2.4G)"),
    (0x301D, "8BitDo Ultimate 2C Wired"),
    (0x202F, "8BitDo Ultimate 3"),
    (0x2067, "8BitDo Ultimate 3C+"),
];

/// An 8BitDo pad, by product id.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Pad {
    pub(super) product: u16,
}

impl Pad {
    /// The pad this vendor and product id name, if it is one of [`PRODUCTS`].
    pub(super) fn of(vendor: u16, product: u16) -> Option<Pad> {
        (vendor == VENDOR && PRODUCTS.iter().any(|&(id, _)| id == product))
            .then_some(Pad { product })
    }

    pub(super) fn name(self) -> &'static str {
        PRODUCTS
            .iter()
            .find(|&&(id, _)| id == self.product)
            .map_or("8BitDo controller", |&(_, name)| name)
    }
}

impl std::fmt::Display for Pad {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} ({VENDOR:04X}:{:04X})", self.name(), self.product)
    }
}

/// The 8BitDo pad a HID device path names: `vid_2dc8&pid_301d` over USB,
/// `vid&00022dc8_pid&301b` over Bluetooth. `None` for any other device, and
/// for an `IG_` collection, which is an XInput pad's and XInput's to read.
pub(super) fn in_path(path: &str) -> Option<Pad> {
    let path = path.to_ascii_lowercase();
    if path.contains("&ig_") {
        return None;
    }
    let hex = |key: &str| -> Option<u16> {
        let at = path.find(key)? + key.len();
        u16::from_str_radix(path.get(at..at + 4)?, 16).ok()
    };
    let vendor = hex("vid_")
        .or_else(|| hex("vid&0002"))
        .or_else(|| hex("vid&0001"))?;
    let product = hex("pid_").or_else(|| hex("pid&"))?;
    Pad::of(vendor, product)
}

/// The 8BitDo pads among these HID device paths, once each however many
/// collections a pad has.
pub(super) fn among<S: AsRef<str>>(paths: impl IntoIterator<Item = S>) -> Vec<Pad> {
    paths
        .into_iter()
        .filter_map(|path| in_path(path.as_ref()))
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

/// The pads present that SDL did not open, given the vendor and product id
/// of each pad SDL opened.
pub(super) fn unread(present: &[Pad], opened: &[(u16, u16)]) -> Vec<Pad> {
    present
        .iter()
        .copied()
        .filter(|pad| !opened.contains(&(VENDOR, pad.product)))
        .collect()
}

/// What reads the pad when the reader in use does not.
const REMEDY: &str = "SDL3 3.4.22 or newer reads it (install SDL3 under Runtimes, or name its \
     folder in LARP_SDL_PATH), or switch the pad to its X-input mode so XInput reads it as an \
     Xbox pad";

/// The 8BitDo pads present now.
#[cfg(windows)]
pub(super) fn present() -> Vec<Pad> {
    among(
        super::playstation::hid_paths()
            .iter()
            .map(|path| String::from_utf16_lossy(path)),
    )
}

/// Says in the log which 8BitDo pads XInput, the reader in use, leaves
/// unread. On a thread of its own: the HID scan never delays the title.
#[cfg(windows)]
pub(super) fn note_xinput(why: &'static str) {
    std::thread::spawn(move || {
        larp_tracy::thread_name("gameinput: 8bitdo");
        for pad in present() {
            tracing::warn!(
                "host pads: {pad} is connected, but XInput does not read it in this mode \
                 ({why}): {REMEDY}"
            );
        }
    });
}

/// Says in the log which 8BitDo pads SDL (`what`, its version and path)
/// opened and which it did not, given the vendor and product id of each pad
/// it opened.
#[cfg(windows)]
pub(super) fn note_sdl(what: &str, opened: &[(u16, u16)]) {
    let present = present();
    let unread = unread(&present, opened);
    for pad in present.iter().filter(|pad| !unread.contains(pad)) {
        tracing::info!("host pads: {pad} read through {what}");
    }
    for pad in unread {
        tracing::warn!("host pads: {pad} is connected, but {what} did not open it: {REMEDY}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIRED: &str =
        r"\\?\hid#vid_2dc8&pid_301d#6&15deef15&0&0000#{4d1e55b2-f16f-11cf-88cb-001111000030}";

    #[test]
    fn usb_and_bluetooth_paths_name_the_pad() {
        assert_eq!(in_path(WIRED), Some(Pad { product: 0x301D }));
        assert_eq!(
            in_path(
                r"\\?\HID#VID_2DC8&PID_6003&COL01#7&1a2b3c&0&0000#{4d1e55b2-f16f-11cf-88cb-001111000030}"
            ),
            Some(Pad { product: 0x6003 })
        );
        assert_eq!(
            in_path(
                r"\\?\hid#{00001124-0000-1000-8000-00805f9b34fb}_vid&00022dc8_pid&301b&col01#8&2b&0&0000#{4d1e55b2-f16f-11cf-88cb-001111000030}"
            ),
            Some(Pad { product: 0x301B })
        );
    }

    #[test]
    fn xinput_collections_other_vendors_and_unknown_products_are_left_out() {
        // X-input mode: XInput reads these.
        assert_eq!(
            in_path(r"\\?\hid#vid_2dc8&pid_3106&ig_00#7&1&0&0000#{guid}"),
            None
        );
        assert_eq!(
            in_path(r"\\?\hid#vid_045e&pid_028e&ig_00#7&1&0&0000#{guid}"),
            None
        );
        // Sony's are the PlayStation reader's.
        assert_eq!(
            in_path(r"\\?\hid#vid_054c&pid_0ce6#7&1&0&0000#{guid}"),
            None
        );
        // An 8BitDo device that is not a pad this module knows (a keyboard).
        assert_eq!(
            in_path(r"\\?\hid#vid_2dc8&pid_5200&col01#7&1&0&0000#{guid}"),
            None
        );
        assert_eq!(in_path("not a device path"), None);
    }

    #[test]
    fn a_pad_with_several_collections_counts_once() {
        let paths = [
            r"\\?\hid#vid_2dc8&pid_301d&col01#7&1&0&0000#{guid}",
            r"\\?\hid#vid_2dc8&pid_301d&col02#7&1&0&0001#{guid}",
            r"\\?\hid#vid_054c&pid_0ce6#7&1&0&0000#{guid}",
        ];
        assert_eq!(among(paths), [Pad { product: 0x301D }]);
    }

    #[test]
    fn unread_is_what_sdl_did_not_open() {
        let wired = Pad { product: 0x301D };
        let pro2 = Pad { product: 0x6003 };
        let present = [wired, pro2];
        assert_eq!(unread(&present, &[]), present);
        assert_eq!(unread(&present, &[(VENDOR, 0x301D)]), [pro2]);
        // Same product id from another vendor is not the 8BitDo pad.
        assert_eq!(
            unread(&present, &[(0x045E, 0x301D), (VENDOR, 0x6003)]),
            [wired]
        );
        assert!(unread(&present, &[(VENDOR, 0x6003), (VENDOR, 0x301D)]).is_empty());
    }

    #[test]
    fn the_log_names_the_pad_and_its_ids() {
        assert_eq!(
            Pad { product: 0x301D }.to_string(),
            "8BitDo Ultimate 2C Wired (2DC8:301D)"
        );
    }
}
