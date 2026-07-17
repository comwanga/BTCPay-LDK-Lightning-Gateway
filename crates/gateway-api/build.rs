//! Generates the backend-neutral gateway v1 Rust bindings.

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let protoc = protoc_bin_vendored::protoc_bin_path()?;
    let mut prost_config = prost_build::Config::new();
    prost_config.protoc_executable(protoc);
    prost_config.compile_protos(&["../../proto/gateway/v1/gateway.proto"], &["../../proto"])?;

    println!("cargo:rerun-if-changed=../../proto/gateway/v1/gateway.proto");
    Ok(())
}
