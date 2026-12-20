# cjson-rs differential fuzz target

Run the C-oracle differential target on the checked-in seed corpus and dictionary:
cargo +nightly fuzz run differential ../../../corpora/cjson-rs/seeds -- -dict=../../../corpora/cjson-rs/cjson-rs.dict
