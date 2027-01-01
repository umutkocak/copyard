//! This computer among the devices of the user.

/// The kind of system, in a word that other devices know too.
pub const SYSTEM: &str = if cfg!(windows) {
    "windows"
} else if cfg!(target_os = "macos") {
    "macos"
} else {
    "linux"
};

/// The name the user or the maker gave the computer.
pub fn name() -> String {
    let name = own_name().map(|name| name.trim().to_owned()).filter(|name| !name.is_empty());
    name.unwrap_or_else(|| "Computer".to_owned())
}

#[cfg(windows)]
fn own_name() -> Option<String> {
    std::env::var("COMPUTERNAME").ok()
}

#[cfg(target_os = "macos")]
fn own_name() -> Option<String> {
    let output =
        std::process::Command::new("/usr/sbin/scutil").args(["--get", "ComputerName"]).output().ok()?;
    String::from_utf8(output.stdout).ok()
}

#[cfg(target_os = "linux")]
fn own_name() -> Option<String> {
    let pretty = std::fs::read_to_string("/etc/machine-info").ok().and_then(|info| {
        let name = info.lines().find_map(|line| line.strip_prefix("PRETTY_HOSTNAME="))?;
        Some(name.trim_matches('"').to_owned())
    });
    pretty.filter(|name| !name.is_empty()).or_else(|| std::fs::read_to_string("/etc/hostname").ok())
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_computer_has_a_name() {
        let name = super::name();
        assert!(!name.is_empty() && !name.contains('\n'));
    }
}
