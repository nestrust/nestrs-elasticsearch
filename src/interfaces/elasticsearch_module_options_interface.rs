//! Port map for upstream `lib/interfaces/elasticsearch-module-options.interface.ts`.

use serde::{Deserialize, Serialize};

/// Rust counterpart of `@elastic/elasticsearch` `ClientOptions`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ElasticsearchModuleOptions {
    pub node: String,
    pub cloud_id: Option<String>,
    pub username: Option<String>,
    pub password: Option<String>,
    pub api_key: Option<String>,
}

impl Default for ElasticsearchModuleOptions {
    fn default() -> Self {
        Self {
            node: elasticsearch::http::transport::DEFAULT_ADDRESS.to_string(),
            cloud_id: None,
            username: None,
            password: None,
            api_key: None,
        }
    }
}

impl ElasticsearchModuleOptions {
    pub fn new(node: impl Into<String>) -> Self {
        Self {
            node: node.into(),
            ..Self::default()
        }
    }

    pub fn cloud_id(mut self, cloud_id: impl Into<String>) -> Self {
        self.cloud_id = Some(cloud_id.into());
        self
    }

    pub fn basic_auth(mut self, username: impl Into<String>, password: impl Into<String>) -> Self {
        self.username = Some(username.into());
        self.password = Some(password.into());
        self
    }

    pub fn api_key(mut self, api_key: impl Into<String>) -> Self {
        self.api_key = Some(api_key.into());
        self
    }
}

pub trait ElasticsearchOptionsFactory {
    fn createElasticsearchOptions(&self) -> ElasticsearchModuleOptions;
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct ElasticsearchModuleAsyncOptions {
    pub imports: Vec<String>,
    pub useExisting: Option<String>,
    pub useClass: Option<String>,
    pub useFactory: bool,
    pub inject: Vec<String>,
    pub options: Option<ElasticsearchModuleOptions>,
}
