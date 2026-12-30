# opusic-sys uses the CMake project default, which overrides cc's /MT.
if("$ENV{CARGO_PKG_NAME}" STREQUAL "opusic-sys" AND ",$ENV{CARGO_CFG_TARGET_FEATURE}," MATCHES ",crt-static,")
  set(OPUS_STATIC_RUNTIME ON CACHE BOOL "Match Rust's static Windows runtime")
endif()
