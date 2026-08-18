#![allow(missing_docs)]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    tonic_build::configure()
        .build_server(true)
        .build_client(true)
        .type_attribute(".", "#[allow(missing_docs)]")
        .field_attribute(".", "#[allow(missing_docs)]")
        .compile_protos(&["proto/etl.proto", "proto/enrich.proto"], &["proto"])?;
    Ok(())
}
