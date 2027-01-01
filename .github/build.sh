#!/usr/bin/env bash
# builds Lakerek and puts it in the main folder
cargo build --release --manifest-path compiler/Cargo.toml > build.txt 2>&1 || { echo "::error title=build ($(uname -s))::$(grep -A12 '^error' build.txt | head -60 | cut -c1-200 | awk 'BEGIN{ORS="%0A"}{print}')"; exit 1; }
cp compiler/target/release/lakerek* . && rm -f lakerek.d lakerek.pdb build.txt; ls -la lakerek*
