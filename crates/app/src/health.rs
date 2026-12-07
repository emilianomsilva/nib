use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DatabaseInfo {
    pub path: String,
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HealthStatus {
    pub status: String,
    pub version: String,
    pub etl_reachable: bool,
    pub enrichment_available: bool,
    pub max_upload_bytes: i64,
    pub search_index_status: String,
    pub database_info: DatabaseInfo,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SchemaDescriptor {
    pub version: usize,
    pub item_types: Vec<ItemTypeDescriptor>,
    pub creator_roles: Vec<String>,
    pub canonical_provider: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ItemTypeDescriptor {
    pub name: String,
    pub label: String,
    pub fields: Vec<FieldDescriptor>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FieldDescriptor {
    pub name: String,
    pub label: String,
    pub kind: String,
    pub target: String,
    pub required: bool,
}
