//! Rust port of `@nestjs/elasticsearch`.
//!
//! Source baseline: `elasticsearch-upstream` package `@nestjs/elasticsearch` 11.1.0.
//!
//! Upstream NestJS wraps the npm `@elastic/elasticsearch` `Client`. Rust has an
//! official Elastic client crate, so this port preserves the Nest module/service
//! surface while delegating transport and API calls to `elasticsearch`.

#![allow(non_snake_case, non_camel_case_types)]

pub mod elasticsearch_constants;
pub mod elasticsearch_module;
pub mod elasticsearch_service;
pub mod interfaces;

pub use elasticsearch_constants::ELASTICSEARCH_MODULE_OPTIONS;
pub use elasticsearch_module::{DynamicModule, ElasticsearchModule, Provider, ProviderKind};
pub use elasticsearch_service::{ElasticsearchService, ElasticsearchServiceError};
pub use interfaces::{
    ElasticsearchModuleAsyncOptions, ElasticsearchModuleOptions, ElasticsearchOptionsFactory,
};

pub use elasticsearch::{
    Elasticsearch, Error as ElasticsearchClientError, http::transport::Transport,
};

/// Optional Elasticsearch 8 template REST profile; independent of the legacy Rust SDK API.
pub mod template_profile;
