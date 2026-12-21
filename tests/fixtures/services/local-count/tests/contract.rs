//! The shared service contract. What this service brings is in `fixture.rs`.
mod fixture;
dkrt_service_suite::service_contract!(fixture::LocalCountFixture, file);
