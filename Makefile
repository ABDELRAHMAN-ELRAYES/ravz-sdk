.PHONY: check phase0-check zero-dep-audit test lint architecture conformance ffi-asan wasm build-web-packages build-web dev-web rn-test web-test phase4-bindings-check stress release-check release-dry-run bench bench-core bench-ffi bench-rn bench-web bench-ext

check: phase0-check zero-dep-audit lint architecture test conformance ffi-asan wasm rn-test web-test phase4-bindings-check release-check

phase0-check:
	node tools/contracts-check/verify-contracts.mjs
	node tools/contracts-check/gen-invariants-doc.mjs --check
	node tools/contracts-check/gen-error-codes-rs.mjs --check
	node tools/codegen/generate.mjs --check
	node tools/vectors/verify-vectors.mjs
	node tools/bench-compare/compare.mjs
	node tools/tokens-gen/generate.mjs --check
	node tools/tokens-gen/test-tokens-gen.mjs
	node tools/arch-check/verify-phase0-rules.mjs
	node tools/arch-check/test-enforcement.mjs
	node tools/api-snapshot/verify-snapshots.mjs
	node tools/api-snapshot/test-snapshot-guards.mjs
	node tools/api-snapshot/test-deprecation-dry-run.mjs
	node tools/api-snapshot/generate-api-docs.mjs --check
	node tools/docs/gen-composable-guide.mjs --check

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

build-web-packages:
	./tools/build/build-web-packages.sh

build-web: wasm build-web-packages

dev-web: build-web
	pnpm --dir apps/example-react-complete dev

web-test: wasm
	node tools/tokens-gen/generate.mjs --check
	node tools/contrast-check/verify-contrast.mjs
	node tools/icons-gen/generate.mjs --check
	node tools/icons-gen/test-icons-gen.mjs
	node tools/styling-docs/generate.mjs --check
	./tools/build/build-web-packages.sh
	node --import ./tests/conformance/support/register-ts-resolve.mjs --test tests/conformance/wasm/react_web_wasm_sdk.test.mjs tests/conformance/wasm/regressions_rc01_rc16.test.mjs tests/conformance/wasm/phase4_core_and_wasm.test.mjs tests/conformance/wasm/phase5_extensions_wasm.test.mjs tests/conformance/wasm/codegen_and_readiness.test.mjs tests/conformance/wasm/hostile_boundary_corpus.test.mjs tests/conformance/wasm/hostile_extension_corpus.test.mjs apps/example-extension/test-reference-extensions.mjs packages/react-kit/tests/toolbar-resolver.test.mjs packages/react-kit/tests/ravz-editor-integration.test.mjs
	RAVZ_TEST_REACT_VERSION=18 node --import ./tests/conformance/support/register-ts-resolve.mjs --test tests/conformance/wasm/react_web_wasm_sdk.test.mjs packages/react-kit/tests/ravz-editor-integration.test.mjs
	node tests/perf/harness/react-web/bench_react_kit_bundle.mjs
	@TSC=""; \
	if command -v tsc >/dev/null 2>&1; then \
		TSC="tsc"; \
	elif [ -x "$$HOME/.local/share/pnpm/tsc" ]; then \
		TSC="$$HOME/.local/share/pnpm/tsc"; \
	fi; \
	if [ -n "$$TSC" ]; then \
		set -e; \
		"$$TSC" -p packages/tokens/tsconfig.json --noEmit; \
		"$$TSC" -p packages/icons/tsconfig.json --noEmit; \
		"$$TSC" -p packages/wasm/tsconfig.json --noEmit; \
		"$$TSC" -p packages/core/tsconfig.json --noEmit; \
		"$$TSC" -p packages/web/tsconfig.json --noEmit; \
		"$$TSC" -p packages/react/tsconfig.json --noEmit; \
		"$$TSC" -p packages/react-kit/tsconfig.json --noEmit; \
		"$$TSC" -p packages/testing/tsconfig.json --noEmit; \
		"$$TSC" -p apps/example-react-composable/tsconfig.json --noEmit; \
		"$$TSC" -p apps/example-react-complete/tsconfig.json --noEmit; \
		"$$TSC" -p apps/example-nextjs/tsconfig.json --noEmit; \
		"$$TSC" -p apps/playground-web/tsconfig.json --noEmit; \
	fi

phase4-bindings-check: wasm
	./tools/build/build-phase4-dist.sh
	node tests/consumers/run-consumer-tests.mjs
	@REPORT_TMP="$$(mktemp)"; \
	BIN_TMP="$$(mktemp)"; \
	EXT_REPORT_TMP="$$(mktemp)"; \
	EXT_BIN_TMP="$$(mktemp)"; \
	cargo run --quiet -p ravz-conformance --example emit_api_report > "$$REPORT_TMP"; \
	g++ -std=c++17 -O2 -Wall -Wextra -Werror -fsanitize=address,undefined \
	  tests/conformance/native-host/phase4_uniffi_cabi_test.cpp \
	  -L dist/native-linux -lravz_uniffi -Wl,-rpath,"$$(pwd)/dist/native-linux" -pthread \
	  -o "$$BIN_TMP"; \
	ASAN_OPTIONS=detect_leaks=1 "$$BIN_TMP" "$$(pwd)" "$$REPORT_TMP"; \
	cargo run --quiet -p ravz-conformance --example emit_ext_report > "$$EXT_REPORT_TMP"; \
	g++ -std=c++17 -O2 -Wall -Wextra -Werror -fsanitize=address,undefined \
	  tests/conformance/native-host/phase5_extension_cabi_test.cpp \
	  -L dist/native-linux -lravz_uniffi -Wl,-rpath,"$$(pwd)/dist/native-linux" -pthread \
	  -o "$$EXT_BIN_TMP"; \
	ASAN_OPTIONS=detect_leaks=1 "$$EXT_BIN_TMP" "$$(pwd)" "$$EXT_REPORT_TMP"; \
	rm -f "$$REPORT_TMP" "$$BIN_TMP" "$$EXT_REPORT_TMP" "$$EXT_BIN_TMP"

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

bench: bench-core bench-ffi bench-rn bench-web bench-ext

bench-core:
	cargo test --release -p ravz-core-bench -- --nocapture --test-threads=1

bench-ffi:
	cargo test --release -p ravz-ffi-bench -- --nocapture

bench-rn: ffi-asan
	node --import ./tests/conformance/support/register-ts-resolve.mjs tests/perf/harness/react-native/bench_store_and_bridge.mjs

bench-web: wasm
	node --import ./tests/conformance/support/register-ts-resolve.mjs tests/perf/harness/react-web/bench_wasm_and_store.mjs

bench-ext: wasm
	node --import ./tests/conformance/support/register-ts-resolve.mjs tests/perf/harness/extension/bench_extensions.mjs
