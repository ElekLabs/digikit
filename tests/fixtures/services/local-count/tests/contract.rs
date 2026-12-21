//! The shared service contract. What this service brings is in `fixture.rs`.
mod fixture;
dkrt_test_support::service_contract!(fixture::LocalCountFixture);
