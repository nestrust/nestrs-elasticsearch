//! The small Elasticsearch 8 REST profile exercised by the NestJS product-search template.
//! The existing Elasticsearch 9-alpha client API is intentionally unchanged.

use elasticsearch::{
    BulkParts, CountParts, DeleteParts, SearchParts,
    indices::{IndicesCreateParts, IndicesExistsParts},
};
use reqwest::{
    Client, Method, RequestBuilder, Response, StatusCode,
    header::{ACCEPT, AUTHORIZATION, CONTENT_TYPE, HeaderValue},
};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use std::time::Duration;
use thiserror::Error;
use url::Url;

const JSON_8: &str = "application/vnd.elasticsearch+json; compatible-with=8";
const NDJSON_8: &str = "application/vnd.elasticsearch+x-ndjson; compatible-with=8";
const ACCEPT_NO_BODY: &str = "application/vnd.elasticsearch+json; compatible-with=8,text/plain";

/// Explicit opt-in transport options. No debug formatter prints credential values.
pub struct Elasticsearch8Options {
    node: String,
    request_timeout: Duration,
    api_key: Option<String>,
    username: Option<String>,
    password: Option<String>,
}

impl Elasticsearch8Options {
    pub fn new(node: impl Into<String>) -> Self {
        Self {
            node: node.into(),
            request_timeout: Duration::from_secs(5),
            api_key: None,
            username: None,
            password: None,
        }
    }

    pub fn request_timeout(mut self, timeout: Duration) -> Self {
        self.request_timeout = timeout;
        self
    }

    pub fn api_key(mut self, key: impl Into<String>) -> Self {
        self.api_key = Some(key.into());
        self
    }

    pub fn basic_auth(mut self, username: impl Into<String>, password: impl Into<String>) -> Self {
        self.username = Some(username.into());
        self.password = Some(password.into());
        self
    }
}

#[derive(Error, Debug)]
pub enum Elasticsearch8Error {
    #[error(
        "Elasticsearch node must be an HTTP(S) base URL without credentials, query or fragment"
    )]
    InvalidNode,
    #[error("Elasticsearch request timeout must be positive")]
    InvalidTimeout,
    #[error("invalid Elasticsearch API key header")]
    InvalidApiKey,
    #[error("Elasticsearch returned HTTP status {0}")]
    Status(StatusCode),
    #[error("successful response did not identify itself as Elasticsearch")]
    ProductNotSupported,
    #[error(transparent)]
    Request(#[from] reqwest::Error),
    #[error(transparent)]
    Serialize(#[from] serde_json::Error),
}

enum Auth {
    Key(HeaderValue),
    Basic(String, String),
}

/// A scoped wire-compatible client for index existence/creation, count, search,
/// bulk index and delete. It does not emulate the whole official JS SDK.
#[derive(Clone)]
pub struct Elasticsearch8Profile {
    client: Client,
    node: Url,
    auth: std::sync::Arc<Option<Auth>>,
    request_timeout: Duration,
}

impl Elasticsearch8Profile {
    pub fn new(options: Elasticsearch8Options) -> Result<Self, Elasticsearch8Error> {
        let mut node = Url::parse(&options.node).map_err(|_| Elasticsearch8Error::InvalidNode)?;
        if !matches!(node.scheme(), "http" | "https")
            || node.host_str().is_none()
            || !node.username().is_empty()
            || node.password().is_some()
            || node.query().is_some()
            || node.fragment().is_some()
        {
            return Err(Elasticsearch8Error::InvalidNode);
        }
        if !node.path().ends_with('/') {
            node.path_segments_mut()
                .map_err(|_| Elasticsearch8Error::InvalidNode)?
                .push("");
        }
        if options.request_timeout.is_zero() {
            return Err(Elasticsearch8Error::InvalidTimeout);
        }
        let auth = if let Some(key) = options.api_key.filter(|value| !value.is_empty()) {
            let mut header = HeaderValue::from_str(&format!("ApiKey {key}"))
                .map_err(|_| Elasticsearch8Error::InvalidApiKey)?;
            header.set_sensitive(true);
            Some(Auth::Key(header))
        } else {
            options
                .username
                .filter(|value| !value.is_empty())
                .zip(options.password.filter(|value| !value.is_empty()))
                .map(|(user, password)| Auth::Basic(user, password))
        };
        let client = Client::builder()
            .timeout(options.request_timeout)
            .redirect(reqwest::redirect::Policy::none())
            .build()?;
        Ok(Self {
            client,
            node,
            auth: std::sync::Arc::new(auth),
            request_timeout: options.request_timeout,
        })
    }

    pub fn request_timeout(&self) -> Duration {
        self.request_timeout
    }

    fn request(
        &self,
        method: Method,
        path: &str,
        content: Option<&'static str>,
    ) -> Result<RequestBuilder, Elasticsearch8Error> {
        let url = self
            .node
            .join(path.trim_start_matches('/'))
            .map_err(|_| Elasticsearch8Error::InvalidNode)?;
        let mut builder = self.client.request(method, url).header(
            ACCEPT,
            if content.is_some() {
                JSON_8
            } else {
                ACCEPT_NO_BODY
            },
        );
        if let Some(content) = content {
            builder = builder.header(CONTENT_TYPE, content);
        }
        Ok(match self.auth.as_ref() {
            Some(Auth::Key(header)) => builder.header(AUTHORIZATION, header.clone()),
            Some(Auth::Basic(user, password)) => builder.basic_auth(user, Some(password)),
            None => builder,
        })
    }

    fn check(response: Response) -> Result<Response, Elasticsearch8Error> {
        if !response.status().is_success() {
            return Err(Elasticsearch8Error::Status(response.status()));
        }
        if response
            .headers()
            .get("x-elastic-product")
            .and_then(|v| v.to_str().ok())
            != Some("Elasticsearch")
        {
            return Err(Elasticsearch8Error::ProductNotSupported);
        }
        Ok(response)
    }

    async fn read<T: DeserializeOwned>(response: Response) -> Result<T, Elasticsearch8Error> {
        Ok(Self::check(response)?.json::<T>().await?)
    }

    pub async fn index_exists(&self, index: &str) -> Result<bool, Elasticsearch8Error> {
        let path = IndicesExistsParts::Index(&[index]).url();
        let response = self.request(Method::HEAD, &path, None)?.send().await?;
        if response.status() == StatusCode::NOT_FOUND {
            return Ok(false);
        }
        Self::check(response)?;
        Ok(true)
    }

    pub async fn create_index(
        &self,
        index: &str,
        mappings: &Value,
        settings: &Value,
    ) -> Result<Value, Elasticsearch8Error> {
        Self::read(
            self.request(
                Method::PUT,
                &IndicesCreateParts::Index(index).url(),
                Some(JSON_8),
            )?
            .json(&json!({"mappings":mappings, "settings":settings}))
            .send()
            .await?,
        )
        .await
    }

    pub async fn count(&self, index: &str) -> Result<u64, Elasticsearch8Error> {
        #[derive(Deserialize)]
        struct HitCount {
            count: u64,
        }
        let hit_count: HitCount = Self::read(
            self.request(Method::GET, &CountParts::Index(&[index]).url(), None)?
                .send()
                .await?,
        )
        .await?;
        Ok(hit_count.count)
    }

    pub async fn search(&self, index: &str, body: &Value) -> Result<Value, Elasticsearch8Error> {
        Self::read(
            self.request(
                Method::POST,
                &SearchParts::Index(&[index]).url(),
                Some(JSON_8),
            )?
            .json(body)
            .send()
            .await?,
        )
        .await
    }

    /// An empty batch is a no-op. HTTP success can still contain per-item failures.
    pub async fn bulk_index<T: Serialize>(
        &self,
        index: &str,
        documents: &[(&str, T)],
    ) -> Result<BulkIndexReport, Elasticsearch8Error> {
        if documents.is_empty() {
            return Ok(BulkIndexReport::default());
        }
        let mut ndjson = Vec::new();
        for (id, doc) in documents {
            serde_json::to_writer(&mut ndjson, &json!({"index":{"_index":index, "_id":id}}))?;
            ndjson.push(b'\n');
            serde_json::to_writer(&mut ndjson, doc)?;
            ndjson.push(b'\n');
        }
        Self::read(
            self.request(Method::POST, &BulkParts::None.url(), Some(NDJSON_8))?
                .query(&[("refresh", "false")])
                .body(ndjson)
                .send()
                .await?,
        )
        .await
    }

    /// Only 404 is ignored. `true` means the server returned a successful delete.
    pub async fn delete_if_present(
        &self,
        index: &str,
        id: &str,
    ) -> Result<bool, Elasticsearch8Error> {
        let response = self
            .request(Method::DELETE, &DeleteParts::IndexId(index, id).url(), None)?
            .send()
            .await?;
        if response.status() == StatusCode::NOT_FOUND {
            return Ok(false);
        }
        Self::check(response)?;
        Ok(true)
    }
}

#[derive(Default, Debug, Deserialize)]
pub struct BulkIndexReport {
    pub errors: bool,
    pub items: Vec<BulkIndexOperation>,
}

#[derive(Debug, Deserialize)]
pub struct BulkIndexOperation {
    pub index: BulkIndexItem,
}

#[derive(Debug, Deserialize)]
pub struct BulkIndexItem {
    #[serde(rename = "_id")]
    pub id: Option<String>,
    pub status: u16,
    pub error: Option<BulkIndexFailure>,
}

#[derive(Debug, Deserialize)]
pub struct BulkIndexFailure {
    #[serde(rename = "type")]
    pub kind: String,
    pub reason: String,
    #[serde(flatten)]
    pub details: serde_json::Map<String, Value>,
}
