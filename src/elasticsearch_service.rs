//! Port map for upstream `lib/elasticsearch.service.ts`.

use elasticsearch::Elasticsearch;
use elasticsearch::auth::Credentials;
use elasticsearch::http::transport::{
    BuildError, SingleNodeConnectionPool, Transport, TransportBuilder,
};
use thiserror::Error;
use url::Url;

use crate::interfaces::ElasticsearchModuleOptions;

#[derive(Debug, Error)]
pub enum ElasticsearchServiceError {
    #[error("both username and password are required for basic auth")]
    IncompleteBasicAuth,
    #[error("cloud_id requires username/password or api_key credentials")]
    MissingCloudCredentials,
    #[error(transparent)]
    Transport(#[from] elasticsearch::Error),
    #[error(transparent)]
    Build(#[from] BuildError),
    #[error(transparent)]
    Url(#[from] url::ParseError),
}

#[derive(Clone)]
pub struct ElasticsearchService {
    client: Elasticsearch,
    options: ElasticsearchModuleOptions,
}

impl Default for ElasticsearchService {
    fn default() -> Self {
        Self {
            client: Elasticsearch::default(),
            options: ElasticsearchModuleOptions::default(),
        }
    }
}

impl ElasticsearchService {
    pub fn new(options: ElasticsearchModuleOptions) -> Result<Self, ElasticsearchServiceError> {
        let transport = build_transport(&options)?;
        Ok(Self {
            client: Elasticsearch::new(transport),
            options,
        })
    }

    pub fn from_client(client: Elasticsearch) -> Self {
        Self {
            client,
            options: ElasticsearchModuleOptions::default(),
        }
    }

    pub fn client(&self) -> &Elasticsearch {
        &self.client
    }

    pub fn client_mut(&mut self) -> &mut Elasticsearch {
        &mut self.client
    }

    pub fn elasticsearchRef(&self) -> &Elasticsearch {
        self.client()
    }

    pub fn elasticsearch_ref(&self) -> &Elasticsearch {
        self.elasticsearchRef()
    }

    pub fn options(&self) -> &ElasticsearchModuleOptions {
        &self.options
    }
}

fn build_transport(
    options: &ElasticsearchModuleOptions,
) -> Result<Transport, ElasticsearchServiceError> {
    let credentials = match (
        options.username.as_ref(),
        options.password.as_ref(),
        options.api_key.as_ref(),
    ) {
        (Some(username), Some(password), _) => {
            Some(Credentials::Basic(username.clone(), password.clone()))
        }
        (None, None, Some(api_key)) => Some(Credentials::EncodedApiKey(api_key.clone())),
        (None, None, None) => None,
        _ => return Err(ElasticsearchServiceError::IncompleteBasicAuth),
    };

    if let Some(cloud_id) = &options.cloud_id {
        return Ok(match credentials {
            Some(credentials) => Transport::cloud(cloud_id, credentials)?,
            None => return Err(ElasticsearchServiceError::MissingCloudCredentials),
        });
    }

    let url = Url::parse(&options.node)?;
    let conn_pool = SingleNodeConnectionPool::new(url);
    let builder = TransportBuilder::new(conn_pool);
    Ok(match credentials {
        Some(credentials) => builder.auth(credentials).build()?,
        None => builder.build()?,
    })
}
