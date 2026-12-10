// Windows only: embed the exe icon. Linux builds skip this (the build-dep is Windows-gated too).
fn main() {
    #[cfg(windows)]
    {
        println!("cargo:rerun-if-changed=assets/windows/musicfast.rc");
        println!("cargo:rerun-if-changed=assets/windows/musicfast.ico");
        embed_resource::compile("assets/windows/musicfast.rc", embed_resource::NONE)
            .manifest_optional()
            .unwrap();
    }
}
