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

## Explicit Elasticsearch 8 REST profile

The optional `template_profile` API is for the limited search/index wire
contract used by the NestJS template. It does not replace the existing
`ElasticsearchService` or alter its Elastic Rust SDK configuration.

```rust,ignore
use elasticsearch_nest::template_profile::{Elasticsearch8Options, Elasticsearch8Profile};
use std::time::Duration;

let search = Elasticsearch8Profile::new(
    Elasticsearch8Options::new("https://search.example.test")
        .api_key(encoded_api_key)
        .request_timeout(Duration::from_secs(5)),
)?;
let count = search.count("products").await?;
```

Choose an encoded API key or complete basic credentials. If both are configured
the API key takes precedence, as in the template. The request timeout defaults
to 5 seconds. This profile keeps TLS and certificate validation enabled for
HTTPS, never follows redirects, and requires `x-elastic-product: Elasticsearch`
on each successful response. Node verifies the product on initial success;
checking every successful response is intentionally stricter. Credentials
embedded in the endpoint URL are not accepted. The profile does not implement
JS client node discovery, retry policy, cloud transport, or a full search SDK.

The scoped methods cover HEAD index existence, PUT mappings/settings, GET
count, POST search, newline-delimited bulk index with `refresh=false`, and
DELETE with 404 ignored. Bulk HTTP success can include failed items: inspect
`BulkIndexReport::errors` and each item's typed `error`.

Rust loopback tests compare requests to a capture from official JavaScript
`@elastic/elasticsearch` 8.19.1 and `@elastic/transport` 8.10.1. Regenerate
the capture with Node.js 18.19+ (or 20.6+). Tested on Node.js 24.24 and Rust 1.90:

```sh
cd tests/fixtures/node-oracle
npm ci --ignore-scripts --no-audit --fund=false
node capture.cjs > ../node-8.19.1-wire.json
```

This is evidence of the documented wire subset, not a claim of live
Elasticsearch 8 server compatibility or template deployment. No production
endpoint or credentials are required by the fixtures.
