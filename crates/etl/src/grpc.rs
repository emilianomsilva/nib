//! Local gRPC service for ETL extraction.

use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;

use nib_proto::nib::etl::{
    analyze_request, chunk_request,
    etl_service_server::{EtlService, EtlServiceServer},
    extract_request::Source,
    AnalyzeRequest, AnalyzeResponse, Chunk, ChunkRequest, ChunkResponse, ExtractOptions,
    ExtractRequest, ExtractResponse, SectionSummary, Warning,
};
use tokio::sync::{OwnedSemaphorePermit, Semaphore};
use tonic::{Request, Response, Status};

const DEFAULT_MAX_GRPC_MESSAGE_BYTES: usize = 256 * 1024 * 1024;
const DEFAULT_MAX_CONCURRENT_EXTRACTIONS: usize = 1;

struct Service {
    allow_remote_path_access: bool,
    extraction_slots: Arc<Semaphore>,
}

enum SourceData {
    Path(String),
    Content(Vec<u8>),
}

enum Stage {
    Extract,
    Analyze,
    Chunk,
}

enum StageOutput {
    Extract(crate::ExtractedDocument),
    Analyze(crate::AnalyzedDocument),
    Chunk(crate::ChunkedDocument),
}

impl Service {
    fn new(allow_remote_path_access: bool, max_concurrent_extractions: usize) -> Self {
        Self {
            allow_remote_path_access,
            extraction_slots: Arc::new(Semaphore::new(max_concurrent_extractions.max(1))),
        }
    }

    // tonic::Status is large by construction; boxing it would churn the
    // gRPC boundary for no runtime benefit.
    #[allow(clippy::result_large_err)]
    async fn process(
        &self,
        source: SourceData,
        name: String,
        options: crate::ExtractOptions,
        stage: Stage,
    ) -> Result<StageOutput, Status> {
        let permit = self
            .extraction_slots
            .clone()
            .acquire_owned()
            .await
            .map_err(|_| Status::unavailable("ETL extraction worker is shutting down"))?;
        let allow_remote_path_access = self.allow_remote_path_access;
        tokio::task::spawn_blocking(move || {
            run_stage(
                source,
                name,
                options,
                allow_remote_path_access,
                stage,
                permit,
            )
        })
        .await
        .map_err(|error| Status::internal(format!("ETL worker failed: {error}")))?
        .map_err(status_for)
    }
}

#[tonic::async_trait]
impl EtlService for Service {
    async fn extract(
        &self,
        request: Request<ExtractRequest>,
    ) -> Result<Response<ExtractResponse>, Status> {
        let input = request.into_inner();
        let source = extract_source(input.source).map_err(Status::invalid_argument)?;
        let options = options_from_proto(input.options).map_err(Status::invalid_argument)?;
        match self
            .process(source, input.name, options, Stage::Extract)
            .await?
        {
            StageOutput::Extract(document) => Ok(extracted_response(document)),
            _ => Err(Status::internal("ETL returned the wrong stage result")),
        }
    }

    async fn analyze(
        &self,
        request: Request<AnalyzeRequest>,
    ) -> Result<Response<AnalyzeResponse>, Status> {
        let input = request.into_inner();
        let source = analyze_source(input.source).map_err(Status::invalid_argument)?;
        let options = options_from_proto(input.options).map_err(Status::invalid_argument)?;
        match self
            .process(source, input.name, options, Stage::Analyze)
            .await?
        {
            StageOutput::Analyze(document) => Ok(analyzed_response(document)),
            _ => Err(Status::internal("ETL returned the wrong stage result")),
        }
    }

    async fn chunk(
        &self,
        request: Request<ChunkRequest>,
    ) -> Result<Response<ChunkResponse>, Status> {
        let input = request.into_inner();
        let source = chunk_source(input.source).map_err(Status::invalid_argument)?;
        let options = options_from_proto(input.options).map_err(Status::invalid_argument)?;
        match self
            .process(source, input.name, options, Stage::Chunk)
            .await?
        {
            StageOutput::Chunk(document) => Ok(chunked_response(document)),
            _ => Err(Status::internal("ETL returned the wrong stage result")),
        }
    }

    async fn health(
        &self,
        _request: Request<nib_proto::nib::etl::HealthRequest>,
    ) -> Result<Response<nib_proto::nib::etl::HealthResponse>, Status> {
        Ok(Response::new(nib_proto::nib::etl::HealthResponse {
            status: "SERVING".into(),
            schema_version: crate::ETL_SCHEMA_VERSION,
        }))
    }
}

fn options_from_proto(requested: Option<ExtractOptions>) -> Result<crate::ExtractOptions, String> {
    let mut options = crate::ExtractOptions::default();
    if let Some(requested) = requested {
        if requested.max_chunk_chars != 0 {
            options.limits.max_chunk_chars = usize::try_from(requested.max_chunk_chars)
                .map_err(|_| "max_chunk_chars is too large".to_string())?;
        }
        if requested.max_input_bytes != 0 {
            options.limits.max_input_bytes = requested.max_input_bytes;
        }
        if requested.max_chunks != 0 {
            options.limits.max_chunks = usize::try_from(requested.max_chunks)
                .map_err(|_| "max_chunks is too large".to_string())?;
        }
        if requested.max_archive_entries != 0 {
            options.limits.max_archive_entries = usize::try_from(requested.max_archive_entries)
                .map_err(|_| "max_archive_entries is too large".to_string())?;
        }
        if requested.max_archive_bytes != 0 {
            options.limits.max_archive_bytes = requested.max_archive_bytes;
        }
    }
    Ok(options)
}

fn extract_source(source: Option<Source>) -> Result<SourceData, &'static str> {
    source
        .map(|source| match source {
            Source::Path(path) => SourceData::Path(path),
            Source::Content(content) => SourceData::Content(content),
        })
        .ok_or("one source (path or content) is required")
}

fn analyze_source(source: Option<analyze_request::Source>) -> Result<SourceData, &'static str> {
    source
        .map(|source| match source {
            analyze_request::Source::Path(path) => SourceData::Path(path),
            analyze_request::Source::Content(content) => SourceData::Content(content),
        })
        .ok_or("one source (path or content) is required")
}

fn chunk_source(source: Option<chunk_request::Source>) -> Result<SourceData, &'static str> {
    source
        .map(|source| match source {
            chunk_request::Source::Path(path) => SourceData::Path(path),
            chunk_request::Source::Content(content) => SourceData::Content(content),
        })
        .ok_or("one source (path or content) is required")
}

fn run_stage(
    source: SourceData,
    name: String,
    options: crate::ExtractOptions,
    allow_remote_path_access: bool,
    stage: Stage,
    _permit: OwnedSemaphorePermit,
) -> Result<StageOutput, crate::EtlError> {
    match source {
        SourceData::Path(path) => {
            if path.trim().is_empty() {
                return Err(crate::EtlError::InvalidOptions(
                    "path must not be empty".into(),
                ));
            }
            if !allow_remote_path_access {
                return Err(crate::EtlError::DependencyUnavailable(
                    "filesystem path access is disabled for this listener; send inline content or enable it explicitly".into(),
                ));
            }
            let format_name = if name.trim().is_empty() {
                PathBuf::from(&path)
            } else {
                PathBuf::from(&name)
            };
            let source_path = PathBuf::from(path);
            match stage {
                Stage::Extract => crate::extract_path_with_name(source_path, format_name, &options)
                    .map(StageOutput::Extract),
                Stage::Analyze => crate::analyze_path_with_name(source_path, format_name, &options)
                    .map(StageOutput::Analyze),
                Stage::Chunk => crate::chunk_path_with_name(source_path, format_name, &options)
                    .map(StageOutput::Chunk),
            }
        }
        SourceData::Content(content) => {
            let input_name = if name.trim().is_empty() {
                "input.txt"
            } else {
                name.as_str()
            };
            match stage {
                Stage::Extract => {
                    crate::extract_bytes(input_name, &content, &options).map(StageOutput::Extract)
                }
                Stage::Analyze => {
                    crate::analyze_bytes(input_name, &content, &options).map(StageOutput::Analyze)
                }
                Stage::Chunk => {
                    crate::chunk_bytes(input_name, &content, &options).map(StageOutput::Chunk)
                }
            }
        }
    }
}

fn extracted_response(document: crate::ExtractedDocument) -> Response<ExtractResponse> {
    let metadata_json =
        crate::metadata::to_validated_json(&document.metadata).unwrap_or_else(|_| "{}".into());
    Response::new(ExtractResponse {
        schema_version: document.schema_version,
        extractor_version: document.extractor_version,
        sha256: document.sha256,
        format: document.source.format.extension().into(),
        byte_len: document.source.byte_len,
        metadata_json,
        sections: document
            .sections
            .into_iter()
            .map(|s| SectionSummary {
                path: s.path,
                char_count: s.char_count as u64,
            })
            .collect(),
        chunks: document
            .chunks
            .into_iter()
            .map(|c| Chunk {
                ordinal: c.ordinal,
                text: c.text,
                section: c.section,
                kind: c.kind.as_str().into(),
            })
            .collect(),
        warnings: document
            .warnings
            .into_iter()
            .map(|w| Warning {
                code: w.code.as_str().into(),
                message: w.message,
            })
            .collect(),
    })
}

fn analyzed_response(document: crate::AnalyzedDocument) -> Response<AnalyzeResponse> {
    Response::new(AnalyzeResponse {
        schema_version: document.schema_version,
        extractor_version: document.extractor_version,
        sha256: document.sha256,
        format: document.source.format.extension().into(),
        byte_len: document.source.byte_len,
        metadata_json: crate::metadata::to_validated_json(&document.metadata)
            .unwrap_or_else(|_| "{}".into()),
        warnings: document
            .warnings
            .into_iter()
            .map(|warning| Warning {
                code: warning.code.as_str().into(),
                message: warning.message,
            })
            .collect(),
    })
}

fn chunked_response(document: crate::ChunkedDocument) -> Response<ChunkResponse> {
    Response::new(ChunkResponse {
        schema_version: document.schema_version,
        extractor_version: document.extractor_version,
        sha256: document.sha256,
        format: document.source.format.extension().into(),
        byte_len: document.source.byte_len,
        sections: document
            .sections
            .into_iter()
            .map(|section| SectionSummary {
                path: section.path,
                char_count: section.char_count as u64,
            })
            .collect(),
        chunks: document
            .chunks
            .into_iter()
            .map(|chunk| Chunk {
                ordinal: chunk.ordinal,
                text: chunk.text,
                section: chunk.section,
                kind: chunk.kind.as_str().into(),
            })
            .collect(),
        warnings: document
            .warnings
            .into_iter()
            .map(|warning| Warning {
                code: warning.code.as_str().into(),
                message: warning.message,
            })
            .collect(),
    })
}

fn status_for(error: crate::EtlError) -> Status {
    let message = error.to_string();
    match error {
        crate::EtlError::UnsupportedFormat(_) | crate::EtlError::InvalidOptions(_) => {
            Status::invalid_argument(message)
        }
        crate::EtlError::Io { source, .. } if source.kind() == std::io::ErrorKind::NotFound => {
            Status::not_found(message)
        }
        crate::EtlError::InputLimit { .. } => Status::resource_exhausted(message),
        crate::EtlError::DependencyUnavailable(_) => Status::failed_precondition(message),
        crate::EtlError::InvalidUtf8(_)
        | crate::EtlError::Parse { .. }
        | crate::EtlError::NoText { .. } => Status::data_loss(message),
        crate::EtlError::Io { .. } => Status::internal(message),
    }
}

/// Run the service. It binds loopback unless the caller explicitly requests a
/// different address and acknowledges remote access (including path access).
pub async fn run_server(
    bind: SocketAddr,
    allow_remote_path_access: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    run_server_with_policy(bind, allow_remote_path_access, allow_remote_path_access).await
}

/// Run the service with independent listener and filesystem policies.
pub async fn run_server_with_policy(
    bind: SocketAddr,
    allow_remote_bind: bool,
    allow_remote_path_access: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    run_server_with_policy_shutdown(
        bind,
        allow_remote_bind,
        allow_remote_path_access,
        std::future::pending(),
    )
    .await
}

/// Run the service with independent listener and filesystem policies, shutting
/// down gracefully when `shutdown` resolves.
pub async fn run_server_with_policy_shutdown(
    bind: SocketAddr,
    allow_remote_bind: bool,
    allow_remote_path_access: bool,
    shutdown: impl std::future::Future<Output = ()>,
) -> Result<(), Box<dyn std::error::Error>> {
    if !bind.ip().is_loopback() && !allow_remote_bind {
        return Err("non-loopback binding requires explicit remote bind acknowledgement".into());
    }
    let path_access = bind.ip().is_loopback() || allow_remote_path_access;
    let max_concurrent_extractions = std::env::var("NIB_ETL_MAX_CONCURRENT")
        .ok()
        .and_then(|value| value.parse::<usize>().ok())
        .filter(|value| *value > 0)
        .unwrap_or(DEFAULT_MAX_CONCURRENT_EXTRACTIONS);
    tonic::transport::Server::builder()
        .add_service(
            EtlServiceServer::new(Service::new(path_access, max_concurrent_extractions))
                .max_decoding_message_size(DEFAULT_MAX_GRPC_MESSAGE_BYTES)
                .max_encoding_message_size(DEFAULT_MAX_GRPC_MESSAGE_BYTES),
        )
        .serve_with_shutdown(bind, shutdown)
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::Service;
    use tonic::Request;

    #[tokio::test]
    async fn remote_binding_requires_explicit_acknowledgement() {
        let address = "0.0.0.0:50051".parse().expect("valid socket address");
        let error = super::run_server(address, false)
            .await
            .expect_err("remote binding must be rejected");
        assert!(error.to_string().contains("acknowledgement"));
    }

    #[tokio::test]
    async fn health_reports_schema_version() {
        use nib_proto::nib::etl::{etl_service_server::EtlService, HealthRequest};
        let response = Service::new(true, 1)
            .health(Request::new(HealthRequest {}))
            .await
            .expect("health response")
            .into_inner();
        assert_eq!(response.status, "SERVING");
        assert_eq!(response.schema_version, crate::ETL_SCHEMA_VERSION);
    }

    #[tokio::test]
    async fn inline_content_is_supported_without_filesystem_access() {
        use nib_proto::nib::etl::{
            etl_service_server::EtlService, extract_request::Source, ExtractRequest,
        };
        let response = Service::new(false, 1)
            .extract(Request::new(ExtractRequest {
                source: Some(Source::Content(b"Title\n\nBody".to_vec())),
                options: None,
                name: "paper.txt".into(),
            }))
            .await
            .expect("inline extraction response")
            .into_inner();
        assert_eq!(response.format, "txt");
        assert_eq!(response.byte_len, 11);
        assert_eq!(response.chunks.len(), 1);
    }

    #[tokio::test]
    async fn analyze_and_chunk_are_additive_stages() {
        use nib_proto::nib::etl::{
            analyze_request, chunk_request, etl_service_server::EtlService, AnalyzeRequest,
            ChunkRequest,
        };

        let content = b"A staged title\n\nA staged body.".to_vec();
        let analyzed = Service::new(false, 1)
            .analyze(Request::new(AnalyzeRequest {
                source: Some(analyze_request::Source::Content(content.clone())),
                options: None,
                name: "paper.txt".into(),
            }))
            .await
            .expect("metadata analysis response")
            .into_inner();
        assert_eq!(analyzed.format, "txt");
        assert!(!analyzed.metadata_json.is_empty());

        let chunked = Service::new(false, 1)
            .chunk(Request::new(ChunkRequest {
                source: Some(chunk_request::Source::Content(content)),
                options: None,
                name: "paper.txt".into(),
            }))
            .await
            .expect("chunk response")
            .into_inner();
        assert_eq!(chunked.format, "txt");
        assert!(!chunked.chunks.is_empty());
    }
}
