# Convenience targets. Everything here is a thin wrapper over the documented
# commands so contributors do not have to memorise them.
.PHONY: help fmt lint test check iso usb clean

help:
	@echo "make fmt     format Rust sources"
	@echo "make lint    clippy with warnings as errors"
	@echo "make test    run the workspace test suite"
	@echo "make check   fmt check, lint and test, in CI order"
	@echo "make iso     build the ISO (requires root and live-build)"
	@echo "make usb     write an ISO to a device: make usb ISO=... DEVICE=..."

fmt:
	cargo fmt --all

lint:
	cargo clippy --workspace --all-targets -- -D warnings

test:
	cargo test --workspace

check:
	cargo fmt --all -- --check
	cargo clippy --workspace --all-targets -- -D warnings
	cargo test --workspace

iso:
	sudo build/scripts/build-iso.sh

usb:
	@test -n "$(ISO)" -a -n "$(DEVICE)" || (echo "usage: make usb ISO=<image> DEVICE=<block device>" && exit 2)
	sudo build/scripts/make-usb.sh "$(ISO)" "$(DEVICE)"

clean:
	cargo clean
	rm -rf build/out
