# nestrs-elasticsearch

Rust port of `@nestjs/elasticsearch` 11.1.0.

The upstream package exposes a Nest module and `ElasticsearchService` that extends
the npm `@elastic/elasticsearch` client. This crate maps that surface to Rust and
uses Elastic's official `elasticsearch` Rust crate instead of reimplementing the
client transport.

## Mapping

- `lib/elasticsearch.constants.ts` -> `src/elasticsearch_constants.rs`
- `lib/elasticsearch.service.ts` -> `src/elasticsearch_service.rs`
- `lib/elasticsearch.module.ts` -> `src/elasticsearch_module.rs`
- `lib/interfaces/elasticsearch-module-options.interface.ts` -> `src/interfaces/elasticsearch_module_options_interface.rs`
- `lib/interfaces/index.ts` -> `src/interfaces/mod.rs`
- `lib/index.ts` and root `index.ts` -> `src/lib.rs`
