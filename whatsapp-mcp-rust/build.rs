// No longer need protobuf compilation for HTTP client
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
}
