# Builds and tests the addrs DuckDB extension with DuckDB's extension-ci-tools
# (the extension-template-rs layout).
#
#   make configure   install the test tools (uv) and detect the platform
#   make debug       build/debug/addrs.duckdb_extension
#   make release     build/release/addrs.duckdb_extension
#   make test        run test/sql against the debug build
#
# Load a build by hand with: duckdb -unsigned -c "LOAD 'build/debug/addrs.duckdb_extension'"

.PHONY: all configure uv_venv debug release test test_debug test_release clean clean_all

PROJ_DIR := $(dir $(abspath $(lastword $(MAKEFILE_LIST))))

EXTENSION_NAME=addrs

# Stable C API only, so one build loads on every DuckDB whose v1 C API is at
# least TARGET_DUCKDB_VERSION (DuckDB 2.0.1 provides v1.5.6). The Rust entry
# point reads the same value at compile time (src/lib.rs, C_API_VERSION).
USE_UNSTABLE_C_API=0
TARGET_DUCKDB_VERSION=v1.5.6

all: configure debug

include extension-ci-tools/makefiles/c_api_extensions/base.Makefile
include extension-ci-tools/makefiles/c_api_extensions/rust.Makefile

# This crate is a workspace member: cargo writes to the workspace target
# directory, not ./target.
CARGO_TARGET_DIR ?= $(abspath $(PROJ_DIR)../../target)
TARGET_PATH := $(CARGO_TARGET_DIR)$(if $(TARGET),/$(TARGET))

# The Rust library is named addrs_duckdb (Cargo.toml explains why); the copy
# step renames it to the file name extension-ci-tools expects.
RUST_LIB_STEM=addrs_duckdb
ifeq ($(OS),Windows_NT)
	RUST_LIBNAME=$(RUST_LIB_STEM).dll
else
	RUST_LIBNAME=$(patsubst lib$(EXTENSION_NAME).%,lib$(RUST_LIB_STEM).%,$(EXTENSION_LIB_FILENAME))
endif

configure: uv_venv platform extension_version

# Stands in for extension-ci-tools' pip-based `venv` target: uv installs the
# tools locked in uv.lock into configure/venv, where the makefiles look.
uv_venv:
	UV_PROJECT_ENVIRONMENT=configure/venv uv sync --locked

debug: build_extension_library_debug build_extension_with_metadata_debug
release: build_extension_library_release build_extension_with_metadata_release

test: test_debug
test_debug: test_extension_debug
test_release: test_extension_release

clean: clean_build
clean_all: clean_configure clean
