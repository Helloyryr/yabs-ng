SHELL := /usr/bin/env bash
SOURCE_DATE_EPOCH ?= 1764950400
TARGETS := x86_64-unknown-linux-musl aarch64-unknown-linux-musl riscv64gc-unknown-linux-musl

export SOURCE_DATE_EPOCH
export CARGO_INCREMENTAL := 0
export RUSTFLAGS := --remap-path-prefix=$(CURDIR)=/build \
                    --remap-path-prefix=$(HOME)=/home \
                    -C target-feature=+crt-static

.PHONY: test build-linux verify-repro
test:
	cargo test --workspace

build-linux:
	@rm -rf dist && mkdir -p dist
	@set -euo pipefail; \
	for t in $(TARGETS); do \
		echo "==> Building static Linux binary for $$t"; \
		cargo zigbuild --release --target $$t -p yabs-cli; \
		cp target/$$t/release/yabs-ng dist/yabs-ng-$$t; \
	done
	@cd dist && shasum -a 256 yabs-ng-* > SHA256SUMS
	@cat dist/SHA256SUMS

verify-repro:
	@set -euo pipefail; \
	D1=$$(mktemp -d /tmp/yabs-repro-a.XXXXXX); \
	D2=$$(mktemp -d /tmp/yabs-repro-b.XXXXXX); \
	trap 'rm -rf "$$D1" "$$D2"' EXIT; \
	echo "==> Pass 1 clean from-scratch build in $$D1"; \
	CARGO_TARGET_DIR="$$D1" cargo zigbuild --release --locked --target x86_64-unknown-linux-musl -p yabs-cli; \
	H1=$$(shasum -a 256 "$$D1/x86_64-unknown-linux-musl/release/yabs-ng" | awk '{print $$1}'); \
	echo "==> Pass 2 clean from-scratch build in $$D2"; \
	CARGO_TARGET_DIR="$$D2" cargo zigbuild --release --locked --target x86_64-unknown-linux-musl -p yabs-cli; \
	H2=$$(shasum -a 256 "$$D2/x86_64-unknown-linux-musl/release/yabs-ng" | awk '{print $$1}'); \
	echo "Pass 1: $$H1"; \
	echo "Pass 2: $$H2"; \
	if [[ "$$H1" != "$$H2" ]]; then echo "❌ Non-deterministic build detected!" >&2; exit 1; fi; \
	echo "✅ True from-scratch, path-independent byte-for-byte reproducible build verified!"
