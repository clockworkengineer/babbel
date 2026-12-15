#!/usr/bin/env bash
set -e
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
bash "$SCRIPT_DIR/fetch_suite_core.sh" \
    "yaml/yaml-test-suite (data-2022-01-17)" \
    "https://github.com/yaml/yaml-test-suite.git" \
    "https://github.com/yaml/yaml-test-suite/archive/refs/tags/data-2022-01-17.zip" \
    "crates/yaml/tests" \
    "yaml-test-suite" \
    "tags" \
    "data-2022-01-17"
