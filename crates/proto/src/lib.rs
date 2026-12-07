//! Generated protobuf types and gRPC service stubs for Nib microservices.
#![allow(missing_docs)]

pub mod nib {
    pub mod etl {
        #![allow(
            clippy::pedantic,
            clippy::nursery,
            clippy::missing_const_for_fn,
            clippy::result_large_err,
            clippy::double_must_use
        )]
        tonic::include_proto!("nib.etl.v1");
    }
    /// `nib.enrich.v1` is **deprecated**. New code must not call it; the
    /// proto is retained unchanged until a separately approved
    /// compatibility-removal task. Do not use these bindings in new code.
    #[deprecated(note = "nib.enrich.v1 is deprecated; do not call from new code")]
    pub mod enrich {
        #![allow(
            clippy::pedantic,
            clippy::nursery,
            clippy::missing_const_for_fn,
            clippy::result_large_err,
            clippy::double_must_use
        )]
        tonic::include_proto!("nib.enrich.v1");
    }
}
