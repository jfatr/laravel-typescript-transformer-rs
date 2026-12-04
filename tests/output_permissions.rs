//! Regenerating the file keeps the permissions of the previous one.
#![cfg(unix)]

use std::os::unix::fs::PermissionsExt;

use laravel_typescript_transformer::{TypeScriptConfig, TypeScriptTransformer};

#[test]
fn regenerating_keeps_the_file_mode() {
    let directory = std::env::temp_dir().join(format!("ltt-permissions-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    let path = directory.join("generated.d.ts");
    std::fs::write(&path, "previous").unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();

    let written = TypeScriptTransformer::new(
        TypeScriptConfig::default().auto_discover_types(["output_permissions::nothing"]),
    )
    .write_to(&path);

    let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
    std::fs::remove_dir_all(&directory).unwrap();
    written.unwrap();
    assert_eq!(mode, 0o600, "mode is {mode:o}");
}
