SHELL := /usr/bin/env bash
SOURCE_DATE_EPOCH ?= 1764950400
TARGETS := x86_64-unknown-linux-musl aarch64-unknown-linux-musl riscv64gc-unknown-linux-musl

export SOURCE_DATE_EPOCH
export CARGO_INCREMENTAL := 0
export RUSTFLAGS := --remap-path-prefix=$(CURDIR)=/build \
                    --remap-path-prefix=$(HOME)=/home \
                    -C target-feature=+crt-static

.PHONY: test build-linux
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
