fn main() {
    // The bundle is embedded at compile time. A rebuild of web/dist must rebuild
    // the binary, or the server keeps serving the previous frontend.
    println!("cargo:rerun-if-changed=web/dist");
    println!("cargo:rerun-if-changed=web/dist/index.html");
}
