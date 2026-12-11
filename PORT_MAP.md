# @nestjs/elasticsearch -> nestrs-elasticsearch

| Upstream file | Rust file | Ported surface |
| --- | --- | --- |
| `lib/elasticsearch.constants.ts` | `src/elasticsearch_constants.rs` | `ELASTICSEARCH_MODULE_OPTIONS` |
| `lib/elasticsearch.service.ts` | `src/elasticsearch_service.rs` | `ElasticsearchService`, constructor-style `new`, client accessors |
| `lib/elasticsearch.module.ts` | `src/elasticsearch_module.rs` | `ElasticsearchModule::register`, `registerAsync`, provider descriptors |
| `lib/interfaces/elasticsearch-module-options.interface.ts` | `src/interfaces/elasticsearch_module_options_interface.rs` | `ElasticsearchModuleOptions`, `ElasticsearchModuleAsyncOptions`, `ElasticsearchOptionsFactory` |
| `lib/interfaces/index.ts` | `src/interfaces/mod.rs` | Interface re-exports |
| `lib/index.ts`, `index.ts` | `src/lib.rs` | Public re-exports |
