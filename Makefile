.PHONY: all build test test-all test-correctness test-robustness test-compressed clean

all: build

build:
	@echo "Building DMC 5.0 release binary..."
	cd dmc_core && cargo build --release
	cp dmc_core/target/release/dmc ./dmc
	@echo "DMC 5.0 binary built successfully at ./dmc"

test:
	@echo "Running DMC 5.0 unit tests..."
	cd dmc_core && cargo test --release

test-correctness:
	@echo "Running DMC 5.0 Correctness Suite..."
	cd dmc_core && cargo test --test test_correctness --release -- --nocapture

test-robustness:
	@echo "Running DMC 5.0 Robustness & Fuzzing Suite..."
	cd dmc_core && cargo test --test test_robustness --release -- --nocapture

test-compressed:
	@echo "Running DMC 5.0 Test C (Compressed-input stress test)..."
	cd dmc_core && cargo test --test test_compressed_input --release -- --nocapture

test-all: build test test-compressed test-robustness test-correctness
	@echo "=================================================="
	@echo "   ALL DMC 5.0 VERIFICATION SUITES PASSED!       "
	@echo "=================================================="

clean:
	cd dmc_core && cargo clean
	rm -f ./dmc

