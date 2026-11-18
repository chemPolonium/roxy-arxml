fn main() {
    // The bundle is embedded at compile time. A rebuild of web/dist must rebuild
    // the binary, or the server keeps serving the previous frontend.
    println!("cargo:rerun-if-changed=web/dist");
    println!("cargo:rerun-if-changed=web/dist/index.html");

    // The Windows executable carries the application icon; Explorer, the taskbar
    // and shortcuts take it from the binary resource rather than from web/dist.
    #[cfg(windows)]
    {
        println!("cargo:rerun-if-changed=roxy-arxml.rc");
        println!("cargo:rerun-if-changed=roxy-arxml.ico");
        embed_resource::compile("roxy-arxml.rc", embed_resource::NONE)
            .manifest_optional()
            .unwrap();
    }
}
