//! Generated protobuf types and gRPC service stubs for Toth microservices.
#![allow(missing_docs)]

pub mod toth {
    pub mod etl {
        #![allow(clippy::pedantic, clippy::nursery, clippy::missing_const_for_fn)]
        tonic::include_proto!("toth.etl.v1");
    }
    /// `toth.enrich.v1` is **deprecated**. New Go code must not call it; the
    /// proto is retained unchanged until a separately approved
    /// compatibility-removal task. Do not use these bindings in new code.
    #[deprecated(note = "toth.enrich.v1 is deprecated; do not call from new code")]
    pub mod enrich {
        #![allow(clippy::pedantic, clippy::nursery, clippy::missing_const_for_fn)]
        tonic::include_proto!("toth.enrich.v1");
    }
}
