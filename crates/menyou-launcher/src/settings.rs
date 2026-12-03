//! Windows' settings pages, opened through their `ms-settings:` URIs (T19).

use menyou_core::search::{Entry, Kind};

/// Name as Windows 11 shows it, URI, and other words people search for.
const PAGES: &[(&str, &str, &str)] = &[
    ("Settings", "ms-settings:", "control panel preferences"),
    (
        "Display",
        "ms-settings:display",
        "screen resolution brightness scale monitor hdr",
    ),
    ("Night light", "ms-settings:nightlight", "blue light warm"),
    (
        "Sound",
        "ms-settings:sound",
        "audio volume speakers microphone output input",
    ),
    (
        "Volume mixer",
        "ms-settings:apps-volume",
        "audio sound per app",
    ),
    (
        "Notifications",
        "ms-settings:notifications",
        "alerts toasts do not disturb focus",
    ),
    ("Focus", "ms-settings:focus", "focus assist do not disturb"),
    (
        "Power & battery",
        "ms-settings:powersleep",
        "power sleep battery saver screen timeout energy",
    ),
    (
        "Storage",
        "ms-settings:storagesense",
        "disk space drive cleanup",
    ),
    (
        "Multitasking",
        "ms-settings:multitasking",
        "snap windows alt tab virtual desktops",
    ),
    ("Clipboard", "ms-settings:clipboard", "copy paste history"),
    ("Remote Desktop", "ms-settings:remotedesktop", "rdp"),
    (
        "About",
        "ms-settings:about",
        "system info pc name specs version rename",
    ),
    (
        "Bluetooth & devices",
        "ms-settings:bluetooth",
        "bluetooth pair headphones devices",
    ),
    (
        "Printers & scanners",
        "ms-settings:printers",
        "printer scanner",
    ),
    (
        "Mouse",
        "ms-settings:mousetouchpad",
        "pointer cursor speed scroll",
    ),
    (
        "Touchpad",
        "ms-settings:devices-touchpad",
        "trackpad gestures",
    ),
    (
        "Typing",
        "ms-settings:typing",
        "keyboard autocorrect spelling",
    ),
    ("AutoPlay", "ms-settings:autoplay", "usb removable"),
    (
        "Network & internet",
        "ms-settings:network",
        "internet connection",
    ),
    ("Wi-Fi", "ms-settings:network-wifi", "wifi wireless wlan"),
    (
        "Ethernet",
        "ms-settings:network-ethernet",
        "wired lan cable",
    ),
    ("VPN", "ms-settings:network-vpn", "vpn"),
    (
        "Mobile hotspot",
        "ms-settings:network-mobilehotspot",
        "hotspot tethering share",
    ),
    (
        "Airplane mode",
        "ms-settings:network-airplanemode",
        "flight mode",
    ),
    ("Proxy", "ms-settings:network-proxy", "proxy"),
    (
        "Personalization",
        "ms-settings:personalization",
        "customize look",
    ),
    (
        "Background",
        "ms-settings:personalization-background",
        "wallpaper desktop picture",
    ),
    (
        "Colors",
        "ms-settings:colors",
        "accent dark mode light mode theme transparency",
    ),
    ("Themes", "ms-settings:themes", "theme"),
    (
        "Lock screen",
        "ms-settings:lockscreen",
        "lock screen picture",
    ),
    ("Fonts", "ms-settings:fonts", "font typeface"),
    ("Start", "ms-settings:personalization-start", "start menu"),
    ("Taskbar", "ms-settings:taskbar", "taskbar"),
    (
        "Apps",
        "ms-settings:appsfeatures",
        "installed apps uninstall programs remove",
    ),
    (
        "Default apps",
        "ms-settings:defaultapps",
        "default browser file types open with",
    ),
    (
        "Startup apps",
        "ms-settings:startupapps",
        "startup autostart boot launch login",
    ),
    (
        "Optional features",
        "ms-settings:optionalfeatures",
        "features",
    ),
    (
        "Accounts",
        "ms-settings:yourinfo",
        "account profile user microsoft account",
    ),
    (
        "Sign-in options",
        "ms-settings:signinoptions",
        "password pin windows hello fingerprint face",
    ),
    ("Email & accounts", "ms-settings:emailandaccounts", "mail"),
    (
        "Family & other users",
        "ms-settings:otherusers",
        "users add user",
    ),
    ("Date & time", "ms-settings:dateandtime", "clock time zone"),
    (
        "Language & region",
        "ms-settings:regionlanguage",
        "language keyboard layout region format locale",
    ),
    ("Speech", "ms-settings:speech", "voice"),
    ("Gaming", "ms-settings:gaming-gamebar", "game bar xbox"),
    (
        "Game Mode",
        "ms-settings:gaming-gamemode",
        "game performance",
    ),
    (
        "Accessibility",
        "ms-settings:easeofaccess",
        "ease of access",
    ),
    (
        "Text size",
        "ms-settings:easeofaccess-display",
        "bigger text font size",
    ),
    ("Magnifier", "ms-settings:easeofaccess-magnifier", "zoom"),
    (
        "Narrator",
        "ms-settings:easeofaccess-narrator",
        "screen reader",
    ),
    (
        "Privacy & security",
        "ms-settings:privacy",
        "privacy permissions",
    ),
    ("Location", "ms-settings:privacy-location", "gps"),
    ("Camera", "ms-settings:privacy-webcam", "webcam permission"),
    (
        "Microphone",
        "ms-settings:privacy-microphone",
        "mic permission",
    ),
    (
        "Windows Security",
        "ms-settings:windowsdefender",
        "antivirus defender firewall virus",
    ),
    (
        "For developers",
        "ms-settings:developers",
        "developer mode sudo",
    ),
    (
        "Windows Update",
        "ms-settings:windowsupdate",
        "update upgrade patches",
    ),
    (
        "Recovery",
        "ms-settings:recovery",
        "reset this pc restore advanced startup",
    ),
    (
        "Activation",
        "ms-settings:activation",
        "product key license",
    ),
    (
        "Troubleshoot",
        "ms-settings:troubleshoot",
        "troubleshooter fix problems",
    ),
];

/// The settings pages as launcher entries.
pub fn entries() -> Vec<Entry> {
    PAGES
        .iter()
        .map(|&(name, uri, keywords)| Entry {
            id: uri.to_owned(),
            name: name.to_owned(),
            detail: String::new(),
            keywords: keywords.split_whitespace().map(str::to_owned).collect(),
            kind: Kind::Setting,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_page_is_a_settings_uri_and_unique() {
        let entries = entries();
        for e in &entries {
            assert!(e.id.starts_with("ms-settings:"), "{}", e.id);
        }
        let mut ids: Vec<&str> = entries.iter().map(|e| e.id.as_str()).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), entries.len());
    }
}
