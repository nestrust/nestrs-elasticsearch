# Dependency Mapping

| Upstream dependency | Rust replacement | Rationale |
| --- | --- | --- |
| `@elastic/elasticsearch` | `elasticsearch` with `default-features = false`, `rustls-tls` | Official Rust client from Elastic. |
| `@nestjs/common` | local descriptor structs | Rust port represents Nest `DynamicModule` and providers as serializable descriptors. |
| `rxjs` | none | Upstream service inherits the client directly and this package does not expose observable APIs. |
| `typescript`, `vitest`, build tooling | Cargo and Rust tests | Development tooling only. |
