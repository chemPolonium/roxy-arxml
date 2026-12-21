fn main() {
    // The Windows executable carries the application icon; Explorer, the taskbar
    // and shortcuts take it from the binary resource.
    #[cfg(windows)]
    {
        println!("cargo:rerun-if-changed=roxy-arxml.rc");
        println!("cargo:rerun-if-changed=roxy-arxml.ico");
        embed_resource::compile("roxy-arxml.rc", embed_resource::NONE)
            .manifest_optional()
            .unwrap();
    }
}
