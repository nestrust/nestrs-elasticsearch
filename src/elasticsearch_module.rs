//! Port map for upstream `lib/elasticsearch.module.ts`.

use serde::{Deserialize, Serialize};

use crate::elasticsearch_constants::ELASTICSEARCH_MODULE_OPTIONS;
use crate::interfaces::{ElasticsearchModuleAsyncOptions, ElasticsearchModuleOptions};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProviderKind {
    Class,
    Value,
    Factory,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Provider {
    pub provide: String,
    pub kind: ProviderKind,
    pub use_value: Option<ElasticsearchModuleOptions>,
    pub inject: Vec<String>,
}

impl Provider {
    pub fn class(provide: impl Into<String>) -> Self {
        Self {
            provide: provide.into(),
            kind: ProviderKind::Class,
            use_value: None,
            inject: Vec::new(),
        }
    }

    pub fn value(provide: impl Into<String>, value: ElasticsearchModuleOptions) -> Self {
        Self {
            provide: provide.into(),
            kind: ProviderKind::Value,
            use_value: Some(value),
            inject: Vec::new(),
        }
    }

    pub fn factory(
        provide: impl Into<String>,
        value: ElasticsearchModuleOptions,
        inject: Vec<String>,
    ) -> Self {
        Self {
            provide: provide.into(),
            kind: ProviderKind::Factory,
            use_value: Some(value),
            inject,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DynamicModule {
    pub module: String,
    pub imports: Vec<String>,
    pub providers: Vec<Provider>,
    pub exports: Vec<String>,
}

impl DynamicModule {
    pub fn elasticsearch_options(&self) -> Option<&ElasticsearchModuleOptions> {
        self.providers
            .iter()
            .find(|provider| provider.provide == ELASTICSEARCH_MODULE_OPTIONS)
            .and_then(|provider| provider.use_value.as_ref())
    }
}

pub struct ElasticsearchModule;

impl ElasticsearchModule {
    pub fn register(options: ElasticsearchModuleOptions) -> DynamicModule {
        DynamicModule {
            module: "ElasticsearchModule".to_string(),
            imports: Vec::new(),
            providers: vec![Provider::value(ELASTICSEARCH_MODULE_OPTIONS, options)],
            exports: vec!["ElasticsearchService".to_string()],
        }
    }

    pub fn registerAsync(options: ElasticsearchModuleAsyncOptions) -> DynamicModule {
        DynamicModule {
            module: "ElasticsearchModule".to_string(),
            imports: options.imports.clone(),
            providers: Self::createAsyncProviders(options),
            exports: vec!["ElasticsearchService".to_string()],
        }
    }

    pub fn register_async(options: ElasticsearchModuleAsyncOptions) -> DynamicModule {
        Self::registerAsync(options)
    }

    fn createAsyncProviders(options: ElasticsearchModuleAsyncOptions) -> Vec<Provider> {
        if options.useExisting.is_some() || options.useFactory {
            return vec![Self::createAsyncOptionsProvider(options)];
        }

        let use_class = options.useClass.clone().unwrap_or_default();
        vec![
            Self::createAsyncOptionsProvider(options),
            Provider::class(use_class),
        ]
    }

    fn createAsyncOptionsProvider(options: ElasticsearchModuleAsyncOptions) -> Provider {
        if options.useFactory {
            return Provider::factory(
                ELASTICSEARCH_MODULE_OPTIONS,
                options.options.unwrap_or_default(),
                options.inject,
            );
        }

        Provider::factory(
            ELASTICSEARCH_MODULE_OPTIONS,
            options.options.unwrap_or_default(),
            vec![options.useExisting.or(options.useClass).unwrap_or_default()],
        )
    }
}
