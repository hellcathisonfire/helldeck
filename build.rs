fn main() {
    println!("cargo:rerun-if-changed=res/helldeck.rc");
    println!("cargo:rerun-if-changed=res/helldeck.ico");
    println!("cargo:rerun-if-changed=res/helldeck.manifest");
    // Embeds the icon and the DPI/common-controls manifest. No-op on non-Windows targets.
    let _ = embed_resource::compile("res/helldeck.rc", embed_resource::NONE);
}
