CC ?= cc
CFLAGS ?= -O2 -std=c99 -Wall -Wextra -pedantic
LDLIBS ?= -lm

ITERATIONS ?= 3000
SAMPLES ?= 5

.PHONY: all test benchmark clean
all: target/cjson-oracle

target/cjson-oracle: tests/c_oracle.c upstream/cJSON.c upstream/cJSON.h
	@mkdir -p target
	$(CC) $(CPPFLAGS) $(CFLAGS) -Iupstream tests/c_oracle.c upstream/cJSON.c -o $@ $(LDFLAGS) $(LDLIBS)

test: target/cjson-oracle
	cargo test -j 2

benches/cjson_bench: benches/cjson_bench.c upstream/cJSON.c upstream/cJSON.h
	$(CC) $(CPPFLAGS) $(CFLAGS) -Iupstream benches/cjson_bench.c upstream/cJSON.c -o $@ $(LDFLAGS) $(LDLIBS)

benchmark: benches/cjson_bench
	cargo build --release -j 2 --example cjson_bench
	./benches/cjson_bench benches/workload.json $(ITERATIONS) $(SAMPLES) > benches/results.txt
	./target/release/examples/cjson_bench benches/workload.json $(ITERATIONS) $(SAMPLES) >> benches/results.txt
	@cat benches/results.txt

clean:
	cargo clean
	rm -f benches/cjson_bench
