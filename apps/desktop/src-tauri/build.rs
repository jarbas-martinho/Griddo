//! Checks the configuration of the window and gives the program its icon and its permissions.

use std::{env, error::Error, fs, path::PathBuf};

use tauri_build::{AppManifest, Attributes};

/// Everything that a page can ask for. What is not here is refused before it reaches the program.
const COMMANDS: &[&str] = &["call", "open_copies_folder", "open_key_page"];

/// The part of the usual manifest of Tauri without which Windows does not start a program that has
/// its dialogs. Tauri gives it to the program and not to the tests.
const TESTS_MANIFEST: &str = r#"<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <dependency>
    <dependentAssembly>
      <assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0"
        processorArchitecture="*" publicKeyToken="6595b64144ccf1df" language="*" />
    </dependentAssembly>
  </dependency>
</assembly>
"#;

fn main() -> Result<(), Box<dyn Error>> {
    let manifest = AppManifest::new().commands(COMMANDS);
    tauri_build::try_build(Attributes::new().app_manifest(manifest))?;

    if env::var("CARGO_CFG_TARGET_ENV")? == "msvc" {
        let file = PathBuf::from(env::var("OUT_DIR")?).join("tests.manifest");
        fs::write(&file, TESTS_MANIFEST)?;
        println!("cargo:rustc-link-arg-tests=/MANIFEST:EMBED");
        println!(
            "cargo:rustc-link-arg-tests=/MANIFESTINPUT:{}",
            file.display()
        );
    }
    Ok(())
}
