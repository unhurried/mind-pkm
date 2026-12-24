#!/usr/bin/env bash
# Source from a platform adapter after changing to the repository root.
cloud_install_rust() {
  rustup toolchain install
}

cloud_prepare_dependencies() {
  cargo fetch --locked
  # curl uses the cloud proxy's supplied CA trust. Lindera verifies this cache
  # again itself. These parameters match lindera-ipadic 7.4.3 in Cargo.lock;
  # review them when upgrading the dictionary dependency (never weaken checks).
  # The archive is used because .cargo/config.toml builds the dictionary from source.
  local cache=.cache/lindera/7.4.3-fmt3
  local archive="$cache/mecab-ipadic-2.7.0-20250920.tar.gz"
  local checksum=a7ba9f645ffe7094e56ae1c4a81d100df8fbb1e28bbe1792622e9728e162db3d
  mkdir -p "$cache"
  if ! printf '%s  %s\n' "$checksum" "$archive" | sha256sum -c - >/dev/null 2>&1; then
    local download
    download=$(mktemp "$cache/download.XXXXXX")
    if ! curl -fL --max-time 90 https://lindera.dev/mecab-ipadic-2.7.0-20250920.tar.gz -o "$download"; then
      rm -f "$download"
      return 1
    fi
    if ! printf '%s  %s\n' "$checksum" "$download" | sha256sum -c -; then
      rm -f "$download"
      return 1
    fi
    mv "$download" "$archive"
  fi
  cargo test --locked --no-run
}
