#[macro_use] extern crate log;
#[macro_use] extern crate anyhow;
#[macro_use] extern crate onetagger_shared;

pub mod beatport;
pub mod traxsource;
pub mod discogs;
pub mod junodownload;
pub mod spotify;
pub mod itunes;
pub mod jamendo;
pub mod musicbrainz;
pub mod beatsource;
pub mod bpmsupreme;
pub mod deezer;
pub mod musixmatch;
pub mod bandcamp;
mod bandcamp_genres;
mod catalog_lookup;
mod cooldown;
mod request_cache;
mod request_pacer;

pub use catalog_lookup::CatalogAccessDenied;
pub use cooldown::ProviderRateLimited;
pub use request_cache::RequestCache;

mod request_policy;
