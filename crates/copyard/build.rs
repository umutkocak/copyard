//! Gives the Windows program its icon and what the Explorer shows about it. The manifest comes
//! from GPUI.

use std::{env, error::Error, fs, path::PathBuf};

fn main() -> Result<(), Box<dyn Error>> {
    const ICON: &str = "assets/app/copyard.ico";
    println!("cargo:rerun-if-changed={ICON}");
    if env::var_os("CARGO_CFG_WINDOWS").is_none() {
        return Ok(());
    }
    // The icon lies next to the script, so no path has to be written into it.
    let dir = PathBuf::from(env::var("OUT_DIR")?);
    fs::copy(ICON, dir.join("copyard.ico"))?;
    let script = dir.join("copyard.rc");
    fs::write(&script, resources(&env::var("CARGO_PKG_VERSION")?))?;
    embed_resource::compile(&script, embed_resource::NONE).manifest_required()?;
    Ok(())
}

/// The tray icon also uses icon number 1.
fn resources(version: &str) -> String {
    let numbers = version.split(['.', '-', '+']).take(3).collect::<Vec<_>>().join(",");
    format!(
        r#"1 ICON "copyard.ico"
1 VERSIONINFO
FILEVERSION {numbers},0
PRODUCTVERSION {numbers},0
FILEOS 0x40004
FILETYPE 0x1
BEGIN
    BLOCK "StringFileInfo"
    BEGIN
        BLOCK "040904B0"
        BEGIN
            VALUE "CompanyName", "The Copyard authors"
            VALUE "FileDescription", "Copyard"
            VALUE "FileVersion", "{version}"
            VALUE "InternalName", "copyard"
            VALUE "LegalCopyright", "Apache-2.0"
            VALUE "OriginalFilename", "copyard.exe"
            VALUE "ProductName", "Copyard"
            VALUE "ProductVersion", "{version}"
        END
    END
    BLOCK "VarFileInfo"
    BEGIN
        VALUE "Translation", 0x409, 0x4B0
    END
END
"#
    )
}
