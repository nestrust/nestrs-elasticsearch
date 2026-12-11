//! Port map for upstream `lib/interfaces/index.ts`.

pub mod elasticsearch_module_options_interface;

pub use elasticsearch_module_options_interface::{
    ElasticsearchModuleAsyncOptions, ElasticsearchModuleOptions, ElasticsearchOptionsFactory,
};
