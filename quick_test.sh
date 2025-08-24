#!/bin/bash

# Quick verification script for pg_hlc Dart compatibility
# Runs the most essential tests to verify the implementation

echo "🚀 Quick Dart Compatibility Verification"
echo "========================================"

# Run unit tests
echo "Running unit tests..."
if cargo test --lib --quiet; then
    echo "✅ Unit tests PASSED"
else
    echo "❌ Unit tests FAILED"
    exit 1
fi

# Run integration tests
echo "Running integration tests..."
if cargo test --tests --quiet; then
    echo "✅ Integration tests PASSED"
else
    echo "❌ Integration tests FAILED"
    exit 1
fi

# Check code compiles without warnings
echo "Checking code quality..."
if cargo clippy --quiet -- -D warnings; then
    echo "✅ Code quality checks PASSED"
else
    echo "❌ Code quality checks FAILED"
    exit 1
fi

# Quick build test
echo "Testing extension build..."
if cargo check --quiet; then
    echo "✅ Build test PASSED"
else
    echo "❌ Build test FAILED"
    exit 1
fi

echo ""
echo "🎉 Quick verification PASSED!"
echo "The HLC implementation appears to be Dart compatible."
echo ""
echo "For comprehensive testing, run: ./run_tests.sh"
