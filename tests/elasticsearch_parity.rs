use elasticsearch_nest::{
    ELASTICSEARCH_MODULE_OPTIONS, ElasticsearchModule, ElasticsearchModuleAsyncOptions,
    ElasticsearchModuleOptions, ElasticsearchService, ProviderKind,
};

#[test]
fn register_preserves_options_provider_token() {
    let options = ElasticsearchModuleOptions::new("http://localhost:9200");
    let module = ElasticsearchModule::register(options.clone());

    assert_eq!(module.module, "ElasticsearchModule");
    assert_eq!(module.imports, Vec::<String>::new());
    assert_eq!(module.exports, vec!["ElasticsearchService"]);
    assert_eq!(module.providers.len(), 1);
    assert_eq!(module.providers[0].provide, ELASTICSEARCH_MODULE_OPTIONS);
    assert_eq!(module.providers[0].kind, ProviderKind::Value);
    assert_eq!(module.elasticsearch_options(), Some(&options));
}

#[test]
fn register_async_with_factory_maps_factory_provider() {
    let options = ElasticsearchModuleOptions::new("http://example.test:9200");
    let module = ElasticsearchModule::registerAsync(ElasticsearchModuleAsyncOptions {
        imports: vec!["ConfigModule".to_string()],
        useFactory: true,
        inject: vec!["ConfigService".to_string()],
        options: Some(options.clone()),
        ..Default::default()
    });

    assert_eq!(module.imports, vec!["ConfigModule"]);
    assert_eq!(module.providers.len(), 1);
    assert_eq!(module.providers[0].provide, ELASTICSEARCH_MODULE_OPTIONS);
    assert_eq!(module.providers[0].kind, ProviderKind::Factory);
    assert_eq!(module.providers[0].inject, vec!["ConfigService"]);
    assert_eq!(module.elasticsearch_options(), Some(&options));
}

#[test]
fn register_async_with_class_adds_class_provider() {
    let module = ElasticsearchModule::register_async(ElasticsearchModuleAsyncOptions {
        useClass: Some("ElasticsearchConfigService".to_string()),
        ..Default::default()
    });

    assert_eq!(module.providers.len(), 2);
    assert_eq!(module.providers[0].provide, ELASTICSEARCH_MODULE_OPTIONS);
    assert_eq!(module.providers[0].kind, ProviderKind::Factory);
    assert_eq!(
        module.providers[0].inject,
        vec!["ElasticsearchConfigService"]
    );
    assert_eq!(module.providers[1].provide, "ElasticsearchConfigService");
    assert_eq!(module.providers[1].kind, ProviderKind::Class);
}

#[test]
fn service_wraps_official_client_and_remembers_options() {
    let options =
        ElasticsearchModuleOptions::new("http://localhost:9200").basic_auth("elastic", "password");
    let service = ElasticsearchService::new(options.clone()).expect("service should build");

    let _client = service.elasticsearchRef();
    assert_eq!(service.options(), &options);
}
