//! Linux input-event-codes.h and xkbcommon-keysyms.h use different number spaces.
//! These are capability labels, not a database of laptop models or Fn positions.
#[derive(Clone, Copy)]
pub struct Special {
    pub name: &'static str,
    pub symbol: u32,
    pub evdev: u32,
    pub binding: Option<&'static str>,
}
pub const SPECIAL: &[Special] = &[
    Special {
        name: "XF86MonBrightnessUp",
        symbol: 0x1008ff02,
        evdev: 225,
        binding: Some("brightness_up"),
    },
    Special {
        name: "XF86MonBrightnessDown",
        symbol: 0x1008ff03,
        evdev: 224,
        binding: Some("brightness_down"),
    },
    Special {
        name: "XF86MonBrightnessCycle",
        symbol: 0x1008ff07,
        evdev: 243,
        binding: Some("brightness_cycle"),
    },
    Special {
        name: "XF86KbdLightOnOff",
        symbol: 0x1008ff04,
        evdev: 228,
        binding: Some("keyboard_light_toggle"),
    },
    Special {
        name: "XF86KbdBrightnessUp",
        symbol: 0x1008ff05,
        evdev: 230,
        binding: Some("keyboard_light_up"),
    },
    Special {
        name: "XF86KbdBrightnessDown",
        symbol: 0x1008ff06,
        evdev: 229,
        binding: Some("keyboard_light_down"),
    },
    Special {
        name: "XF86AudioRaiseVolume",
        symbol: 0x1008ff13,
        evdev: 115,
        binding: Some("volume_up"),
    },
    Special {
        name: "XF86AudioLowerVolume",
        symbol: 0x1008ff11,
        evdev: 114,
        binding: Some("volume_down"),
    },
    Special {
        name: "XF86AudioMute",
        symbol: 0x1008ff12,
        evdev: 113,
        binding: Some("mute"),
    },
    Special {
        name: "XF86AudioMicMute",
        symbol: 0x1008ffb2,
        evdev: 248,
        binding: Some("mic_mute"),
    },
    Special {
        name: "XF86AudioPlay",
        symbol: 0x1008ff14,
        evdev: 164,
        binding: Some("media_play"),
    },
    Special {
        name: "XF86AudioPause",
        symbol: 0x1008ff31,
        evdev: 201,
        binding: Some("media_pause"),
    },
    Special {
        name: "XF86AudioStop",
        symbol: 0x1008ff15,
        evdev: 166,
        binding: Some("media_stop"),
    },
    Special {
        name: "XF86AudioNext",
        symbol: 0x1008ff17,
        evdev: 163,
        binding: Some("media_next"),
    },
    Special {
        name: "XF86AudioPrev",
        symbol: 0x1008ff16,
        evdev: 165,
        binding: Some("media_previous"),
    },
    Special {
        name: "XF86TouchpadToggle",
        symbol: 0x1008ffa9,
        evdev: 530,
        binding: Some("touchpad_toggle"),
    },
    Special {
        name: "XF86Display",
        symbol: 0x1008ff59,
        evdev: 227,
        binding: Some("display_switch"),
    },
    Special {
        name: "XF86WLAN",
        symbol: 0x1008ff95,
        evdev: 238,
        binding: None,
    },
    Special {
        name: "XF86RFKill",
        symbol: 0x1008ffb5,
        evdev: 247,
        binding: None,
    },
    Special {
        name: "XF86Sleep",
        symbol: 0x1008ff2f,
        evdev: 142,
        binding: None,
    },
    Special {
        name: "XF86Suspend",
        symbol: 0x1008ffa7,
        evdev: 205,
        binding: None,
    },
    Special {
        name: "XF86ScreenSaver",
        symbol: 0x1008ff2d,
        evdev: 152,
        binding: None,
    },
    Special {
        name: "XF86TouchpadOn",
        symbol: 0x1008ffb0,
        evdev: 531,
        binding: None,
    },
    Special {
        name: "XF86TouchpadOff",
        symbol: 0x1008ffb1,
        evdev: 532,
        binding: None,
    },
    Special {
        name: "XF86CameraAccessEnable",
        symbol: 0x1008124b,
        evdev: 587,
        binding: None,
    },
    Special {
        name: "XF86CameraAccessDisable",
        symbol: 0x1008124c,
        evdev: 588,
        binding: None,
    },
    Special {
        name: "XF86Fn",
        symbol: 0x100811d0,
        evdev: 464,
        binding: None,
    },
    Special {
        name: "XF86Fn_Esc",
        symbol: 0x100811d1,
        evdev: 465,
        binding: None,
    },
    Special {
        name: "XF86CameraAccessToggle",
        symbol: 0x1008124d,
        evdev: 589,
        binding: None,
    },
];
pub fn function(n: u32) -> Option<u32> {
    (1..=24).contains(&n).then(|| 0xffbe + n - 1)
}
pub fn function_code(n: u32) -> Option<u32> {
    match n {
        1..=10 => Some(58 + n),
        11..=12 => Some(76 + n),
        13..=24 => Some(170 + n),
        _ => None,
    }
}
pub fn evdev_symbol(code: u32) -> Option<u32> {
    match code {
        200 | 207 => Some(0x1008ff14),
        201 => Some(0x1008ff31),
        _ => SPECIAL.iter().find(|k| k.evdev == code).map(|k| k.symbol),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn definitions() {
        assert_eq!(function(24), Some(0xffd5));
        assert_eq!(function_code(12), Some(88));
        assert_eq!(evdev_symbol(225), Some(0x1008ff02));
        assert_eq!(evdev_symbol(0xffff), None);
        for k in SPECIAL {
            assert_eq!(evdev_symbol(k.evdev), Some(k.symbol));
        }
    }
}
