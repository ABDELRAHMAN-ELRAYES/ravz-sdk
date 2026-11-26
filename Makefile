.PHONY: check phase0-check zero-dep-audit test lint architecture conformance ffi-asan wasm rn-test web-test stress release-check release-dry-run bench bench-core bench-ffi bench-rn bench-web

check: phase0-check zero-dep-audit lint architecture test conformance ffi-asan wasm rn-test web-test release-check

phase0-check:
	node tools/contracts-check/verify-contracts.mjs
	node tools/contracts-check/gen-invariants-doc.mjs --check
	node tools/contracts-check/gen-error-codes-rs.mjs --check
	node tools/vectors/verify-vectors.mjs
	node tools/bench-compare/compare.mjs
	node tools/tokens-gen/generate.mjs --check
	node tools/tokens-gen/test-tokens-gen.mjs
	node tools/arch-check/verify-phase0-rules.mjs
	node tools/arch-check/test-enforcement.mjs
	cargo run --manifest-path spikes/toy-engine/Cargo.toml --quiet > /dev/null
	cargo run --manifest-path spikes/toy-engine/Cargo.toml --quiet -- --test-panic > /dev/null

zero-dep-audit:
	./tools/arch-check/verify-zero-deps.sh

lint:
	cargo fmt --all -- --check
	cargo clippy --workspace --all-targets -- -D warnings

architecture:
	./tools/arch-check/verify-architecture.sh

test:
	cargo test --workspace

conformance:
	cargo test -p ravz-conformance --test conformance

ffi-asan:
	./tools/build/build-host.sh
	./target/host-tests/ffi_jsi_asan_test

wasm:
	./tools/build/build-wasm.sh

web-test: wasm
	node --import ./tests/conformance/support/register-ts-resolve.mjs --test tests/conformance/wasm/react_web_wasm_sdk.test.mjs tests/conformance/wasm/regressions_rc01_rc16.test.mjs
	@if command -v tsc >/dev/null 2>&1; then \
		tsc -p packages/react/tsconfig.json --noEmit; \
	elif [ -x "$$HOME/.local/share/pnpm/tsc" ]; then \
		"$$HOME/.local/share/pnpm/tsc" -p packages/react/tsconfig.json --noEmit; \
	fi

rn-test: ffi-asan
	node --import ./tests/conformance/support/register-ts-resolve.mjs tests/conformance/react-native/run-jsi-conformance.mjs
	node --import ./tests/conformance/support/register-ts-resolve.mjs --test tests/conformance/react-native/react_native_sdk.test.mjs tests/conformance/react-native/extensions_and_public_api.test.mjs
	@if command -v tsc >/dev/null 2>&1; then \
		tsc -p packages/react-native/tsconfig.json --noEmit; \
	elif [ -x "$$HOME/.local/share/pnpm/tsc" ]; then \
		"$$HOME/.local/share/pnpm/tsc" -p packages/react-native/tsconfig.json --noEmit; \
	fi

stress:
	cargo test --release -p ravz-stress-tests -- --nocapture

release-check: ffi-asan wasm
	./tools/release/verify-release-package.sh
	./tools/size-report/verify-bundle-size.sh

release-dry-run: release-check
	./tools/release/pack-react-native.sh
	./tools/release/pack-react-web.sh
	./tools/size-report/verify-bundle-size.sh
	./tools/release/verify-standalone-consumer.sh

bench: bench-core bench-ffi bench-rn bench-web

bench-core:
	cargo test --release -p ravz-core-bench -- --nocapture

bench-ffi:
	cargo test --release -p ravz-ffi-bench -- --nocapture

bench-rn: ffi-asan
	node --import ./tests/conformance/support/register-ts-resolve.mjs tests/perf/harness/react-native/bench_store_and_bridge.mjs

bench-web: wasm
	node --import ./tests/conformance/support/register-ts-resolve.mjs tests/perf/harness/react-web/bench_wasm_and_store.mjs
